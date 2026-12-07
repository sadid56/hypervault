use crate::models::{CloudProvider, CloudTarget, CloudTargetInput, TestConnectionResult};
use crate::vault;
use chrono::Utc;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tokio::sync::watch;
use url::Url;
use uuid::Uuid;

const MULTIPART_CHUNK_SIZE: usize = 8 * 1024 * 1024; // 8 MiB

const AWS_URI_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

fn cloud_targets_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {e}"))?;
    Ok(dir.join("cloud_targets.json"))
}

pub fn load_cloud_targets(app: &AppHandle) -> Result<Vec<CloudTarget>, String> {
    let path = cloud_targets_file_path(app)?;
    if !path.exists() {
        return Ok(vec![]);
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read cloud_targets.json: {e}"))?;
    serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse cloud_targets.json: {e}"))
}

fn save_cloud_targets_to_disk(app: &AppHandle, targets: &[CloudTarget]) -> Result<(), String> {
    let path = cloud_targets_file_path(app)?;
    let content = serde_json::to_string_pretty(targets)
        .map_err(|e| format!("Failed to serialize cloud targets: {e}"))?;
    fs::write(&path, content).map_err(|e| format!("Failed to write cloud_targets.json: {e}"))
}

#[derive(Serialize, Deserialize)]
struct CloudCredsSecret {
    ak: String,
    sk: String,
}

pub fn store_cloud_credentials(
    app: &AppHandle,
    target_id: &str,
    access_key_id: &str,
    secret_access_key: &str,
) -> Result<(), String> {
    let payload = serde_json::to_string(&CloudCredsSecret {
        ak: access_key_id.trim().to_string(),
        sk: secret_access_key.trim().to_string(),
    })
    .map_err(|e| format!("Failed to encode cloud credentials: {e}"))?;
    vault::set_secret(app, &format!("cloud:{target_id}"), &payload)
}

pub fn get_cloud_credentials(
    app: &AppHandle,
    target_id: &str,
) -> Result<(String, String), String> {
    let key = format!("cloud:{target_id}");
    if let Ok(raw) = vault::get_secret(app, &key) {
        let creds: CloudCredsSecret = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to decode cloud credentials: {e}"))?;
        return Ok((creds.ak, creds.sk));
    }

    Err(
        "Cloud credentials not found in encrypted vault. Open Edit on this storage target and re-save your keys once."
            .to_string(),
    )
}

fn delete_cloud_credentials(app: &AppHandle, target_id: &str) {
    vault::delete_secret(app, &format!("cloud:{target_id}"));
}

pub fn mask_access_key(ak: &str) -> String {
    let trimmed = ak.trim();
    if trimmed.len() <= 8 {
        return "••••••••".to_string();
    }
    let start = &trimmed[..4];
    let end = &trimmed[trimmed.len() - 4..];
    format!("{start}••••{end}")
}

/// RFC 2104 HMAC-SHA256 using `sha2::Sha256`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k_pad = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        k_pad[..32].copy_from_slice(&hashed);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn aws_encode(input: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for seg in input.split('/') {
        if !out.is_empty() && !encode_slash {
            out.push('/');
        } else if !out.is_empty() && encode_slash {
            out.push_str("%2F");
        }
        out.push_str(&utf8_percent_encode(seg, AWS_URI_ENCODE_SET).to_string());
    }
    if input.starts_with('/') && !out.starts_with('/') && !encode_slash {
        out.insert(0, '/');
    }
    out
}

struct SignedHeaders {
    amz_date: String,
    payload_hash: String,
    authorization: String,
}

fn sign_s3_request(
    method: &str,
    url: &Url,
    region: &str,
    access_key: &str,
    secret_key: &str,
    payload: &[u8],
) -> Result<SignedHeaders, String> {
    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    sign_s3_request_at(
        method,
        url,
        region,
        access_key,
        secret_key,
        payload,
        &amz_date,
        &date_stamp,
    )
}

