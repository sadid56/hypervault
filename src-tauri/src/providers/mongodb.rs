use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;
use uuid::Uuid;

/// Tests MongoDB connectivity by invoking `mongodump` against an empty/nonexistent
/// database into a temporary directory with an 8-second timeout.
pub async fn test_connection(mongodump_path: &Path, uri: &str) -> Result<(), String> {
    let temp_dir = std::env::temp_dir().join(format!("bakvo_ping_{}", Uuid::new_v4()));
    let mut cmd = Command::new(mongodump_path);
    cmd.arg(format!("--uri={uri}"))
        .arg("--db=__bakvo_conn_check__")
        .arg("--quiet")
        .arg(format!("--out={}", temp_dir.display()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let fut = cmd.output();
    let result = timeout(Duration::from_secs(8), fut).await;
    let _ = std::fs::remove_dir_all(&temp_dir);

    match result {
        Ok(Ok(output)) => {
            if output.status.success() {
                Ok(())
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let msg = if !stderr.is_empty() { stderr } else { stdout };
                Err(if msg.is_empty() {
                    format!("Connection failed with exit code {:?}", output.status.code())
                } else {
                    msg
                })
            }
        }
        Ok(Err(e)) => Err(format!("Failed to execute mongodump: {e}")),
        Err(_) => Err("Connection timed out after 8 seconds".to_string()),
    }
}

pub fn build_mongodump_args(
    uri: &str,
    archive_path: &Path,
    secondary_preferred: bool,
    gzip: bool,
) -> Vec<String> {
    let mut args = vec![format!("--uri={uri}")];
    if secondary_preferred {
        args.push("--readPreference=secondaryPreferred".to_string());
    }
    args.push(format!("--archive={}", archive_path.display()));
    if gzip {
        args.push("--gzip".to_string());
    }
    args
}

pub fn build_mongorestore_args(
    uri: &str,
    archive_path: &Path,
    gzip: bool,
    drop_collections: bool,
) -> Vec<String> {
    let mut args = vec![
        format!("--uri={uri}"),
        format!("--archive={}", archive_path.display()),
    ];
    if gzip {
        args.push("--gzip".to_string());
    }
    if drop_collections {
        args.push("--drop".to_string());
    }
    args
}
