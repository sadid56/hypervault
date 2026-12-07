use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{watch, Mutex};

#[derive(Default)]
pub struct ProcessManager {
    inner: Arc<Mutex<Option<ActiveJob>>>,
}

struct ActiveJob {
    cancel_tx: watch::Sender<bool>,
    cleanup_paths: Vec<PathBuf>,
}

impl ProcessManager {
    pub async fn start_job(
        &self,
        cleanup_paths: Vec<PathBuf>,
    ) -> Result<watch::Receiver<bool>, String> {
        let mut guard = self.inner.lock().await;
        if guard.is_some() {
            return Err("Another backup or restore operation is already running".to_string());
        }
        let (tx, rx) = watch::channel(false);
        *guard = Some(ActiveJob {
            cancel_tx: tx,
            cleanup_paths,
        });
        Ok(rx)
    }

    pub async fn finish_job(&self) {
        let mut guard = self.inner.lock().await;
        *guard = None;
    }

    pub async fn cancel_active(&self) -> Result<bool, String> {
        let mut guard = self.inner.lock().await;
        if let Some(job) = guard.take() {
            let _ = job.cancel_tx.send(true);
            for path in job.cleanup_paths {
                if path.exists() {
                    let _ = std::fs::remove_file(&path);
                }
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[tauri::command]
pub async fn cancel_active_operation(
    state: tauri::State<'_, ProcessManager>,
) -> Result<bool, String> {
    state.cancel_active().await
}