#[allow(clippy::too_many_arguments)]
fn sign_s3_request_at(
    method: &str,
    url: &Url,
    region: &str,
    access_key: &str,
    secret_key: &str,
    payload: &[u8],
    amz_date: &str,
    date_stamp: &str,
) -> Result<SignedHeaders, String> {
    let host = url
        .host_str()
        .ok_or_else(|| "Invalid S3 endpoint URL host".to_string())?;
    let host_header = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };

    let raw_path = url.path();
    let canonical_uri = if raw_path.is_empty() {
        "/".to_string()
    } else {
        let encoded_segments: Vec<String> = raw_path
            .split('/')
            .map(|s| utf8_percent_encode(s, AWS_URI_ENCODE_SET).to_string())
            .collect();
        encoded_segments.join("/")
    };

    let mut query_pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (aws_encode(&k, true), aws_encode(&v, true)))
        .collect();
    query_pairs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let canonical_query = query_pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    let payload_hash = sha256_hex(payload);

    let canonical_headers = format!(
        "host:{host_header}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";

    let canonical_request = format!(
        "{method}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );

    let scope = format!("{date_stamp}/{region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );

    let k_secret = format!("AWS4{secret_key}");
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={access_key}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );

    Ok(SignedHeaders {
        amz_date: amz_date.to_string(),
        payload_hash,
        authorization,
    })
}

fn build_object_url(target: &CloudTarget, object_key: Option<&str>) -> Result<Url, String> {
    let bucket = target.bucket.trim().trim_matches('/');
    if bucket.is_empty() {
        return Err("Bucket name is required".to_string());
    }

    let clean_key = object_key
        .map(|k| k.trim_start_matches('/').to_string())
        .filter(|k| !k.is_empty());

    if let Some(ep) = target
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let base = ep.trim_end_matches('/');
        let full = match clean_key {
            Some(k) => format!("{base}/{bucket}/{k}"),
            None => format!("{base}/{bucket}"),
        };
        Url::parse(&full).map_err(|e| format!("Invalid S3/R2 endpoint URL: {e}"))
    } else {
        let region = target.region.trim();
        let region = if region.is_empty() { "us-east-1" } else { region };
        let base = format!("https://{bucket}.s3.{region}.amazonaws.com");
        let full = match clean_key {
            Some(k) => format!("{base}/{k}"),
            None => format!("{base}/"),
        };
        Url::parse(&full).map_err(|e| format!("Invalid AWS S3 URL: {e}"))
    }
}

pub fn build_full_object_key(prefix: Option<&str>, file_name: &str) -> String {
    let clean_prefix = prefix
        .unwrap_or("")
        .trim()
        .trim_matches('/')
        .to_string();
    if clean_prefix.is_empty() {
        file_name.to_string()
    } else {
        format!("{clean_prefix}/{file_name}")
    }
}

#[tauri::command]
pub fn list_cloud_targets(app: AppHandle) -> Result<Vec<CloudTarget>, String> {
    load_cloud_targets(&app)
}

#[tauri::command]
pub fn save_cloud_target(app: AppHandle, input: CloudTargetInput) -> Result<CloudTarget, String> {
    let name = input.name.trim().to_string();
    let bucket = input.bucket.trim().to_string();
    if name.is_empty() {
        return Err("Storage target name is required".to_string());
    }
    if bucket.is_empty() {
        return Err("Bucket name is required".to_string());
    }

    let endpoint = input
        .endpoint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if matches!(
        input.provider,
        CloudProvider::CloudflareR2 | CloudProvider::CustomS3
    ) && endpoint.is_none()
    {
        return Err("Endpoint URL is required for Cloudflare R2 / Custom S3".to_string());
    }

    let region = {
        let r = input.region.trim();
        if r.is_empty() {
            match input.provider {
                CloudProvider::CloudflareR2 => "auto".to_string(),
                _ => "us-east-1".to_string(),
            }
        } else {
            r.to_string()
        }
    };

    let prefix = input
        .prefix
        .as_deref()
        .map(|p| p.trim().trim_matches('/'))
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut targets = load_cloud_targets(&app)?;

    if let Some(existing_id) = input.id.filter(|id| !id.trim().is_empty()) {
        let idx = targets
            .iter()
            .position(|t| t.id == existing_id)
            .ok_or_else(|| "Cloud target not found".to_string())?;

        let new_ak = input
            .access_key_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let new_sk = input
            .secret_access_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if let (Some(ak), Some(sk)) = (new_ak, new_sk) {
            store_cloud_credentials(&app, &existing_id, ak, sk)?;
            targets[idx].masked_access_key = mask_access_key(ak);
        } else if new_ak.is_some() || new_sk.is_some() {
            return Err("Provide both Access Key ID and Secret Access Key to rotate credentials".to_string());
        }

        targets[idx].name = name;
        targets[idx].provider = input.provider;
        targets[idx].bucket = bucket;
        targets[idx].region = region;
        targets[idx].endpoint = endpoint;
        targets[idx].prefix = prefix;

        let updated = targets[idx].clone();
        save_cloud_targets_to_disk(&app, &targets)?;
        Ok(updated)
    } else {
        let ak = input
            .access_key_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Access Key ID is required".to_string())?;
        let sk = input
            .secret_access_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Secret Access Key is required".to_string())?;

        let id = Uuid::new_v4().to_string();
        store_cloud_credentials(&app, &id, ak, sk)?;

        let target = CloudTarget {
            id,
            name,
            provider: input.provider,
            bucket,
            region,
            endpoint,
            prefix,
            masked_access_key: mask_access_key(ak),
            created_at: Utc::now().to_rfc3339(),
        };

        targets.push(target.clone());
        save_cloud_targets_to_disk(&app, &targets)?;
        Ok(target)
    }
}

