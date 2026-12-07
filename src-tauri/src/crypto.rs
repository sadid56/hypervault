use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use argon2::Argon2;
use rand::RngCore;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::Path;
use zeroize::Zeroizing;

const MAGIC_V1: &[u8; 9] = b"BAKVOENC\x01";
const MAGIC_V2_LEGACY: &[u8; 9] = b"BAKVOENC\x02";
const MAGIC_V2: &[u8; 9] = b"HVAULTEN\x02";
const SALT_LEN: usize = 16;
const V1_NONCE_LEN: usize = 12;
const V2_PREFIX_LEN: usize = 8;
const DEFAULT_CHUNK_SIZE: usize = 1024 * 1024; // 1 MiB
const GCM_TAG_LEN: usize = 16;

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, String> {
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|e| format!("Key derivation failed: {e}"))?;
    Ok(key)
}

fn make_chunk_nonce(prefix: &[u8; V2_PREFIX_LEN], chunk_index: u32) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[..V2_PREFIX_LEN].copy_from_slice(prefix);
    nonce[V2_PREFIX_LEN..].copy_from_slice(&chunk_index.to_be_bytes());
    nonce
}

fn make_chunk_aad(chunk_index: u32, is_final: bool) -> [u8; 5] {
    let mut aad = [0u8; 5];
    aad[..4].copy_from_slice(&chunk_index.to_be_bytes());
    aad[4] = u8::from(is_final);
    aad
}

/// Encrypts `input_path` to `output_path` using streaming 1 MiB chunked Argon2id + AES-256-GCM (v2).
pub fn encrypt_file_with_progress<F>(
    input_path: &Path,
    output_path: &Path,
    passphrase: &str,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u64, u64),
{
    if passphrase.is_empty() {
        return Err("Encryption passphrase cannot be empty".to_string());
    }

    let total_bytes = fs::metadata(input_path)
        .map_err(|e| format!("Failed to read input archive metadata: {e}"))?
        .len();

    let in_file = File::open(input_path)
        .map_err(|e| format!("Failed to open archive for encryption: {e}"))?;
    let out_file = File::create(output_path)
        .map_err(|e| format!("Failed to create encrypted archive: {e}"))?;

    let mut reader = BufReader::with_capacity(DEFAULT_CHUNK_SIZE, in_file);
    let mut writer = BufWriter::with_capacity(DEFAULT_CHUNK_SIZE, out_file);

    let mut salt = [0u8; SALT_LEN];
    let mut prefix = [0u8; V2_PREFIX_LEN];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut prefix);

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| format!("Cipher initialization failed: {e}"))?;

    // Header: [9B magic][16B salt][8B nonce prefix][4B chunk_size_le]
    writer
        .write_all(MAGIC_V2)
        .and_then(|_| writer.write_all(&salt))
        .and_then(|_| writer.write_all(&prefix))
        .and_then(|_| writer.write_all(&(DEFAULT_CHUNK_SIZE as u32).to_le_bytes()))
        .map_err(|e| format!("Failed to write encryption header: {e}"))?;

    let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
    let mut chunk_index: u32 = 0;
    let mut bytes_done: u64 = 0;
    on_progress(0, total_bytes);

    loop {
        let mut filled = 0;
        while filled < DEFAULT_CHUNK_SIZE {
            match reader.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(format!("Failed reading archive during encryption: {e}")),
            }
        }

        if filled == 0 {
            // Write authenticated EOF marker chunk so truncation is detected.
            let nonce_bytes = make_chunk_nonce(&prefix, chunk_index);
            let aad = make_chunk_aad(chunk_index, true);
            let ct = cipher
                .encrypt(
                    Nonce::from_slice(&nonce_bytes),
                    Payload {
                        msg: &[],
                        aad: &aad,
                    },
                )
                .map_err(|e| format!("Encryption failed on final marker: {e}"))?;
            writer
                .write_all(&(ct.len() as u32).to_le_bytes())
                .and_then(|_| writer.write_all(&ct))
                .map_err(|e| format!("Failed writing final encrypted chunk: {e}"))?;
            break;
        }

        let nonce_bytes = make_chunk_nonce(&prefix, chunk_index);
        let aad = make_chunk_aad(chunk_index, false);
        let ct = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &buf[..filled],
                    aad: &aad,
                },
            )
            .map_err(|e| format!("Encryption failed: {e}"))?;

        writer
            .write_all(&(ct.len() as u32).to_le_bytes())
            .and_then(|_| writer.write_all(&ct))
            .map_err(|e| format!("Failed writing encrypted chunk: {e}"))?;

        chunk_index = chunk_index
            .checked_add(1)
            .ok_or_else(|| "Archive exceeds maximum supported chunk count".to_string())?;
        bytes_done += filled as u64;
        on_progress(bytes_done, total_bytes);
    }

    writer
        .flush()
        .map_err(|e| format!("Failed flushing encrypted archive: {e}"))?;
    Ok(())
}

