use crate::models::{ToolInfo, ToolsStatus};
use crate::settings::load_settings;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

const TOOLS_VERSION: &str = "100.16.0";

fn binary_filename(base: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

fn host_target_triple() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "aarch64-apple-darwin"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "x86_64-apple-darwin"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "x86_64-unknown-linux-gnu"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "aarch64-unknown-linux-gnu"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64"),
    )))]
    {
        "unknown"
    }
}

fn sidecar_filename(base: &str) -> String {
    let triple = host_target_triple();
    if cfg!(target_os = "windows") {
        format!("{base}-{triple}.exe")
    } else {
        format!("{base}-{triple}")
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

fn managed_bin_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?
        .join("bin");
    Ok(dir)
}

fn bundled_candidates(base_name: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let plain = binary_filename(base_name);
    let suffixed = sidecar_filename(base_name);

    if let Ok(exe_path) = env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        // Production Tauri sidecars sit alongside the main executable without target suffix.
        candidates.push(exe_dir.join(&plain));
        candidates.push(exe_dir.join(&suffixed));

        // macOS bundle Resources fallback
        #[cfg(target_os = "macos")]
        if let Some(contents_dir) = exe_dir.parent() {
            candidates.push(contents_dir.join("Resources").join(&plain));
            candidates.push(contents_dir.join("Resources").join("binaries").join(&suffixed));
        }
    }

    // Dev mode fallback: src-tauri/binaries/<tool>-<triple>
    let dev_bin = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join(&suffixed);
    candidates.push(dev_bin);

    candidates
}

pub fn resolve_tool_path(
    app: &AppHandle,
    base_name: &str,
    custom_override: Option<&str>,
) -> Option<(PathBuf, &'static str)> {
    // 1. User custom override in Settings
    if let Some(custom) = custom_override {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if is_executable_file(&p) {
                return Some((p, "custom"));
            }
        }
    }

    // 2. Bundled sidecar packaged inside HyperVault
    for candidate in bundled_candidates(base_name) {
        if is_executable_file(&candidate) {
            return Some((candidate, "bundled"));
        }
    }

    let filename = binary_filename(base_name);

    // 3. App-managed bin directory (installed via one-click fallback)
    if let Ok(bin_dir) = managed_bin_dir(app) {
        let candidate = bin_dir.join(&filename);
        if is_executable_file(&candidate) {
            return Some((candidate, "managed"));
        }
    }

    // 4. System PATH & OS fallback directories
    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(&filename);
            if is_executable_file(&candidate) {
                return Some((candidate, "system"));
            }
        }
    }

    for dir in os_fallback_dirs() {
        let candidate = dir.join(&filename);
        if is_executable_file(&candidate) {
            return Some((candidate, "system"));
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

fn inspect_tool(app: &AppHandle, name: &str, custom_override: Option<&str>) -> ToolInfo {
    match resolve_tool_path(app, name, custom_override) {
        Some((path, source)) => {
            let version = read_tool_version(&path);
            ToolInfo {
                name: name.to_string(),
                found: true,
                source: source.to_string(),
                path: Some(path.to_string_lossy().to_string()),
                version,
            }
        }
        None => ToolInfo {
            name: name.to_string(),
            found: false,
            source: "missing".to_string(),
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

fn download_archive_spec() -> Result<(String, bool), String> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Ok((
            format!("https://fastdl.mongodb.org/tools/db/mongodb-database-tools-macos-arm64-{TOOLS_VERSION}.zip"),
            false,
        ))
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Ok((
            format!("https://fastdl.mongodb.org/tools/db/mongodb-database-tools-macos-x86_64-{TOOLS_VERSION}.zip"),
            false,
        ))
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Ok((
            format!("https://fastdl.mongodb.org/tools/db/mongodb-database-tools-ubuntu2204-x86_64-{TOOLS_VERSION}.tgz"),
            true,
        ))
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        Ok((
            format!("https://fastdl.mongodb.org/tools/db/mongodb-database-tools-windows-x86_64-{TOOLS_VERSION}.zip"),
            false,
        ))
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
    )))]
    {
        Err("Automatic tool download is not supported for this OS/architecture".to_string())
    }
}

fn find_file_recursive(dir: &Path, filename: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, filename) {
                return Some(found);
            }
        } else if p.file_name().and_then(|n| n.to_str()) == Some(filename) {
            return Some(p);
        }
    }
    None
}

#[tauri::command]
pub fn detect_tools(app: AppHandle) -> Result<ToolsStatus, String> {
    let settings = load_settings(&app).unwrap_or_default();
    let mongodump = inspect_tool(&app, "mongodump", settings.mongodump_path.as_deref());
    let mongorestore = inspect_tool(&app, "mongorestore", settings.mongorestore_path.as_deref());
    let (platform, install_hint) = platform_info();

    Ok(ToolsStatus {
        mongodump,
        mongorestore,
        platform: platform.to_string(),
        install_hint: install_hint.to_string(),
    })
}

#[tauri::command]
pub async fn install_builtin_tools(app: AppHandle) -> Result<ToolsStatus, String> {
    let (url, is_tgz) = download_archive_spec()?;
    let bin_dir = managed_bin_dir(&app)?;
    fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("Failed to create managed bin directory: {e}"))?;

    let tmp_dir = std::env::temp_dir().join(format!("hypervault_tools_{}", Uuid::new_v4()));
    let extract_dir = tmp_dir.join("extract");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create temp extraction directory: {e}"))?;

    let archive_path = tmp_dir.join(if is_tgz { "tools.tgz" } else { "tools.zip" });

    let install_res: Result<(), String> = async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(180))
            .build()
            .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to download MongoDB Database Tools: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "Download failed with HTTP {}",
                resp.status().as_u16()
            ));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Failed reading downloaded archive: {e}"))?;
        fs::write(&archive_path, &bytes)
            .map_err(|e| format!("Failed writing archive to temp file: {e}"))?;

        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let status = if is_tgz {
                Command::new("tar")
                    .arg("-xzf")
                    .arg(&archive_path)
                    .arg("-C")
                    .arg(&extract_dir)
                    .status()
            } else if cfg!(target_os = "windows") {
                Command::new("powershell")
                    .args([
                        "-NoProfile",
                        "-Command",
                        &format!(
                            "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                            archive_path.display(),
                            extract_dir.display()
                        ),
                    ])
                    .status()
            } else {
                Command::new("unzip")
                    .arg("-q")
                    .arg(&archive_path)
                    .arg("-d")
                    .arg(&extract_dir)
                    .status()
            }
            .map_err(|e| format!("Failed to extract tools archive: {e}"))?;

            if !status.success() {
                return Err("Extraction command exited with an error".to_string());
            }

            for base in ["mongodump", "mongorestore"] {
                let fname = binary_filename(base);
                let src = find_file_recursive(&extract_dir, &fname).ok_or_else(|| {
                    format!("Could not find {fname} inside downloaded archive")
                })?;
                let dst = bin_dir.join(&fname);
                fs::copy(&src, &dst)
                    .map_err(|e| format!("Failed to install {fname}: {e}"))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&dst)
                        .map_err(|e| format!("Failed reading permissions: {e}"))?
                        .permissions();
                    perms.set_mode(0o755);
                    fs::set_permissions(&dst, perms)
                        .map_err(|e| format!("Failed setting permissions: {e}"))?;
                }
            }

            Ok(())
        })
        .await
        .map_err(|e| format!("Extraction task panicked: {e}"))?
    }
    .await;

    let _ = fs::remove_dir_all(&tmp_dir);
    install_res?;
    detect_tools(app)
}
