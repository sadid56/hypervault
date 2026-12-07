use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{oneshot, Mutex};

#[derive(Default)]
pub struct ProcessManager {
    inner: Arc<Mutex<Option<ActiveJob>>>,
}

struct ActiveJob {
    cancel_tx: oneshot::Sender<()>,
    cleanup_path: Option<PathBuf>,
}

impl ProcessManager {
    pub async fn start_job(
        &self,
        cleanup_path: Option<PathBuf>,
    ) -> Result<oneshot::Receiver<()>, String> {
        let mut guard = self.inner.lock().await;
        if guard.is_some() {
            return Err("Another backup or restore operation is already running".to_string());
        }
        let (tx, rx) = oneshot::channel();
        *guard = Some(ActiveJob {
            cancel_tx: tx,
            cleanup_path,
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
            let _ = job.cancel_tx.send(());
            if let Some(path) = job.cleanup_path {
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
