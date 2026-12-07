import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  BackupOptions,
  BackupResult,
  HistoryItem,
  LogEvent,
  Profile,
  ProfileInput,
  RestoreOptions,
  RestoreResult,
  TestConnectionResult,
  ToolsStatus,
} from "@/types";

export const api = {
  detectTools: () => invoke<ToolsStatus>("detect_tools"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),

  listProfiles: () => invoke<Profile[]>("list_profiles"),
  saveProfile: (input: ProfileInput) =>
    invoke<Profile>("save_profile", { input }),
  deleteProfile: (profileId: string) =>
    invoke<void>("delete_profile", { profileId }),
  testConnection: (profileId: string) =>
    invoke<TestConnectionResult>("test_connection", { profileId }),

  runBackup: (options: BackupOptions) =>
    invoke<BackupResult>("run_backup", { options }),
  runRestore: (options: RestoreOptions) =>
    invoke<RestoreResult>("run_restore", { options }),
  cancelActiveOperation: () => invoke<boolean>("cancel_active_operation"),

  listBackups: (dir: string) => invoke<HistoryItem[]>("list_backups", { dir }),
  deleteBackupFile: (filePath: string) =>
    invoke<void>("delete_backup_file", { filePath }),
  revealInFileManager: (filePath: string) =>
    invoke<void>("reveal_in_file_manager", { filePath }),

  onBackupLog: (cb: (ev: LogEvent) => void): Promise<UnlistenFn> =>
    listen<LogEvent>("backup:log", (e) => cb(e.payload)),
  onRestoreLog: (cb: (ev: LogEvent) => void): Promise<UnlistenFn> =>
    listen<LogEvent>("restore:log", (e) => cb(e.payload)),

  pickFolder: async (defaultPath?: string | null): Promise<string | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath: defaultPath || undefined,
    });
    return typeof selected === "string" ? selected : null;
  },

  pickBackupFile: async (defaultPath?: string | null): Promise<string | null> => {
    const selected = await open({
      directory: false,
      multiple: false,
      defaultPath: defaultPath || undefined,
      filters: [{ name: "Bakvo Backup", extensions: ["gz", "enc"] }],
    });
    return typeof selected === "string" ? selected : null;
  },
};
