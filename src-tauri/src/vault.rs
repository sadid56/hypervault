use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager};
use zeroize::Zeroizing;

const VAULT_MAGIC: &[u8; 9] = b"HVAULTK\x01\x00";
const NONCE_LEN: usize = 12;

static MASTER_KEY_CACHE: OnceLock<Mutex<Option<Zeroizing<[u8; 32]>>>> = OnceLock::new();
static VAULT_FILE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn master_key_cache() -> &'static Mutex<Option<Zeroizing<[u8; 32]>>> {
    MASTER_KEY_CACHE.get_or_init(|| Mutex::new(None))
}

fn vault_file_lock() -> &'static Mutex<()> {
    VAULT_FILE_LOCK.get_or_init(|| Mutex::new(()))
}

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir)
}

fn vault_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("vault.enc"))
}

fn key_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join(".vault.key"))
}

fn get_or_create_master_key(app: &AppHandle) -> Result<Zeroizing<[u8; 32]>, String> {
    let mut cache = master_key_cache().lock().expect("master key cache lock");
    if let Some(ref key) = *cache {
        return Ok(key.clone());
    }

    let path = key_file_path(app)?;
    let key = if path.exists() {
        let hex_str = Zeroizing::new(
            fs::read_to_string(&path).map_err(|e| format!("Failed to read vault key: {e}"))?,
        );
        let decoded = Zeroizing::new(
            hex::decode(hex_str.trim())
                .map_err(|e| format!("Corrupted vault key file: {e}"))?,
        );
        if decoded.len() != 32 {
            return Err("Invalid vault key length".to_string());
        }
        let mut arr = Zeroizing::new([0u8; 32]);
        arr.copy_from_slice(&decoded);
        arr
    } else {
        let mut arr = Zeroizing::new([0u8; 32]);
        rand::thread_rng().fill_bytes(arr.as_mut());
        let hex_str = Zeroizing::new(hex::encode(arr.as_ref()));

        let tmp_path = path.with_extension("key.tmp");
        let mut opts = OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp_path)
            .map_err(|e| format!("Failed to create vault key file: {e}"))?;
        file.write_all(hex_str.as_bytes())
            .and_then(|_| file.flush())
            .map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                format!("Failed to write vault key file: {e}")
            })?;
        drop(file);

        fs::rename(&tmp_path, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Failed to save vault key file: {e}")
        })?;
        arr
    };

    *cache = Some(key.clone());
    Ok(key)
}

fn open_vault_map(path: &Path, key: &[u8; 32]) -> Result<HashMap<String, String>, String> {
    if !path.exists() {
        return Ok(HashMap::new());
    }

    let data = fs::read(path).map_err(|e| format!("Failed to read encrypted vault: {e}"))?;
    let header_len = VAULT_MAGIC.len() + NONCE_LEN;
    if data.len() <= header_len || &data[..VAULT_MAGIC.len()] != VAULT_MAGIC {
        return Err("Corrupted encrypted vault format".to_string());
    }

    let nonce_bytes = &data[VAULT_MAGIC.len()..header_len];
    let ciphertext = &data[header_len..];

    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("Vault cipher init failed: {e}"))?;
    let plaintext = cipher
        .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
        .map_err(|_| "Failed to decrypt credential vault".to_string())?;

    let json_str = Zeroizing::new(
        String::from_utf8(plaintext)
            .map_err(|e| format!("Invalid UTF-8 in decrypted vault: {e}"))?,
    );
    serde_json::from_str(&json_str).map_err(|e| format!("Failed to parse credential vault: {e}"))
}

fn seal_vault_map(
    path: &Path,
    key: &[u8; 32],
    map: &HashMap<String, String>,
) -> Result<(), String> {
    let json = Zeroizing::new(
        serde_json::to_string(map).map_err(|e| format!("Failed to serialize vault: {e}"))?,
    );

    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("Vault cipher init failed: {e}"))?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), json.as_bytes())
        .map_err(|e| format!("Failed to encrypt credential vault: {e}"))?;

    let mut out = Vec::with_capacity(VAULT_MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(VAULT_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);

    let tmp_path = path.with_extension("enc.tmp");
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(&tmp_path)
        .map_err(|e| format!("Failed to open temp vault file: {e}"))?;
    file.write_all(&out)
        .and_then(|_| file.flush())
        .map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Failed to write encrypted vault: {e}")
        })?;
    drop(file);

    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Failed to commit encrypted vault: {e}")
    })
}