#[tauri::command]
pub fn delete_cloud_target(app: AppHandle, target_id: String) -> Result<(), String> {
    let mut targets = load_cloud_targets(&app)?;
    let before = targets.len();
    targets.retain(|t| t.id != target_id);
    if targets.len() == before {
        return Err("Cloud target not found".to_string());
    }
    save_cloud_targets_to_disk(&app, &targets)?;
    delete_cloud_credentials(&app, &target_id);
    Ok(())
}

#[tauri::command]
pub async fn test_cloud_target(
    app: AppHandle,
    target_id: String,
) -> Result<TestConnectionResult, String> {
    let targets = load_cloud_targets(&app)?;
    let target = targets
        .into_iter()
        .find(|t| t.id == target_id)
        .ok_or_else(|| "Cloud target not found".to_string())?;

    let (ak, sk) = get_cloud_credentials(&app, &target.id)?;
    let url = build_object_url(&target, None)?;
    let sig = sign_s3_request("HEAD", &url, &target.region, &ak, &sk, &[])?;

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    let started = Instant::now();
    let resp = client
        .head(url)
        .header("x-amz-date", &sig.amz_date)
        .header("x-amz-content-sha256", &sig.payload_hash)
        .header("Authorization", &sig.authorization)
        .send()
        .await;

    let duration_ms = started.elapsed().as_millis();
    match resp {
        Ok(r) if r.status().is_success() => Ok(TestConnectionResult {
            ok: true,
            message: format!("Bucket '{}' reachable", target.bucket),
            duration_ms,
        }),
        Ok(r) => Ok(TestConnectionResult {
            ok: false,
            message: format!("Bucket check returned HTTP {}", r.status().as_u16()),
            duration_ms,
        }),
        Err(e) => Ok(TestConnectionResult {
            ok: false,
            message: format!("Connection failed: {e}"),
            duration_ms,
        }),
    }
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim().to_string())
}

async fn send_signed_empty(
    client: &Client,
    method: reqwest::Method,
    url: &Url,
    target: &CloudTarget,
    ak: &str,
    sk: &str,
) -> Result<reqwest::Response, String> {
    let sig = sign_s3_request(method.as_str(), url, &target.region, ak, sk, &[])?;
    client
        .request(method, url.clone())
        .header("x-amz-date", &sig.amz_date)
        .header("x-amz-content-sha256", &sig.payload_hash)
        .header("Authorization", &sig.authorization)
        .send()
        .await
        .map_err(|e| format!("S3 HTTP request failed: {e}"))
}

