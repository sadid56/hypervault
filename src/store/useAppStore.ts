import { create } from "zustand";
import { api } from "@/api";
import { toast } from "@/store/useToastStore";
import type {
  AppSettings,
  BackupOptions,
  BackupResult,
  CloudTarget,
  CloudTargetInput,
  HistoryItem,
  Profile,
  ProfileInput,
  ProgressEvent,
  RestoreOptions,
  RestoreResult,
  ToolsStatus,
} from "@/types";

export interface ActiveOperation {
  type: "backup" | "restore";
  profileName: string;
  maskedHost: string;
  destinationLabel: string;
  backupResult?: BackupResult | null;
  restoreResult?: RestoreResult | null;
  error?: string | null;
}

interface OperationMeta {
  profileName: string;
  maskedHost: string;
  destinationLabel: string;
}

interface AppState {
  profiles: Profile[];
  selectedId: string | null;
  cloudTargets: CloudTarget[];
  toolsStatus: ToolsStatus | null;
  settings: AppSettings;
  outputDir: string;
  restoreFilePath: string;
  history: HistoryItem[];
  activeOperation: ActiveOperation | null;
  operationProgress: ProgressEvent | null;
  operationProgressUpdatedAt: number | null;
  isRunning: boolean;
  testingConn: boolean;

  profileModalOpen: boolean;
  editingProfile: Profile | null;
  cloudModalOpen: boolean;
  editingCloudTarget: CloudTarget | null;

  init: () => Promise<void>;
  refreshProfiles: () => Promise<void>;
  refreshCloudTargets: () => Promise<void>;
  refreshTools: () => Promise<void>;
  refreshHistory: (dir?: string) => Promise<void>;
  selectProfile: (id: string | null) => void;
  saveProfile: (input: ProfileInput) => Promise<void>;
  deleteProfile: (id: string) => Promise<void>;
  saveCloudTarget: (input: CloudTargetInput) => Promise<CloudTarget>;
  deleteCloudTarget: (id: string) => Promise<void>;
  saveSettings: (next: AppSettings) => Promise<void>;
  testConnection: () => Promise<void>;
  setOutputDir: (dir: string) => void;
  setRestoreFilePath: (path: string) => void;
  setOperationProgress: (ev: ProgressEvent | null) => void;
  startBackup: (options: BackupOptions, meta: OperationMeta) => void;
  startRestore: (options: RestoreOptions, meta: OperationMeta) => void;
  cancelOperation: () => Promise<void>;
  clearOperation: () => void;

  openProfileModal: (profile: Profile | null) => void;
  closeProfileModal: () => void;
  openCloudModal: (target: CloudTarget | null) => void;
  closeCloudModal: () => void;
}