fn set_secret_at(
    path: &Path,
    master_key: &[u8; 32],
    key: &str,
    value: &str,
) -> Result<(), String> {
    let mut map = open_vault_map(path, master_key).unwrap_or_default();
    map.insert(key.to_string(), value.to_string());
    seal_vault_map(path, master_key, &map)
}

fn get_secret_at(path: &Path, master_key: &[u8; 32], key: &str) -> Result<String, String> {
    let map = match open_vault_map(path, master_key) {
        Ok(m) => m,
        Err(_) => {
            if path.exists() {
                let _ = fs::remove_file(path);
            }
            return Err(
                "Credential vault was reset after the security update. Please click Edit on this profile and re-save your connection URI once."
                    .to_string(),
            );
        }
    };

    if let Some(val) = map.get(key) {
        return Ok(val.clone());
    }

    Err(
        "Connection credentials not found in encrypted vault. Open Edit on this profile and re-save the connection URI once."
            .to_string(),
    )
}

pub fn set_secret(app: &AppHandle, key: &str, value: &str) -> Result<(), String> {
    let path = vault_file_path(app)?;
    let master_key = get_or_create_master_key(app)?;
    let _guard = vault_file_lock().lock().expect("vault file lock");
    set_secret_at(&path, &master_key, key, value)
}

pub fn get_secret(app: &AppHandle, key: &str) -> Result<String, String> {
    let path = vault_file_path(app)?;
    let master_key = get_or_create_master_key(app)?;
    let _guard = vault_file_lock().lock().expect("vault file lock");
    get_secret_at(&path, &master_key, key)
}

pub fn delete_secret(app: &AppHandle, key: &str) {
    if let Ok(path) = vault_file_path(app)
        && path.exists()
        && let Ok(master_key) = get_or_create_master_key(app)
    {
        let _guard = vault_file_lock().lock().expect("vault file lock");
        if let Ok(mut map) = open_vault_map(&path, &master_key)
            && map.remove(key).is_some()
        {
            let _ = seal_vault_map(&path, &master_key, &map);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vault_seal_open_crud_and_wrong_key() {
        let dir =
            std::env::temp_dir().join(format!("hypervault_vault_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vault.enc");

        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);

        let mut map = open_vault_map(&path, &key).unwrap();
        assert!(map.is_empty());

        map.insert(
            "profile:123".to_string(),
            "mongodb+srv://u:p@cluster.example.net/db".to_string(),
        );
        seal_vault_map(&path, &key, &map).unwrap();

        let reopened = open_vault_map(&path, &key).unwrap();
        assert_eq!(
            reopened.get("profile:123").map(String::as_str),
            Some("mongodb+srv://u:p@cluster.example.net/db")
        );

        let wrong_key = [7u8; 32];
        assert!(open_vault_map(&path, &wrong_key).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_vault_recovers_from_stale_vault_file() {
        let dir = std::env::temp_dir().join(format!(
            "hypervault_vault_recover_{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vault.enc");

        let old_key = [1u8; 32];
        let new_key = [2u8; 32];

        set_secret_at(&path, &old_key, "profile:old", "mongodb://old").unwrap();
        assert!(path.exists());

        // Reading with a new key resets the stale vault and returns an actionable error
        let err = get_secret_at(&path, &new_key, "profile:old").unwrap_err();
        assert!(err.contains("re-save"));
        assert!(!path.exists());

        // Saving with the new key cleanly re-initializes vault.enc
        set_secret_at(&path, &new_key, "profile:new", "mongodb://new").unwrap();
        assert_eq!(
            get_secret_at(&path, &new_key, "profile:new").unwrap(),
            "mongodb://new"
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