#[allow(dead_code)]
pub fn encrypt_file(input_path: &Path, output_path: &Path, passphrase: &str) -> Result<(), String> {
    encrypt_file_with_progress(input_path, output_path, passphrase, |_, _| {})
}

/// Decrypts `input_path` (`.gz.enc` v1 or v2) to `output_path` (`.gz`).
pub fn decrypt_file_with_progress<F>(
    input_path: &Path,
    output_path: &Path,
    passphrase: &str,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u64, u64),
{
    if passphrase.is_empty() {
        return Err("Decryption passphrase is required for encrypted backups".to_string());
    }

    let total_bytes = fs::metadata(input_path)
        .map_err(|e| format!("Failed to read encrypted archive metadata: {e}"))?
        .len();

    let mut in_file = File::open(input_path)
        .map_err(|e| format!("Failed to open encrypted file: {e}"))?;

    let mut magic = [0u8; 9];
    in_file
        .read_exact(&mut magic)
        .map_err(|_| "Invalid or corrupted encrypted backup file format".to_string())?;

    if &magic == MAGIC_V1 {
        drop(in_file);
        on_progress(0, total_bytes);
        let res = decrypt_v1(input_path, output_path, passphrase);
        if res.is_ok() {
            on_progress(total_bytes, total_bytes);
        }
        return res;
    }

    if &magic != MAGIC_V2 && &magic != MAGIC_V2_LEGACY {
        return Err("Invalid or corrupted encrypted backup file format".to_string());
    }

    let mut salt = [0u8; SALT_LEN];
    let mut prefix = [0u8; V2_PREFIX_LEN];
    let mut chunk_size_bytes = [0u8; 4];
    in_file
        .read_exact(&mut salt)
        .and_then(|_| in_file.read_exact(&mut prefix))
        .and_then(|_| in_file.read_exact(&mut chunk_size_bytes))
        .map_err(|_| "Corrupted encrypted backup header".to_string())?;

    let chunk_size = u32::from_le_bytes(chunk_size_bytes) as usize;
    if chunk_size == 0 || chunk_size > 16 * 1024 * 1024 {
        return Err("Invalid chunk size in encrypted archive".to_string());
    }

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| format!("Cipher initialization failed: {e}"))?;

    let out_file = File::create(output_path)
        .map_err(|e| format!("Failed to create temporary decrypted archive: {e}"))?;
    let mut reader = BufReader::with_capacity(chunk_size + GCM_TAG_LEN + 4, in_file);
    let mut writer = BufWriter::with_capacity(chunk_size, out_file);

    let mut chunk_index: u32 = 0;
    let mut saw_eof = false;
    let mut bytes_read: u64 = (MAGIC_V2.len() + SALT_LEN + V2_PREFIX_LEN + 4) as u64;
    on_progress(bytes_read.min(total_bytes), total_bytes);

    loop {
        let mut len_buf = [0u8; 4];
        match reader.read_exact(&mut len_buf) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("Failed reading encrypted archive: {e}")),
        }

        if saw_eof {
            return Err("Corrupted encrypted archive: unexpected trailing data".to_string());
        }

        let ct_len = u32::from_le_bytes(len_buf) as usize;
        if ct_len < GCM_TAG_LEN || ct_len > chunk_size + GCM_TAG_LEN {
            return Err("Corrupted encrypted archive: invalid chunk length".to_string());
        }

        let mut ct = vec![0u8; ct_len];
        reader
            .read_exact(&mut ct)
            .map_err(|_| "Corrupted encrypted archive: truncated chunk".to_string())?;

        let is_final = ct_len == GCM_TAG_LEN;
        let nonce_bytes = make_chunk_nonce(&prefix, chunk_index);
        let aad = make_chunk_aad(chunk_index, is_final);

        let plaintext = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &ct,
                    aad: &aad,
                },
            )
            .map_err(|_| {
                "Decryption failed — incorrect passphrase or corrupted archive".to_string()
            })?;

        if is_final {
            saw_eof = true;
        } else {
            writer
                .write_all(&plaintext)
                .map_err(|e| format!("Failed writing decrypted archive: {e}"))?;
        }

        chunk_index = chunk_index
            .checked_add(1)
            .ok_or_else(|| "Encrypted archive exceeds maximum chunk count".to_string())?;
        bytes_read += 4 + ct_len as u64;
        on_progress(bytes_read.min(total_bytes), total_bytes);
    }

    if !saw_eof {
        return Err("Decryption failed — encrypted archive is truncated".to_string());
    }

    writer
        .flush()
        .map_err(|e| format!("Failed flushing decrypted archive: {e}"))?;
    Ok(())
}