/// Uploads `file_path` to Cloudflare R2 / AWS S3 using SigV4.
/// Uses single PUT for <= 8 MiB and S3 Multipart Upload (constant ~8 MiB RAM) for larger files.
pub async fn upload_file_to_cloud<F>(
    target: &CloudTarget,
    ak: &str,
    sk: &str,
    file_path: &Path,
    object_key: &str,
    cancel_rx: &watch::Receiver<bool>,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(u64, u64),
{
    let total_bytes = fs::metadata(file_path)
        .map_err(|e| format!("Failed to read archive metadata for upload: {e}"))?
        .len();

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| format!("Failed to initialize upload client: {e}"))?;

    on_progress(0, total_bytes);

    if total_bytes <= MULTIPART_CHUNK_SIZE as u64 {
        if *cancel_rx.borrow() {
            return Err("Upload cancelled by user".to_string());
        }
        let body = fs::read(file_path)
            .map_err(|e| format!("Failed to read archive for upload: {e}"))?;
        let url = build_object_url(target, Some(object_key))?;
        let sig = sign_s3_request("PUT", &url, &target.region, ak, sk, &body)?;
        let resp = client
            .put(url)
            .header("x-amz-date", &sig.amz_date)
            .header("x-amz-content-sha256", &sig.payload_hash)
            .header("Authorization", &sig.authorization)
            .header("Content-Type", "application/octet-stream")
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Cloud upload failed: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_body = resp.text().await.unwrap_or_default();
            return Err(format!("Cloud upload failed (HTTP {status}): {err_body}"));
        }
        on_progress(total_bytes, total_bytes);
        return Ok(format!("s3://{}/{object_key}", target.bucket));
    }

    // Multipart upload (> 8 MiB)
    let mut init_url = build_object_url(target, Some(object_key))?;
    init_url.set_query(Some("uploads="));
    let init_resp =
        send_signed_empty(&client, reqwest::Method::POST, &init_url, target, ak, sk).await?;
    if !init_resp.status().is_success() {
        let status = init_resp.status();
        let text = init_resp.text().await.unwrap_or_default();
        return Err(format!(
            "Failed to initiate multipart upload (HTTP {status}): {text}"
        ));
    }
    let init_xml = init_resp
        .text()
        .await
        .map_err(|e| format!("Failed reading multipart init response: {e}"))?;
    let upload_id = extract_xml_tag(&init_xml, "UploadId")
        .ok_or_else(|| "Missing UploadId in S3 multipart response".to_string())?;

    let upload_result: Result<(), String> = async {
        let mut file = File::open(file_path)
            .map_err(|e| format!("Failed to open archive for multipart upload: {e}"))?;
        let mut buf = vec![0u8; MULTIPART_CHUNK_SIZE];
        let mut part_number: usize = 1;
        let mut uploaded: u64 = 0;
        let mut completed_parts: Vec<(usize, String)> = Vec::new();

        loop {
            if *cancel_rx.borrow() {
                return Err("Upload cancelled by user".to_string());
            }

            let mut filled = 0;
            while filled < MULTIPART_CHUNK_SIZE {
                match file.read(&mut buf[filled..]) {
                    Ok(0) => break,
                    Ok(n) => filled += n,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(format!("Failed reading archive part: {e}")),
                }
            }
            if filled == 0 {
                break;
            }

            let part_bytes = buf[..filled].to_vec();
            let mut part_url = build_object_url(target, Some(object_key))?;
            part_url.query_pairs_mut()
                .append_pair("partNumber", &part_number.to_string())
                .append_pair("uploadId", &upload_id);

            let sig = sign_s3_request("PUT", &part_url, &target.region, ak, sk, &part_bytes)?;
            let resp = client
                .put(part_url)
                .header("x-amz-date", &sig.amz_date)
                .header("x-amz-content-sha256", &sig.payload_hash)
                .header("Authorization", &sig.authorization)
                .body(part_bytes)
                .send()
                .await
                .map_err(|e| format!("Failed uploading part {part_number}: {e}"))?;

            if !resp.status().is_success() {
                let status = resp.status();
                let text = resp.text().await.unwrap_or_default();
                return Err(format!(
                    "Part {part_number} upload failed (HTTP {status}): {text}"
                ));
            }

            let etag = resp
                .headers()
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| format!("Missing ETag for uploaded part {part_number}"))?
                .to_string();

            completed_parts.push((part_number, etag));
            uploaded += filled as u64;
            on_progress(uploaded, total_bytes);
            part_number += 1;
        }

        let mut xml = String::from("<CompleteMultipartUpload>");
        for (num, etag) in completed_parts {
            xml.push_str(&format!(
                "<Part><PartNumber>{num}</PartNumber><ETag>{etag}</ETag></Part>"
            ));
        }
        xml.push_str("</CompleteMultipartUpload>");

        let mut complete_url = build_object_url(target, Some(object_key))?;
        complete_url
            .query_pairs_mut()
            .append_pair("uploadId", &upload_id);
        let body = xml.into_bytes();
        let sig = sign_s3_request("POST", &complete_url, &target.region, ak, sk, &body)?;
        let resp = client
            .post(complete_url)
            .header("x-amz-date", &sig.amz_date)
            .header("x-amz-content-sha256", &sig.payload_hash)
            .header("Authorization", &sig.authorization)
            .header("Content-Type", "application/xml")
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Failed completing multipart upload: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!(
                "Failed completing multipart upload (HTTP {status}): {text}"
            ));
        }
        Ok(())
    }
    .await;

    if let Err(err) = upload_result {
        let mut abort_url = build_object_url(target, Some(object_key))?;
        abort_url
            .query_pairs_mut()
            .append_pair("uploadId", &upload_id);
        let _ = send_signed_empty(&client, reqwest::Method::DELETE, &abort_url, target, ak, sk).await;
        return Err(err);
    }

    Ok(format!("s3://{}/{object_key}", target.bucket))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hmac_sha256_rfc4231_case1() {
        // RFC 4231 Test Case 1
        let key = hex::decode("0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b").unwrap();
        let data = b"Hi There";
        let mac = hmac_sha256(&key, data);
        assert_eq!(
            hex::encode(mac),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn test_sigv4_signature_deterministic() {
        let url = Url::parse("https://my-bucket.s3.us-east-1.amazonaws.com/test.gz").unwrap();
        let sig = sign_s3_request_at(
            "PUT",
            &url,
            "us-east-1",
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            b"hello",
            "20261207T120000Z",
            "20261207",
        )
        .unwrap();

        assert!(sig
            .authorization
            .starts_with("AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20261207/us-east-1/s3/aws4_request"));
        assert_eq!(
            sig.payload_hash,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn test_mask_access_key() {
        assert_eq!(mask_access_key("AKIAIOSFODNN7EXAMPLE"), "AKIA••••MPLE");
        assert_eq!(mask_access_key("short"), "••••••••");
    }
}
