use crate::crypto::decrypt_file;
use crate::models::{LogEvent, RestoreOptions, RestoreResult};
use crate::process::ProcessManager;
use crate::profiles::{get_profile_uri, load_profiles};
use crate::providers::mongodb::build_mongorestore_args;
use crate::redact::redact_uri;
use crate::settings::load_settings;
use crate::tools::resolve_tool_path;
use chrono::Local;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use uuid::Uuid;

fn emit_log(app: &AppHandle, level: &str, message: String) {
    let _ = app.emit(
        "restore:log",
        LogEvent {
            level: level.to_string(),
            message,
            timestamp: Local::now().format("%H:%M:%S").to_string(),
        },
    );
}

#[tauri::command]
pub async fn run_restore(
    app: AppHandle,
    process_mgr: State<'_, ProcessManager>,
    options: RestoreOptions,
) -> Result<RestoreResult, String> {
    let started = Instant::now();

    let settings = load_settings(&app).unwrap_or_default();
    let mongorestore_path = resolve_tool_path("mongorestore", settings.mongorestore_path.as_deref())
        .ok_or_else(|| "mongorestore binary not found".to_string())?;

    let profiles = load_profiles(&app)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == options.profile_id)
        .ok_or_else(|| "Target profile not found".to_string())?
        .clone();

    let source_path = PathBuf::from(options.file_path.trim());
    if !source_path.is_file() {
        return Err("Selected backup file does not exist".to_string());
    }

    let is_encrypted = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.ends_with(".enc"))
        .unwrap_or(false);

    let mut temp_decrypted: Option<PathBuf> = None;
    let archive_to_restore = if is_encrypted {
        let pass = options.passphrase.as_deref().unwrap_or("");
        emit_log(&app, "info", "Decrypting archive before restore...".to_string());
        let tmp = std::env::temp_dir().join(format!("bakvo_restore_{}.gz", Uuid::new_v4()));
        decrypt_file(&source_path, &tmp, pass)?;
        temp_decrypted = Some(tmp.clone());
        tmp
    } else {
        source_path.clone()
    };

    let uri = match get_profile_uri(&profile.id) {
        Ok(u) => u,
        Err(e) => {
            if let Some(tmp) = &temp_decrypted {
                let _ = fs::remove_file(tmp);
            }
            return Err(e);
        }
    };

    let mut cancel_rx = match process_mgr.start_job(temp_decrypted.clone()).await {
        Ok(rx) => rx,
        Err(e) => {
            if let Some(tmp) = &temp_decrypted {
                let _ = fs::remove_file(tmp);
            }
            return Err(e);
        }
    };

    emit_log(
        &app,
        "info",
        format!(
            "Starting MongoDB restore to '{}' ({}) from {}",
            profile.name,
            profile.masked_host,
            source_path.file_name().unwrap_or_default().to_string_lossy()
        ),
    );

    let args = build_mongorestore_args(
        &uri,
        &archive_to_restore,
        options.gzip,
        options.drop_collections,
    );

    let mut child = match Command::new(&mongorestore_path)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            process_mgr.finish_job().await;
            if let Some(tmp) = &temp_decrypted {
                let _ = fs::remove_file(tmp);
            }
            return Err(format!("Failed to start mongorestore: {e}"));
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
            Err("Restore cancelled by user".to_string())
        }
    };

    let _ = out_task.await;
    let _ = err_task.await;
    process_mgr.finish_job().await;

    if let Some(tmp) = &temp_decrypted {
        let _ = fs::remove_file(tmp);
    }

    match wait_result {
        Err(cancel_msg) => {
            emit_log(&app, "warn", cancel_msg.clone());
            Err(cancel_msg)
        }
        Ok(Err(e)) => {
            let msg = format!("mongorestore process error: {e}");
            emit_log(&app, "error", msg.clone());
            Err(msg)
        }
        Ok(Ok(status)) => {
            if !status.success() {
                let msg = format!("mongorestore failed with exit code {:?}", status.code());
                emit_log(&app, "error", msg.clone());
                return Err(msg);
            }

            let duration_ms = started.elapsed().as_millis();
            emit_log(
                &app,
                "success",
                format!(
                    "Restore completed in {:.2}s",
                    duration_ms as f64 / 1000.0
                ),
            );
            Ok(RestoreResult { duration_ms })
        }
    }
}
