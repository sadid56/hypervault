use crate::crypto::encrypt_file;
use crate::models::{BackupOptions, BackupResult, LogEvent};
use crate::process::ProcessManager;
use crate::profiles::{get_profile_uri, load_profiles, update_last_backup_timestamp};
use crate::providers::mongodb::build_mongodump_args;
use crate::redact::{redact_uri, slugify};
use crate::settings::{load_settings, save_settings_to_disk};
use crate::tools::resolve_tool_path;
use chrono::Local;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

fn emit_log(app: &AppHandle, level: &str, message: String) {
    let _ = app.emit(
        "backup:log",
        LogEvent {
            level: level.to_string(),
            message,
            timestamp: Local::now().format("%H:%M:%S").to_string(),
        },
    );
}

#[tauri::command]
pub async fn run_backup(
    app: AppHandle,
    process_mgr: State<'_, ProcessManager>,
    options: BackupOptions,
) -> Result<BackupResult, String> {
    let started = Instant::now();

    if options.encrypt {
        let pass = options.passphrase.as_deref().unwrap_or("");
        if pass.is_empty() {
            return Err("Passphrase is required when encryption is enabled".to_string());
        }
    }

    let mut settings = load_settings(&app).unwrap_or_default();
    let mongodump_path = resolve_tool_path("mongodump", settings.mongodump_path.as_deref())
        .ok_or_else(|| "mongodump binary not found".to_string())?;

    let profiles = load_profiles(&app)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == options.profile_id)
        .ok_or_else(|| "Selected profile not found".to_string())?
        .clone();

    let output_dir = PathBuf::from(options.output_dir.trim());
    if output_dir.as_os_str().is_empty() {
        return Err("Output directory is required".to_string());
    }
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Failed to create output directory: {e}"))?;

    // Remember output directory across sessions
    if settings.default_output_dir.as_deref() != Some(options.output_dir.trim()) {
        settings.default_output_dir = Some(options.output_dir.trim().to_string());
        let _ = save_settings_to_disk(&app, &settings);
    }

    let uri = get_profile_uri(&profile.id)?;
    let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let slug = slugify(&profile.name);
    let base_name = format!("{slug}-{timestamp}.gz");
    let raw_archive_path = output_dir.join(&base_name);
    let final_path = if options.encrypt {
        output_dir.join(format!("{base_name}.enc"))
    } else {
        raw_archive_path.clone()
    };

    let mut cancel_rx = process_mgr
        .start_job(Some(raw_archive_path.clone()))
        .await?;

    emit_log(
        &app,
        "info",
        format!(
            "Starting MongoDB backup for '{}' ({}) -> {}",
            profile.name,
            profile.masked_host,
            final_path.display()
        ),
    );

    let args = build_mongodump_args(
        &uri,
        &raw_archive_path,
        options.secondary_preferred,
        options.gzip,
    );

    let mut child = match Command::new(&mongodump_path)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            process_mgr.finish_job().await;
            return Err(format!("Failed to start mongodump: {e}"));
        }
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let app_out = app.clone();
    let uri_out = uri.clone();
    let out_task = tokio::spawn(async move {
        if let Some(out) = stdout {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if !line.trim().is_empty() {
                    emit_log(&app_out, "info", redact_uri(&line, Some(&uri_out)));
                }
            }
        }
    });

    let app_err = app.clone();
    let uri_err = uri.clone();
    let err_task = tokio::spawn(async move {
        if let Some(err) = stderr {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if !line.trim().is_empty() {
                    emit_log(&app_err, "info", redact_uri(&line, Some(&uri_err)));
                }
            }
        }
    });

    let wait_result = tokio::select! {
        status = child.wait() => Ok(status),
        _ = &mut cancel_rx => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err("Backup cancelled by user".to_string())
        }
    };

    let _ = out_task.await;
    let _ = err_task.await;
    process_mgr.finish_job().await;

    match wait_result {
        Err(cancel_msg) => {
            if raw_archive_path.exists() {
                let _ = fs::remove_file(&raw_archive_path);
            }
            emit_log(&app, "warn", cancel_msg.clone());
            Err(cancel_msg)
        }
        Ok(Err(e)) => {
            if raw_archive_path.exists() {
                let _ = fs::remove_file(&raw_archive_path);
            }
            let msg = format!("mongodump process error: {e}");
            emit_log(&app, "error", msg.clone());
            Err(msg)
        }
        Ok(Ok(status)) => {
            if !status.success() {
                if raw_archive_path.exists() {
                    let _ = fs::remove_file(&raw_archive_path);
                }
                let msg = format!("mongodump failed with exit code {:?}", status.code());
                emit_log(&app, "error", msg.clone());
                return Err(msg);
            }

            if options.encrypt {
                emit_log(&app, "info", "Encrypting backup archive (AES-256-GCM)...".to_string());
                let pass = options.passphrase.as_deref().unwrap_or("");
                if let Err(e) = encrypt_file(&raw_archive_path, &final_path, pass) {
                    let _ = fs::remove_file(&raw_archive_path);
                    let _ = fs::remove_file(&final_path);
                    emit_log(&app, "error", e.clone());
                    return Err(e);
                }
                let _ = fs::remove_file(&raw_archive_path);
            }

            let meta = fs::metadata(&final_path)
                .map_err(|e| format!("Backup created but failed to read metadata: {e}"))?;
            let _ = update_last_backup_timestamp(&app, &profile.id);

            let duration_ms = started.elapsed().as_millis();
            emit_log(
                &app,
                "success",
                format!(
                    "Backup complete: {} ({} bytes) in {:.2}s",
                    final_path.file_name().unwrap_or_default().to_string_lossy(),
                    meta.len(),
                    duration_ms as f64 / 1000.0
                ),
            );

            Ok(BackupResult {
                file_path: final_path.to_string_lossy().to_string(),
                file_name: final_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                size_bytes: meta.len(),
                encrypted: options.encrypt,
                duration_ms,
            })
        }
    }
}