export const useAppStore = create<AppState>((set, get) => ({
  profiles: [],
  selectedId: null,
  cloudTargets: [],
  toolsStatus: null,
  settings: {},
  outputDir: "",
  restoreFilePath: "",
  history: [],
  activeOperation: null,
  operationProgress: null,
  operationProgressUpdatedAt: null,
  isRunning: false,
  testingConn: false,

  profileModalOpen: false,
  editingProfile: null,
  cloudModalOpen: false,
  editingCloudTarget: null,

  init: async () => {
    const [profiles, cloudTargets, settings] = await Promise.all([
      api.listProfiles(),
      api.listCloudTargets(),
      api.getSettings(),
    ]);
    const outputDir = settings.defaultOutputDir ?? "";
    set({
      profiles,
      selectedId: profiles[0]?.id ?? null,
      cloudTargets,
      settings,
      outputDir,
    });
    if (outputDir) {
      void get().refreshHistory(outputDir);
    }
    await get().refreshTools();
  },

  refreshProfiles: async () => {
    const profiles = await api.listProfiles();
    set({ profiles });
  },

  refreshCloudTargets: async () => {
    const cloudTargets = await api.listCloudTargets();
    set({ cloudTargets });
  },

  refreshTools: async () => {
    try {
      const toolsStatus = await api.detectTools();
      set({ toolsStatus });
    } catch (err) {
      console.error("Failed to detect tools:", err);
    }
  },

  refreshHistory: async (dir) => {
    const targetDir = (dir ?? get().outputDir).trim();
    if (!targetDir) {
      set({ history: [] });
      return;
    }
    try {
      const history = await api.listBackups(targetDir);
      set({ history });
    } catch (err) {
      console.error("Failed to list backups:", err);
    }
  },

  selectProfile: (id) => set({ selectedId: id }),

  saveProfile: async (input) => {
    const saved = await api.saveProfile(input);
    const profiles = await api.listProfiles();
    set({ profiles, selectedId: saved.id });
  },

  deleteProfile: async (id) => {
    await api.deleteProfile(id);
    const profiles = await api.listProfiles();
    set({ profiles, selectedId: profiles[0]?.id ?? null });
  },

  saveCloudTarget: async (input) => {
    const saved = await api.saveCloudTarget(input);
    const cloudTargets = await api.listCloudTargets();
    set({ cloudTargets });
    return saved;
  },

  deleteCloudTarget: async (id) => {
    await api.deleteCloudTarget(id);
    const cloudTargets = await api.listCloudTargets();
    set({ cloudTargets });
  },

  saveSettings: async (next) => {
    const saved = await api.saveSettings(next);
    const prevDir = get().outputDir;
    set({ settings: saved });
    if (saved.defaultOutputDir && saved.defaultOutputDir !== prevDir) {
      set({ outputDir: saved.defaultOutputDir });
      void get().refreshHistory(saved.defaultOutputDir);
    }
    await get().refreshTools();
  },

  testConnection: async () => {
    const { profiles, selectedId } = get();
    const active = profiles.find((p) => p.id === selectedId) ?? profiles[0];
    if (!active) return;

    set({ testingConn: true });
    try {
      const res = await api.testConnection(active.id);
      if (res.ok) {
        toast.success(
          "Connection Successful",
          `${active.name} is reachable (${res.durationMs}ms)`
        );
      } else {
        toast.error("Connection Failed", res.message);
      }
    } catch (err) {
      toast.error("Connection Failed", String(err));
    } finally {
      set({ testingConn: false });
    }
  },

  setOutputDir: (outputDir) => {
    set({ outputDir });
    void get().refreshHistory(outputDir);
  },

  setRestoreFilePath: (restoreFilePath) => set({ restoreFilePath }),
  setOperationProgress: (operationProgress) =>
    set({
      operationProgress,
      operationProgressUpdatedAt: operationProgress ? Date.now() : null,
    }),

  startBackup: (options, meta) => {
    set({
      isRunning: true,
      operationProgress: null,
      operationProgressUpdatedAt: null,
      activeOperation: {
        type: "backup",
        ...meta,
        backupResult: null,
        error: null,
      },
    });

    void api
      .runBackup(options)
      .then((res) => {
        set((state) => ({
          isRunning: false,
          activeOperation: state.activeOperation
            ? { ...state.activeOperation, backupResult: res }
            : null,
        }));
        void get().refreshHistory();
        void get().refreshProfiles();
        toast.success(
          "Backup Complete",
          `${res.fileName} (${res.collectionsDumped} collections)`
        );
      })
      .catch((err) => {
        const message = String(err);
        set((state) => ({
          isRunning: false,
          activeOperation: state.activeOperation
            ? { ...state.activeOperation, error: message }
            : null,
        }));
        toast.error("Backup Failed", message);
      });
  },

  startRestore: (options, meta) => {
    set({
      isRunning: true,
      operationProgress: null,
      operationProgressUpdatedAt: null,
      activeOperation: {
        type: "restore",
        ...meta,
        restoreResult: null,
        error: null,
      },
    });

    void api
      .runRestore(options)
      .then((res) => {
        set((state) => ({
          isRunning: false,
          activeOperation: state.activeOperation
            ? { ...state.activeOperation, restoreResult: res }
            : null,
        }));
        toast.success(
          "Restore Complete",
          `Restored ${res.collectionsRestored} collections in ${(
            res.durationMs / 1000
          ).toFixed(2)}s`
        );
      })
      .catch((err) => {
        const message = String(err);
        set((state) => ({
          isRunning: false,
          activeOperation: state.activeOperation
            ? { ...state.activeOperation, error: message }
            : null,
        }));
        toast.error("Restore Failed", message);
      });
  },

  cancelOperation: async () => {
    await api.cancelActiveOperation();
  },

  clearOperation: () =>
    set({
      activeOperation: null,
      operationProgress: null,
      operationProgressUpdatedAt: null,
    }),

  openProfileModal: (editingProfile) =>
    set({ profileModalOpen: true, editingProfile }),
  closeProfileModal: () =>
    set({ profileModalOpen: false, editingProfile: null }),
  openCloudModal: (editingCloudTarget) =>
    set({ cloudModalOpen: true, editingCloudTarget }),
  closeCloudModal: () =>
    set({ cloudModalOpen: false, editingCloudTarget: null }),
}));
