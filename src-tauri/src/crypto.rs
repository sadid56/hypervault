use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::Argon2;
use rand::RngCore;
use std::fs;
use std::path::Path;
use zeroize::Zeroizing;

const MAGIC_HEADER: &[u8; 9] = b"BAKVOENC\x01";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, String> {
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|e| format!("Key derivation failed: {e}"))?;
    Ok(key)
}

/// Encrypts `input_path` to `output_path` using Argon2id + AES-256-GCM.
pub fn encrypt_file(input_path: &Path, output_path: &Path, passphrase: &str) -> Result<(), String> {
    if passphrase.is_empty() {
        return Err("Encryption passphrase cannot be empty".to_string());
    }

    let plaintext = fs::read(input_path)
        .map_err(|e| format!("Failed to read archive for encryption: {e}"))?;

    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| format!("Cipher initialization failed: {e}"))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_ref())
        .map_err(|e| format!("Encryption failed: {e}"))?;

    let mut out = Vec::with_capacity(MAGIC_HEADER.len() + SALT_LEN + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC_HEADER);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);

    fs::write(output_path, out)
        .map_err(|e| format!("Failed to write encrypted archive: {e}"))?;

    Ok(())
}

/// Decrypts `input_path` (`.gz.enc`) to `output_path` (`.gz`) using Argon2id + AES-256-GCM.
pub fn decrypt_file(input_path: &Path, output_path: &Path, passphrase: &str) -> Result<(), String> {
    if passphrase.is_empty() {
        return Err("Decryption passphrase is required for encrypted backups".to_string());
    }

    let data = fs::read(input_path)
        .map_err(|e| format!("Failed to read encrypted file: {e}"))?;

    let header_len = MAGIC_HEADER.len() + SALT_LEN + NONCE_LEN;
    if data.len() <= header_len || &data[..MAGIC_HEADER.len()] != MAGIC_HEADER {
        return Err("Invalid or corrupted encrypted backup file format".to_string());
    }

    let salt_start = MAGIC_HEADER.len();
    let nonce_start = salt_start + SALT_LEN;
    let ct_start = nonce_start + NONCE_LEN;

    let salt = &data[salt_start..nonce_start];
    let nonce_bytes = &data[nonce_start..ct_start];
    let ciphertext = &data[ct_start..];

    let key = derive_key(passphrase, salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| format!("Cipher initialization failed: {e}"))?;
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "Decryption failed — incorrect passphrase or corrupted archive".to_string())?;

    fs::write(output_path, plaintext)
        .map_err(|e| format!("Failed to write temporary decrypted archive: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let dir = std::env::temp_dir().join(format!("bakvo_crypto_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let plain_path = dir.join("sample.gz");
        let enc_path = dir.join("sample.gz.enc");
        let dec_path = dir.join("decrypted.gz");

        let payload = b"hello bakvo encrypted archive payload";
        fs::write(&plain_path, payload).unwrap();

        encrypt_file(&plain_path, &enc_path, "super-secret-pass").unwrap();
        assert!(decrypt_file(&enc_path, &dec_path, "wrong-pass").is_err());

        decrypt_file(&enc_path, &dec_path, "super-secret-pass").unwrap();
        assert_eq!(fs::read(&dec_path).unwrap(), payload);

        let _ = fs::remove_dir_all(&dir);
    }
}
