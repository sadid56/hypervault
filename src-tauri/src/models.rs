use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    Local,
    Staging,
    Production,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum DbProvider {
    #[default]
    Mongodb,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub env: Environment,
    #[serde(default)]
    pub provider: DbProvider,
    pub masked_host: String,
    pub last_backup_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub env: Environment,
    #[serde(default)]
    pub provider: DbProvider,
    /// Optional on edit if user doesn't want to replace existing keychain URI.
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CloudProvider {
    CloudflareR2,
    AwsS3,
    CustomS3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudTarget {
    pub id: String,
    pub name: String,
    pub provider: CloudProvider,
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub prefix: Option<String>,
    pub masked_access_key: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudTargetInput {
    pub id: Option<String>,
    pub name: String,
    pub provider: CloudProvider,
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub prefix: Option<String>,
    /// Optional on edit to keep existing OS Keychain credentials.
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum StorageDestination {
    #[default]
    Local,
    Cloud,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub mongodump_path: Option<String>,
    pub mongorestore_path: Option<String>,
    pub default_output_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub found: bool,
    pub source: String, // "bundled" | "managed" | "custom" | "system" | "missing"
    pub path: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsStatus {
    pub mongodump: ToolInfo,
    pub mongorestore: ToolInfo,
    pub platform: String,
    pub install_hint: String,
}

fn default_parallel_collections() -> u8 {
    4
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOptions {
    pub profile_id: String,
    #[serde(default)]
    pub destination: StorageDestination,
    pub output_dir: Option<String>,
    pub cloud_target_id: Option<String>,
    pub secondary_preferred: bool,
    pub gzip: bool,
    #[serde(default)]
    pub oplog: bool,
    #[serde(default = "default_parallel_collections")]
    pub parallel_collections: u8,
    pub encrypt: bool,
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub file_path: Option<String>,
    pub file_name: String,
    pub size_bytes: u64,
    pub encrypted: bool,
    pub duration_ms: u128,
    pub collections_dumped: usize,
    pub total_documents: u64,
    pub cloud_location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOptions {
    pub profile_id: String,
    pub file_path: String,
    pub drop_collections: bool,
    pub gzip: bool,
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub duration_ms: u128,
    pub collections_restored: usize,
    pub total_documents: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub file_name: String,
    pub file_path: String,
    pub size_bytes: u64,
    pub created_at: String,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEvent {
    pub level: String, // "info" | "warn" | "error" | "success"
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionProgress {
    pub name: String,
    pub status: String, // "pending" | "active" | "done"
    pub current_docs: u64,
    pub total_docs: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub operation: String, // "backup" | "restore"
    pub phase: String,     // "initializing" | "dumping" | "encrypting" | "uploading" | "decrypting" | "restoring" | "done" | "error" | "cancelled"
    pub active_collection: Option<String>,
    pub collections: Vec<CollectionProgress>,
    pub completed_collections: usize,
    pub total_collections: usize,
    pub docs_processed: u64,
    pub docs_total: u64,
    pub overall_percent: f64,
    pub elapsed_ms: u128,
    pub eta_ms: Option<u128>,
    pub bytes_done: Option<u64>,
    pub bytes_total: Option<u64>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionResult {
    pub ok: bool,
    pub message: String,
    pub duration_ms: u128,
}
