use crate::models::{Profile, ProfileInput, TestConnectionResult};
use crate::providers::mongodb;
use crate::redact::{mask_host_from_uri, redact_uri};
use crate::settings::load_settings;
use crate::tools::resolve_tool_path;
use crate::vault;
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

fn profiles_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir.join("profiles.json"))
}

fn collection_stats_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir.join("collection_stats.json"))
}

fn load_all_collection_stats(app: &AppHandle) -> HashMap<String, HashMap<String, u64>> {
    let Ok(path) = collection_stats_file_path(app) else {
        return HashMap::new();
    };
    let Ok(content) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

pub fn load_profile_collection_stats(app: &AppHandle, profile_id: &str) -> HashMap<String, u64> {
    load_all_collection_stats(app)
        .remove(profile_id)
        .unwrap_or_default()
}

pub fn save_profile_collection_stats(
    app: &AppHandle,
    profile_id: &str,
    counts: HashMap<String, u64>,
) {
    if counts.is_empty() {
        return;
    }
    let Ok(path) = collection_stats_file_path(app) else {
        return;
    };
    let mut all = load_all_collection_stats(app);
    all.insert(profile_id.to_string(), counts);
    if let Ok(content) = serde_json::to_string(&all) {
        let _ = fs::write(&path, content);
    }
}

fn delete_profile_collection_stats(app: &AppHandle, profile_id: &str) {
    let Ok(path) = collection_stats_file_path(app) else {
        return;
    };
    let mut all = load_all_collection_stats(app);
    if all.remove(profile_id).is_some()
        && let Ok(content) = serde_json::to_string(&all)
    {
        let _ = fs::write(&path, content);
    }
}

pub fn load_profiles(app: &AppHandle) -> Result<Vec<Profile>, String> {
    let path = profiles_file_path(app)?;
    if !path.exists() {
        return Ok(vec![]);
    }
    let content =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read profiles.json: {e}"))?;
    serde_json::from_str(&content).map_err(|e| format!("Failed to parse profiles.json: {e}"))
}

pub fn save_profiles(app: &AppHandle, profiles: &[Profile]) -> Result<(), String> {
    let path = profiles_file_path(app)?;
    let content = serde_json::to_string_pretty(profiles)
        .map_err(|e| format!("Failed to serialize profiles: {e}"))?;
    fs::write(&path, content).map_err(|e| format!("Failed to write profiles.json: {e}"))
}

pub fn store_profile_uri(app: &AppHandle, profile_id: &str, uri: &str) -> Result<(), String> {
    vault::set_secret(app, &format!("profile:{profile_id}"), uri.trim())
}

pub fn get_profile_uri(app: &AppHandle, profile_id: &str) -> Result<String, String> {
    vault::get_secret(app, &format!("profile:{profile_id}"))
}

fn delete_profile_uri(app: &AppHandle, profile_id: &str) {
    vault::delete_secret(app, &format!("profile:{profile_id}"));
}

pub fn update_last_backup_timestamp(app: &AppHandle, profile_id: &str) -> Result<(), String> {
    let mut profiles = load_profiles(app)?;
    if let Some(profile) = profiles.iter_mut().find(|p| p.id == profile_id) {
        profile.last_backup_at = Some(Utc::now().to_rfc3339());
        save_profiles(app, &profiles)?;
    }
    Ok(())
}

#[tauri::command]
pub fn list_profiles(app: AppHandle) -> Result<Vec<Profile>, String> {
    load_profiles(&app)
}

#[tauri::command]
pub fn save_profile(app: AppHandle, input: ProfileInput) -> Result<Profile, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("Profile name is required".to_string());
    }

    let mut profiles = load_profiles(&app)?;
    let now = Utc::now().to_rfc3339();

    if let Some(existing_id) = input.id.filter(|id| !id.trim().is_empty()) {
        let idx = profiles
            .iter()
            .position(|p| p.id == existing_id)
            .ok_or_else(|| "Profile not found".to_string())?;

        if let Some(uri) = input.uri.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
            store_profile_uri(&app, &existing_id, uri)?;
            profiles[idx].masked_host = mask_host_from_uri(uri);
        }

        profiles[idx].name = name;
        profiles[idx].env = input.env;
        profiles[idx].provider = input.provider;

        let updated = profiles[idx].clone();
        save_profiles(&app, &profiles)?;
        Ok(updated)
    } else {
        let uri = input
            .uri
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .ok_or_else(|| "Connection URI is required for a new profile".to_string())?;

        let id = Uuid::new_v4().to_string();
        store_profile_uri(&app, &id, uri)?;

        let profile = Profile {
            id,
            name,
            env: input.env,
            provider: input.provider,
            masked_host: mask_host_from_uri(uri),
            last_backup_at: None,
            created_at: now,
        };

        profiles.push(profile.clone());
        save_profiles(&app, &profiles)?;
        Ok(profile)
    }
}

#[tauri::command]
pub fn delete_profile(app: AppHandle, profile_id: String) -> Result<(), String> {
    let mut profiles = load_profiles(&app)?;
    let before = profiles.len();
    profiles.retain(|p| p.id != profile_id);
    if profiles.len() == before {
        return Err("Profile not found".to_string());
    }
    save_profiles(&app, &profiles)?;
    delete_profile_uri(&app, &profile_id);
    delete_profile_collection_stats(&app, &profile_id);
    Ok(())
}

#[tauri::command]
pub async fn test_connection(app: AppHandle, profile_id: String) -> Result<TestConnectionResult, String> {
    let settings = load_settings(&app).unwrap_or_default();
    let (mongodump_path, _) = resolve_tool_path(&app, "mongodump", settings.mongodump_path.as_deref())
        .ok_or_else(|| "mongodump binary not found. Use Install Built-in Tools or configure its path in Settings.".to_string())?;

    let uri = get_profile_uri(&app, &profile_id)?;
    let started = Instant::now();

    match mongodb::test_connection(&mongodump_path, &uri).await {
        Ok(()) => Ok(TestConnectionResult {
            ok: true,
            message: "Connection successful".to_string(),
            duration_ms: started.elapsed().as_millis(),
        }),
        Err(err) => Ok(TestConnectionResult {
            ok: false,
            message: redact_uri(&err, Some(&uri)),
            duration_ms: started.elapsed().as_millis(),
        }),
    }
}
