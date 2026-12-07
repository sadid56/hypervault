use crate::crypto::decrypt_file_with_progress;
use crate::models::{LogEvent, ProgressEvent, RestoreOptions, RestoreResult};
use crate::process::ProcessManager;
use crate::profiles::{get_profile_uri, load_profiles};
use crate::progress::{IngestResult, ProgressTracker};
use crate::providers::mongodb::{build_mongorestore_args, TempMongoConfig};
use crate::redact::redact_uri;
use crate::settings::load_settings;
use crate::tools::resolve_tool_path;
use chrono::Local;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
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

fn emit_progress(app: &AppHandle, event: ProgressEvent) {
    let _ = app.emit("restore:progress", event);
}

async fn wait_for_cancel(rx: &mut tokio::sync::watch::Receiver<bool>) {
    if *rx.borrow() {
        return;
    }
    while rx.changed().await.is_ok() {
        if *rx.borrow() {
            return;
        }
    }
}

#[tauri::command]
pub async fn run_restore(
    app: AppHandle,
    process_mgr: State<'_, ProcessManager>,
    options: RestoreOptions,
) -> Result<RestoreResult, String> {
    let started = Instant::now();

    let settings = load_settings(&app).unwrap_or_default();
    let (mongorestore_path, _) =
        resolve_tool_path(&app, "mongorestore", settings.mongorestore_path.as_deref())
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

    let uri = get_profile_uri(&app, &profile.id)?;
    let mongo_cfg = TempMongoConfig::new(&uri)?;

    let temp_decrypted: Option<PathBuf> = if is_encrypted {
        Some(std::env::temp_dir().join(format!("hypervault_restore_{}.gz", Uuid::new_v4())))
    } else {
        None
    };

    let cleanup_paths: Vec<PathBuf> = temp_decrypted.iter().cloned().collect();
    let mut cancel_rx = process_mgr.start_job(cleanup_paths).await?;

    let tracker = Arc::new(Mutex::new(ProgressTracker::new("restore")));

    let archive_to_restore = if let Some(ref tmp) = temp_decrypted {
        emit_log(&app, "info", "Decrypting archive before restore...".to_string());
        let pass = options.passphrase.clone().unwrap_or_default();
        let src = source_path.clone();
        let dst = tmp.clone();
        let app_dec = app.clone();
        let tracker_dec = Arc::clone(&tracker);

        let dec_res = tokio::task::spawn_blocking(move || {
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            decrypt_file_with_progress(&src, &dst, &pass, |done, total| {
                if done == total || last_emit.elapsed() >= Duration::from_millis(120) {
                    last_emit = Instant::now();
                    let ev = tracker_dec.lock().expect("tracker lock").snapshot(
                        "decrypting",
                        Some(done),
                        Some(total),
                        Some("Decrypting backup archive...".to_string()),
                    );
                    emit_progress(&app_dec, ev);
                }
            })
        })
        .await
        .map_err(|e| format!("Decryption task panicked: {e}"))?;

        if let Err(e) = dec_res {
            process_mgr.finish_job().await;
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
        tmp.clone()
    } else {
        source_path.clone()
    };

    {
        let ev = tracker.lock().expect("tracker lock").snapshot(
            "restoring",
            None,
            None,
            Some(format!("Restoring to {}...", profile.masked_host)),
        );
        emit_progress(&app, ev);
    }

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
        mongo_cfg.path(),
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

    let out_task = tokio::spawn({
        let app_out = app.clone();
        let uri_out = uri.clone();
        async move {
            if let Some(out) = stdout {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if !line.trim().is_empty() {
                        emit_log(&app_out, "info", redact_uri(line.trim(), Some(&uri_out)));
                    }
                }
            }
        }
    });

    let err_task = tokio::spawn({
        let app_err = app.clone();
        let uri_err = uri.clone();
        let tracker_err = Arc::clone(&tracker);
        async move {
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            if let Some(err) = stderr {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let clean = redact_uri(trimmed, Some(&uri_err));
                    emit_log(&app_err, "info", clean.clone());

                    let maybe_event = {
                        let mut t = tracker_err.lock().expect("tracker lock");
                        match t.ingest_line(&clean) {
                            IngestResult::StateChange => {
                                last_emit = Instant::now();
                                Some(t.snapshot("restoring", None, None, None))
                            }
                            IngestResult::ProgressTick
                                if last_emit.elapsed() >= Duration::from_millis(120) =>
                            {
                                last_emit = Instant::now();
                                Some(t.snapshot("restoring", None, None, None))
                            }
                            _ => None,
                        }
                    };
                    if let Some(ev) = maybe_event {
                        emit_progress(&app_err, ev);
                    }
                }
            }
        }
    });

    let wait_result = tokio::select! {
        status = child.wait() => Ok(status),
        _ = wait_for_cancel(&mut cancel_rx) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err("Restore cancelled by user".to_string())
        }
    };

    let _ = out_task.await;
    let _ = err_task.await;
    drop(mongo_cfg);
    process_mgr.finish_job().await;

    if let Some(tmp) = &temp_decrypted {
        let _ = fs::remove_file(tmp);
    }

    match wait_result {
        Err(cancel_msg) => {
            let ev = {
                let mut t = tracker.lock().expect("tracker lock");
                t.clear_active();
                t.snapshot("cancelled", None, None, Some(cancel_msg.clone()))
            };
            emit_progress(&app, ev);
            emit_log(&app, "warn", cancel_msg.clone());
            Err(cancel_msg)
        }
        Ok(Err(e)) => {
            let msg = format!("mongorestore process error: {e}");
            let ev = {
                let mut t = tracker.lock().expect("tracker lock");
                t.clear_active();
                t.snapshot("error", None, None, Some(msg.clone()))
            };
            emit_progress(&app, ev);
            emit_log(&app, "error", msg.clone());
            Err(msg)
        }
        Ok(Ok(status)) => {
            if !status.success() {
                let msg = format!("mongorestore failed with exit code {:?}", status.code());
                let ev = {
                    let mut t = tracker.lock().expect("tracker lock");
                    t.clear_active();
                    t.snapshot("error", None, None, Some(msg.clone()))
                };
                emit_progress(&app, ev);
                emit_log(&app, "error", msg.clone());
                return Err(msg);
            }

            let (collections_restored, total_documents, done_ev) = {
                let mut t = tracker.lock().expect("tracker lock");
                t.finalize_done();
                (
                    t.total_collections(),
                    t.total_documents(),
                    t.snapshot("done", None, None, Some("Restore completed".to_string())),
                )
            };
            emit_progress(&app, done_ev);

            let duration_ms = started.elapsed().as_millis();
            emit_log(
                &app,
                "success",
                format!(
                    "Restore completed ({} collections) in {:.2}s",
                    collections_restored,
                    duration_ms as f64 / 1000.0
                ),
            );
            Ok(RestoreResult {
                duration_ms,
                collections_restored,
                total_documents,
            })
        }
    }
}
