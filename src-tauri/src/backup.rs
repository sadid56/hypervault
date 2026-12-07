use crate::cloud::{
    build_full_object_key, get_cloud_credentials, load_cloud_targets, upload_file_to_cloud,
};
use crate::crypto::encrypt_file_with_progress;
use crate::models::{BackupOptions, BackupResult, LogEvent, ProgressEvent, StorageDestination};
use crate::process::ProcessManager;
use crate::profiles::{
    get_profile_uri, load_profile_collection_stats, load_profiles,
    save_profile_collection_stats, update_last_backup_timestamp,
};
use crate::progress::{IngestResult, ProgressTracker};
use crate::providers::mongodb::{build_mongodump_args, TempMongoConfig};
use crate::redact::{redact_uri, slugify};
use crate::settings::{load_settings, save_settings_to_disk};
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

fn emit_progress(app: &AppHandle, event: ProgressEvent) {
    let _ = app.emit("backup:progress", event);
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
pub async fn run_backup(
    app: AppHandle,
    process_mgr: State<'_, ProcessManager>,
    options: BackupOptions,
) -> Result<BackupResult, String> {
    let started = Instant::now();

    if options.encrypt && options.passphrase.as_deref().unwrap_or("").is_empty() {
        return Err("Passphrase is required when encryption is enabled".to_string());
    }

    let needs_local = matches!(
        options.destination,
        StorageDestination::Local | StorageDestination::Both
    );
    let needs_cloud = matches!(
        options.destination,
        StorageDestination::Cloud | StorageDestination::Both
    );

    let mut settings = load_settings(&app).unwrap_or_default();
    let (mongodump_path, _) = resolve_tool_path(&app, "mongodump", settings.mongodump_path.as_deref())
        .ok_or_else(|| "mongodump binary not found".to_string())?;

    let profiles = load_profiles(&app)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == options.profile_id)
        .ok_or_else(|| "Selected profile not found".to_string())?
        .clone();

    let staging_dir = if needs_local {
        let raw_dir = options
            .output_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Local output directory is required".to_string())?;
        let dir = PathBuf::from(raw_dir);
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create output directory: {e}"))?;
        if settings.default_output_dir.as_deref() != Some(raw_dir) {
            settings.default_output_dir = Some(raw_dir.to_string());
            let _ = save_settings_to_disk(&app, &settings);
        }
        dir
    } else {
        std::env::temp_dir()
    };

    let cloud_target = if needs_cloud {
        let target_id = options
            .cloud_target_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Please select a Cloud Storage target (R2 / S3)".to_string())?;
        let targets = load_cloud_targets(&app)?;
        let found = targets
            .into_iter()
            .find(|t| t.id == target_id)
            .ok_or_else(|| "Selected Cloud Storage target not found".to_string())?;
        Some(found)
    } else {
        None
    };

    let cloud_creds = if let Some(ref target) = cloud_target {
        Some(get_cloud_credentials(&app, &target.id)?)
    } else {
        None
    };

    let uri = get_profile_uri(&app, &profile.id)?;
    let mongo_cfg = TempMongoConfig::new(&uri)?;

    let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let slug = slugify(&profile.name);
    let base_name = format!("{slug}-{timestamp}.gz");
    let final_name = if options.encrypt {
        format!("{base_name}.enc")
    } else {
        base_name.clone()
    };

    let raw_part_path = staging_dir.join(format!("{base_name}.part"));
    let enc_part_path = staging_dir.join(format!("{base_name}.enc.part"));
    let final_local_path = staging_dir.join(&final_name);

    let mut cleanup_paths = vec![raw_part_path.clone(), enc_part_path.clone()];
    if !needs_local {
        cleanup_paths.push(final_local_path.clone());
    }

    let mut cancel_rx = process_mgr.start_job(cleanup_paths).await?;

    let prior_docs = load_profile_collection_stats(&app, &profile.id);
    let tracker = Arc::new(Mutex::new(ProgressTracker::with_prior_docs(
        "backup",
        prior_docs,
    )));
    {
        let mut t = tracker.lock().expect("tracker lock");
        emit_progress(
            &app,
            t.snapshot(
                "initializing",
                None,
                None,
                Some(format!("Connecting to {}...", profile.masked_host)),
            ),
        );
    }

    emit_log(
        &app,
        "info",
        format!(
            "Starting MongoDB backup for '{}' ({}) — parallel={}, oplog={}",
            profile.name,
            profile.masked_host,
            options.parallel_collections.clamp(1, 16),
            options.oplog
        ),
    );

    let args = build_mongodump_args(
        mongo_cfg.path(),
        &raw_part_path,
        options.secondary_preferred,
        options.gzip,
        options.oplog,
        options.parallel_collections,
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

    let spawn_stream_reader = |reader_opt: Option<_>,
                               is_stdout: bool,
                               app_handle: AppHandle,
                               uri_str: String,
                               tracker_arc: Arc<Mutex<ProgressTracker>>| {
        tokio::spawn(async move {
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            if let Some(stream) = reader_opt {
                let mut lines = BufReader::new(stream).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let clean = redact_uri(trimmed, Some(&uri_str));
                    emit_log(&app_handle, "info", clean.clone());

                    if !is_stdout {
                        let maybe_event = {
                            let mut t = tracker_arc.lock().expect("tracker lock");
                            match t.ingest_line(&clean) {
                                IngestResult::StateChange => {
                                    last_emit = Instant::now();
                                    Some(t.snapshot("dumping", None, None, None))
                                }
                                IngestResult::ProgressTick
                                    if last_emit.elapsed() >= Duration::from_millis(120) =>
                                {
                                    last_emit = Instant::now();
                                    Some(t.snapshot("dumping", None, None, None))
                                }
                                _ => None,
                            }
                        };
                        if let Some(ev) = maybe_event {
                            emit_progress(&app_handle, ev);
                        }
                    }
                }
            }
        })
    };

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

    let err_task = spawn_stream_reader(
        stderr,
        false,
        app.clone(),
        uri.clone(),
        Arc::clone(&tracker),
    );

    let wait_result = tokio::select! {
        status = child.wait() => Ok(status),
        _ = wait_for_cancel(&mut cancel_rx) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err("Backup cancelled by user".to_string())
        }
    };

    let _ = out_task.await;
    let _ = err_task.await;
    drop(mongo_cfg);

    let cleanup_all = || {
        let _ = fs::remove_file(&raw_part_path);
        let _ = fs::remove_file(&enc_part_path);
        if !needs_local {
            let _ = fs::remove_file(&final_local_path);
        }
    };

    match wait_result {
        Err(cancel_msg) => {
            process_mgr.finish_job().await;
            cleanup_all();
            let ev = {
                let mut t = tracker.lock().expect("tracker lock");
                t.clear_active();
                t.snapshot("cancelled", None, None, Some(cancel_msg.clone()))
            };
            emit_progress(&app, ev);
            emit_log(&app, "warn", cancel_msg.clone());
            return Err(cancel_msg);
        }
        Ok(Err(e)) => {
            process_mgr.finish_job().await;
            cleanup_all();
            let msg = format!("mongodump process error: {e}");
            let ev = {
                let mut t = tracker.lock().expect("tracker lock");
                t.clear_active();
                t.snapshot("error", None, None, Some(msg.clone()))
            };
            emit_progress(&app, ev);
            emit_log(&app, "error", msg.clone());
            return Err(msg);
        }
        Ok(Ok(status)) => {
            if !status.success() {
                process_mgr.finish_job().await;
                cleanup_all();
                let msg = format!("mongodump failed with exit code {:?}", status.code());
                let ev = {
                    let mut t = tracker.lock().expect("tracker lock");
                    t.clear_active();
                    t.snapshot("error", None, None, Some(msg.clone()))
                };
                emit_progress(&app, ev);
                emit_log(&app, "error", msg.clone());
                return Err(msg);
            }
        }
    }

    // Finalize all collection statuses and persist collection stats right after mongodump
    {
        let (doc_counts, post_dump_ev) = {
            let mut t = tracker.lock().expect("tracker lock");
            t.finalize_done();
            let counts = t.collection_doc_counts();
            let ev = if options.encrypt || needs_cloud {
                Some(t.snapshot(
                    "dumping",
                    None,
                    None,
                    Some("All collections dumped".to_string()),
                ))
            } else {
                None
            };
            (counts, ev)
        };
        if let Some(ev) = post_dump_ev {
            emit_progress(&app, ev);
        }
        save_profile_collection_stats(&app, &profile.id, doc_counts);
    }

    // Encrypt or atomically move `.part` to final archive
    if options.encrypt {
        emit_log(
            &app,
            "info",
            "Encrypting archive with streaming AES-256-GCM...".to_string(),
        );
        let pass = options.passphrase.clone().unwrap_or_default();
        let raw_clone = raw_part_path.clone();
        let enc_clone = enc_part_path.clone();
        let app_enc = app.clone();
        let tracker_enc = Arc::clone(&tracker);

        let enc_res = tokio::task::spawn_blocking(move || {
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            encrypt_file_with_progress(&raw_clone, &enc_clone, &pass, |done, total| {
                if done == total || last_emit.elapsed() >= Duration::from_millis(120) {
                    last_emit = Instant::now();
                    let ev = tracker_enc.lock().expect("tracker lock").snapshot(
                        "encrypting",
                        Some(done),
                        Some(total),
                        Some("Encrypting archive (AES-256-GCM)...".to_string()),
                    );
                    emit_progress(&app_enc, ev);
                }
            })
        })
        .await
        .map_err(|e| format!("Encryption task panicked: {e}"))?;

        let _ = fs::remove_file(&raw_part_path);
        if let Err(e) = enc_res {
            process_mgr.finish_job().await;
            cleanup_all();
            emit_log(&app, "error", e.clone());
            return Err(e);
        }

        if let Err(e) = fs::rename(&enc_part_path, &final_local_path) {
            process_mgr.finish_job().await;
            cleanup_all();
            return Err(format!("Failed finalizing encrypted archive: {e}"));
        }
    } else if let Err(e) = fs::rename(&raw_part_path, &final_local_path) {
        process_mgr.finish_job().await;
        cleanup_all();
        return Err(format!("Failed finalizing backup archive: {e}"));
    }

    let meta = match fs::metadata(&final_local_path) {
        Ok(m) => m,
        Err(e) => {
            process_mgr.finish_job().await;
            cleanup_all();
            return Err(format!("Backup created but failed reading metadata: {e}"));
        }
    };

    // Optional Cloud Upload (Cloudflare R2 / AWS S3)
    let cloud_location = if let (Some(target), Some((ak, sk))) = (cloud_target, cloud_creds) {
        let object_key = build_full_object_key(target.prefix.as_deref(), &final_name);
        emit_log(
            &app,
            "info",
            format!("Uploading {} to {}/{}...", final_name, target.bucket, object_key),
        );

        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let upload_res = upload_file_to_cloud(
            &target,
            &ak,
            &sk,
            &final_local_path,
            &object_key,
            &cancel_rx,
            |done, total| {
                if done == total || last_emit.elapsed() >= Duration::from_millis(120) {
                    last_emit = Instant::now();
                    let ev = tracker.lock().expect("tracker lock").snapshot(
                        "uploading",
                        Some(done),
                        Some(total),
                        Some(format!("Uploading to {}...", target.name)),
                    );
                    emit_progress(&app, ev);
                }
            },
        )
        .await;

        match upload_res {
            Ok(loc) => {
                emit_log(&app, "success", format!("Cloud upload complete: {loc}"));
                Some(loc)
            }
            Err(e) => {
                process_mgr.finish_job().await;
                if !needs_local {
                    let _ = fs::remove_file(&final_local_path);
                }
                let phase = if *cancel_rx.borrow() {
                    "cancelled"
                } else {
                    "error"
                };
                let ev = tracker
                    .lock()
                    .expect("tracker lock")
                    .snapshot(phase, None, None, Some(e.clone()));
                emit_progress(&app, ev);
                emit_log(&app, "error", e.clone());
                return Err(e);
            }
        }
    } else {
        None
    };

    if !needs_local {
        let _ = fs::remove_file(&final_local_path);
    }

    process_mgr.finish_job().await;
    let _ = update_last_backup_timestamp(&app, &profile.id);

    let (collections_dumped, total_documents, done_ev) = {
        let mut t = tracker.lock().expect("tracker lock");
        t.finalize_done();
        (
            t.total_collections(),
            t.total_documents(),
            t.snapshot(
                "done",
                Some(meta.len()),
                Some(meta.len()),
                Some(format!("Backup complete ({} bytes)", meta.len())),
            ),
        )
    };
    emit_progress(&app, done_ev);

    let duration_ms = started.elapsed().as_millis();
    emit_log(
        &app,
        "success",
        format!(
            "Backup complete: {} ({} bytes, {} collections) in {:.2}s",
            final_name,
            meta.len(),
            collections_dumped,
            duration_ms as f64 / 1000.0
        ),
    );

    Ok(BackupResult {
        file_path: if needs_local {
            Some(final_local_path.to_string_lossy().to_string())
        } else {
            None
        },
        file_name: final_name,
        size_bytes: meta.len(),
        encrypted: options.encrypt,
        duration_ms,
        collections_dumped,
        total_documents,
        cloud_location,
    })
}
