export type Environment = "local" | "staging" | "production";
export type DbProvider = "mongodb";

export interface Profile {
  id: string;
  name: string;
  env: Environment;
  provider: DbProvider;
  maskedHost: string;
  lastBackupAt?: string | null;
  createdAt: string;
}

export interface ProfileInput {
  id?: string;
  name: string;
  env: Environment;
  provider: DbProvider;
  uri?: string;
}

export type CloudProvider = "cloudflare-r2" | "aws-s3" | "custom-s3";

export interface CloudTarget {
  id: string;
  name: string;
  provider: CloudProvider;
  bucket: string;
  region: string;
  endpoint?: string | null;
  prefix?: string | null;
  maskedAccessKey: string;
  createdAt: string;
}

export interface CloudTargetInput {
  id?: string;
  name: string;
  provider: CloudProvider;
  bucket: string;
  region: string;
  endpoint?: string | null;
  prefix?: string | null;
  accessKeyId?: string;
  secretAccessKey?: string;
}

export type StorageDestination = "local" | "cloud" | "both";

export interface AppSettings {
  mongodumpPath?: string | null;
  mongorestorePath?: string | null;
  defaultOutputDir?: string | null;
}

export interface ToolInfo {
  name: string;
  found: boolean;
  source: "bundled" | "managed" | "custom" | "system" | "missing";
  path?: string | null;
  version?: string | null;
}

export interface ToolsStatus {
  mongodump: ToolInfo;
  mongorestore: ToolInfo;
  platform: string;
  installHint: string;
}

export interface BackupOptions {
  profileId: string;
  destination: StorageDestination;
  outputDir?: string;
  cloudTargetId?: string;
  secondaryPreferred: boolean;
  gzip: boolean;
  oplog: boolean;
  parallelCollections: number;
  encrypt: boolean;
  passphrase?: string;
}

export interface BackupResult {
  filePath?: string | null;
  fileName: string;
  sizeBytes: number;
  encrypted: boolean;
  durationMs: number;
  collectionsDumped: number;
  totalDocuments: number;
  cloudLocation?: string | null;
}

export interface RestoreOptions {
  profileId: string;
  filePath: string;
  dropCollections: boolean;
  gzip: boolean;
  passphrase?: string;
}

export interface RestoreResult {
  durationMs: number;
  collectionsRestored: number;
  totalDocuments: number;
}

export interface HistoryItem {
  fileName: string;
  filePath: string;
  sizeBytes: number;
  createdAt: string;
  encrypted: boolean;
}

export interface CollectionProgress {
  name: string;
  status: "pending" | "active" | "done";
  currentDocs: number;
  totalDocs: number;
  percent: number;
}

export interface ProgressEvent {
  operation: "backup" | "restore";
  phase:
    | "initializing"
    | "dumping"
    | "encrypting"
    | "uploading"
    | "decrypting"
    | "restoring"
    | "done"
    | "error"
    | "cancelled";
  activeCollection?: string | null;
  collections: CollectionProgress[];
  completedCollections: number;
  totalCollections: number;
  docsProcessed: number;
  docsTotal: number;
  overallPercent: number;
  elapsedMs: number;
  etaMs?: number | null;
  bytesDone?: number | null;
  bytesTotal?: number | null;
  detail?: string | null;
}

export interface TestConnectionResult {
  ok: boolean;
  message: string;
  durationMs: number;
}
