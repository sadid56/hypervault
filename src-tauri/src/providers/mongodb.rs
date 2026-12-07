use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;
use uuid::Uuid;

/// Ephemeral YAML config file holding `uri: "..."` with restrictive `0600` permissions
/// on Unix so database credentials never appear in OS process tables (`ps aux`).
/// Automatically zeroed and removed on `Drop`.
pub struct TempMongoConfig {
    path: PathBuf,
}

impl TempMongoConfig {
    pub fn new(uri: &str) -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!("hypervault_cfg_{}.yaml", Uuid::new_v4()));

        let mut options = OpenOptions::new();
        options.write(true).create_new(true);

        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options
            .open(&path)
            .map_err(|e| format!("Failed to create secure temp config: {e}"))?;

        let escaped_uri = serde_json::to_string(uri.trim())
            .map_err(|e| format!("Failed to encode MongoDB URI: {e}"))?;
        let yaml = format!("uri: {escaped_uri}\n");

        file.write_all(yaml.as_bytes())
            .and_then(|_| file.flush())
            .map_err(|e| {
                let _ = fs::remove_file(&path);
                format!("Failed to write secure temp config: {e}")
            })?;

        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempMongoConfig {
    fn drop(&mut self) {
        if self.path.exists() {
            let _ = fs::write(&self.path, vec![0u8; 128]);
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Checks whether a MongoDB URI specifies a database name in its path.
pub fn uri_has_database(uri: &str) -> bool {
    let trimmed = uri.trim();
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    let without_query = without_scheme
        .split_once('?')
        .map(|(before, _)| before)
        .unwrap_or(without_scheme);

    match without_query.split_once('/') {
        Some((_, db_part)) => !db_part.trim_matches('/').is_empty(),
        None => false,
    }
}

fn clean_mongodump_error(raw: &str) -> String {
    let cleaned_lines: Vec<String> = raw
        .lines()
        .map(|line| {
            // Strip leading `2026-12-07T16:22:43.743+0600\t` timestamp prefix
            if let Some((_, rest)) = line.split_once('\t') {
                rest.trim().to_string()
            } else {
                line.trim().to_string()
            }
        })
        .filter(|l| !l.is_empty() && !l.starts_with("try 'mongodump --help'"))
        .collect();

    if cleaned_lines.is_empty() {
        raw.trim().to_string()
    } else {
        cleaned_lines.join(" ")
    }
}

/// Tests MongoDB connectivity by invoking `mongodump --config=...` against a nonexistent
/// collection into a temporary directory with an 8-second timeout.
pub async fn test_connection(mongodump_path: &Path, uri: &str) -> Result<(), String> {
    let cfg = TempMongoConfig::new(uri)?;
    let temp_dir = std::env::temp_dir().join(format!("hypervault_ping_{}", Uuid::new_v4()));

    let mut cmd = Command::new(mongodump_path);
    cmd.arg(format!("--config={}", cfg.path().display()));
    if !uri_has_database(uri) {
        cmd.arg("--db=admin");
    }
    cmd.arg("--collection=__hypervault_conn_check__")
        .arg("--quiet")
        .arg(format!("--out={}", temp_dir.display()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let fut = cmd.output();
    let result = timeout(Duration::from_secs(8), fut).await;
    let _ = fs::remove_dir_all(&temp_dir);

    match result {
        Ok(Ok(output)) => {
            if output.status.success() {
                Ok(())
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stdout = String::from_utf8_lossy(&output.stdout);
                let raw = if !stderr.trim().is_empty() {
                    stderr.as_ref()
                } else {
                    stdout.as_ref()
                };
                let msg = clean_mongodump_error(raw);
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
    config_path: &Path,
    archive_path: &Path,
    secondary_preferred: bool,
    gzip: bool,
    oplog: bool,
    parallel_collections: u8,
) -> Vec<String> {
    let parallel = parallel_collections.clamp(1, 16);
    let mut args = vec![format!("--config={}", config_path.display())];
    if secondary_preferred {
        args.push("--readPreference=secondaryPreferred".to_string());
    }
    if oplog {
        args.push("--oplog".to_string());
    }
    args.push(format!("--numParallelCollections={parallel}"));
    args.push("--verbose=2".to_string());
    args.push(format!("--archive={}", archive_path.display()));
    if gzip {
        args.push("--gzip".to_string());
    }
    args
}

pub fn build_mongorestore_args(
    config_path: &Path,
    archive_path: &Path,
    gzip: bool,
    drop_collections: bool,
) -> Vec<String> {
    let mut args = vec![
        format!("--config={}", config_path.display()),
        "--verbose=2".to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uri_has_database() {
        assert!(uri_has_database(
            "mongodb+srv://user:pass@cluster0.txoyodh.mongodb.net/mydb?retryWrites=true"
        ));
        assert!(uri_has_database("mongodb://127.0.0.1:27017/willro"));
        assert!(!uri_has_database(
            "mongodb+srv://user:pass@cluster0.txoyodh.mongodb.net/?retryWrites=true"
        ));
        assert!(!uri_has_database("mongodb://127.0.0.1:27017"));
        assert!(!uri_has_database("mongodb://127.0.0.1:27017/"));
    }
}
