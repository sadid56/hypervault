use crate::models::HistoryItem;
use chrono::{DateTime, Utc};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[tauri::command]
pub fn list_backups(dir: String) -> Result<Vec<HistoryItem>, String> {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return Ok(vec![]);
    }

    let path = PathBuf::from(trimmed);
    if !path.is_dir() {
        return Ok(vec![]);
    }

    let entries = fs::read_dir(&path)
        .map_err(|e| format!("Failed to read backup directory: {e}"))?;

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let entry_path = entry.path();
        if !entry_path.is_file() {
            continue;
        }
        let file_name = entry_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        let is_gz = file_name.ends_with(".gz");
        let is_enc = file_name.ends_with(".gz.enc");
        if !is_gz && !is_enc {
            continue;
        }

        if let Ok(meta) = entry.metadata() {
            let modified = meta
                .modified()
                .ok()
                .map(|t| DateTime::<Utc>::from(t).to_rfc3339())
                .unwrap_or_default();

            items.push(HistoryItem {
                file_name,
                file_path: entry_path.to_string_lossy().to_string(),
                size_bytes: meta.len(),
                created_at: modified,
                encrypted: is_enc,
            });
        }
    }

    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

#[tauri::command]
pub fn delete_backup_file(file_path: String) -> Result<(), String> {
    let path = PathBuf::from(file_path.trim());
    if !path.is_file() {
        return Err("Backup file not found".to_string());
    }
    fs::remove_file(&path).map_err(|e| format!("Failed to delete backup file: {e}"))
}

#[tauri::command]
pub fn reveal_in_file_manager(file_path: String) -> Result<(), String> {
    let path = PathBuf::from(file_path.trim());
    if !path.exists() {
        return Err("File does not exist".to_string());
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to reveal in Finder: {e}"))?;
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| format!("Failed to reveal in Explorer: {e}"))?;
    }

    #[cfg(target_os = "linux")]
    {
        let target = path.parent().unwrap_or(&path);
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| format!("Failed to open directory: {e}"))?;
    }

    Ok(())
}
