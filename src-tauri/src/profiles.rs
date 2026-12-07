use crate::models::{Profile, ProfileInput, TestConnectionResult};
use crate::providers::mongodb;
use crate::redact::{mask_host_from_uri, redact_uri};
use crate::settings::load_settings;
use crate::tools::resolve_tool_path;
use chrono::Utc;
use keyring::Entry;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

const KEYRING_SERVICE: &str = "com.bakvo.app";

fn profiles_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir.join("profiles.json"))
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

fn keyring_entry(profile_id: &str) -> Result<Entry, String> {
    Entry::new(KEYRING_SERVICE, &format!("profile:{profile_id}"))
        .map_err(|e| format!("Failed to access OS Keychain: {e}"))
}

pub fn store_profile_uri(profile_id: &str, uri: &str) -> Result<(), String> {
    let entry = keyring_entry(profile_id)?;
    entry
        .set_password(uri.trim())
        .map_err(|e| format!("Failed to save connection URI to OS Keychain: {e}"))
}

pub fn get_profile_uri(profile_id: &str) -> Result<String, String> {
    let entry = keyring_entry(profile_id)?;
    entry
        .get_password()
        .map_err(|e| format!("Failed to read connection URI from OS Keychain: {e}"))
}

fn delete_profile_uri(profile_id: &str) {
    if let Ok(entry) = keyring_entry(profile_id) {
        let _ = entry.delete_credential();
    }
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
            store_profile_uri(&existing_id, uri)?;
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
        store_profile_uri(&id, uri)?;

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
    delete_profile_uri(&profile_id);
    Ok(())
}

#[tauri::command]
pub async fn test_connection(app: AppHandle, profile_id: String) -> Result<TestConnectionResult, String> {
    let settings = load_settings(&app).unwrap_or_default();
    let mongodump_path = resolve_tool_path("mongodump", settings.mongodump_path.as_deref())
        .ok_or_else(|| "mongodump binary not found. Please install mongodb-database-tools or configure its path in Settings.".to_string())?;

    let uri = get_profile_uri(&profile_id)?;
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
