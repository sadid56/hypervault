use crate::models::{ToolInfo, ToolsStatus};
use crate::settings::load_settings;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;

fn binary_filename(base: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

fn os_fallback_dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        vec![
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ]
    }
    #[cfg(target_os = "linux")]
    {
        vec![
            PathBuf::from("/usr/bin"),
            PathBuf::from("/usr/local/bin"),
        ]
    }
    #[cfg(target_os = "windows")]
    {
        vec![PathBuf::from(r"C:\Program Files\MongoDB\Tools\100\bin")]
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        vec![]
    }
}

fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

pub fn resolve_tool_path(base_name: &str, custom_override: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = custom_override {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if is_executable_file(&p) {
                return Some(p);
            }
        }
    }

    let filename = binary_filename(base_name);

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(&filename);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }

    for dir in os_fallback_dirs() {
        let candidate = dir.join(&filename);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }

    None
}

fn read_tool_version(path: &Path) -> Option<String> {
    let output = Command::new(path).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .next()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn inspect_tool(name: &str, custom_override: Option<&str>) -> ToolInfo {
    match resolve_tool_path(name, custom_override) {
        Some(path) => {
            let version = read_tool_version(&path);
            ToolInfo {
                name: name.to_string(),
                found: true,
                path: Some(path.to_string_lossy().to_string()),
                version,
            }
        }
        None => ToolInfo {
            name: name.to_string(),
            found: false,
            path: None,
            version: None,
        },
    }
}

fn platform_info() -> (&'static str, &'static str) {
    #[cfg(target_os = "macos")]
    {
        ("macos", "brew install mongodb/brew/mongodb-database-tools")
    }
    #[cfg(target_os = "linux")]
    {
        (
            "linux",
            "Download mongodb-database-tools (.deb / .rpm / .tgz) from mongodb.com/try/download/database-tools",
        )
    }
    #[cfg(target_os = "windows")]
    {
        (
            "windows",
            "winget install MongoDB.DatabaseTools  (or download MSI from mongodb.com/try/download/database-tools)",
        )
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        ("other", "Install mongodb-database-tools and ensure mongodump & mongorestore are in PATH")
    }
}

#[tauri::command]
pub fn detect_tools(app: AppHandle) -> Result<ToolsStatus, String> {
    let settings = load_settings(&app).unwrap_or_default();
    let mongodump = inspect_tool("mongodump", settings.mongodump_path.as_deref());
    let mongorestore = inspect_tool("mongorestore", settings.mongorestore_path.as_deref());
    let (platform, install_hint) = platform_info();

    Ok(ToolsStatus {
        mongodump,
        mongorestore,
        platform: platform.to_string(),
        install_hint: install_hint.to_string(),
    })
}