fn decrypt_v1(input_path: &Path, output_path: &Path, passphrase: &str) -> Result<(), String> {
    let data = fs::read(input_path)
        .map_err(|e| format!("Failed to read encrypted file: {e}"))?;

    let header_len = MAGIC_V1.len() + SALT_LEN + V1_NONCE_LEN;
    if data.len() <= header_len || &data[..MAGIC_V1.len()] != MAGIC_V1 {
        return Err("Invalid or corrupted encrypted backup file format".to_string());
    }

    let salt_start = MAGIC_V1.len();
    let nonce_start = salt_start + SALT_LEN;
    let ct_start = nonce_start + V1_NONCE_LEN;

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

#[allow(dead_code)]
pub fn decrypt_file(input_path: &Path, output_path: &Path, passphrase: &str) -> Result<(), String> {
    decrypt_file_with_progress(input_path, output_path, passphrase, |_, _| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip_small() {
        let dir = std::env::temp_dir().join(format!("hypervault_crypto_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let plain_path = dir.join("sample.gz");
        let enc_path = dir.join("sample.gz.enc");
        let dec_path = dir.join("decrypted.gz");

        let payload = b"hello hypervault encrypted archive payload";
        fs::write(&plain_path, payload).unwrap();

        encrypt_file(&plain_path, &enc_path, "super-secret-pass").unwrap();
        assert!(decrypt_file(&enc_path, &dec_path, "wrong-pass").is_err());

        decrypt_file(&enc_path, &dec_path, "super-secret-pass").unwrap();
        assert_eq!(fs::read(&dec_path).unwrap(), payload);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip_multi_chunk_and_truncation() {
        let dir =
            std::env::temp_dir().join(format!("hypervault_crypto_multi_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let plain_path = dir.join("large.gz");
        let enc_path = dir.join("large.gz.enc");
        let dec_path = dir.join("large_dec.gz");

        // 2.5 MiB -> exercises 3 data chunks + EOF marker chunk
        let payload: Vec<u8> = (0..(2 * 1024 * 1024 + 512 * 1024))
            .map(|i| (i % 251) as u8)
            .collect();
        fs::write(&plain_path, &payload).unwrap();

        let mut progress_calls = 0usize;
        encrypt_file_with_progress(&plain_path, &enc_path, "chunk-pass", |_, _| {
            progress_calls += 1;
        })
        .unwrap();
        assert!(progress_calls >= 3);

        decrypt_file(&enc_path, &dec_path, "chunk-pass").unwrap();
        assert_eq!(fs::read(&dec_path).unwrap(), payload);

        // Truncate final EOF marker -> must fail
        let mut bytes = fs::read(&enc_path).unwrap();
        bytes.truncate(bytes.len() - 10);
        let trunc_path = dir.join("trunc.gz.enc");
        fs::write(&trunc_path, &bytes).unwrap();
        assert!(decrypt_file(&trunc_path, &dec_path, "chunk-pass").is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
