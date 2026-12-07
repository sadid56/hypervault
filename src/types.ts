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

export interface AppSettings {
  mongodumpPath?: string | null;
  mongorestorePath?: string | null;
  defaultOutputDir?: string | null;
}

export interface ToolInfo {
  name: string;
  found: boolean;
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
  outputDir: string;
  secondaryPreferred: boolean;
  gzip: boolean;
  encrypt: boolean;
  passphrase?: string;
}

export interface BackupResult {
  filePath: string;
  fileName: string;
  sizeBytes: number;
  encrypted: boolean;
  durationMs: number;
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
}

export interface HistoryItem {
  fileName: string;
  filePath: string;
  sizeBytes: number;
  createdAt: string;
  encrypted: boolean;
}

export interface LogEvent {
  level: "info" | "warn" | "error" | "success";
  message: string;
  timestamp: string;
}

export interface TestConnectionResult {
  ok: boolean;
  message: string;
  durationMs: number;
}
