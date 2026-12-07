import { create } from "zustand";
import { api } from "@/api";
import type {
  AppSettings,
  HistoryItem,
  LogEvent,
  Profile,
  ProfileInput,
  TestConnectionResult,
  ToolsStatus,
} from "@/types";

interface AppState {
  profiles: Profile[];
  selectedId: string | null;
  toolsStatus: ToolsStatus | null;
  settings: AppSettings;
  outputDir: string;
  restoreFilePath: string;
  history: HistoryItem[];
  logs: LogEvent[];
  isRunning: boolean;
  testingConn: boolean;
  connResult: TestConnectionResult | null;

  profileModalOpen: boolean;
  editingProfile: Profile | null;
  settingsModalOpen: boolean;
  updateModalOpen: boolean;

  init: () => Promise<void>;
  refreshTools: () => Promise<void>;
  refreshHistory: (dir?: string) => Promise<void>;
  selectProfile: (id: string | null) => void;
  saveProfile: (input: ProfileInput) => Promise<void>;
  deleteProfile: (id: string) => Promise<void>;
  saveSettings: (next: AppSettings) => Promise<void>;
  testConnection: () => Promise<void>;
  setOutputDir: (dir: string) => void;
  setRestoreFilePath: (path: string) => void;
  setIsRunning: (running: boolean) => void;
  appendLog: (ev: LogEvent) => void;
  clearLogs: () => void;

  openProfileModal: (profile: Profile | null) => void;
  closeProfileModal: () => void;
  setSettingsModalOpen: (open: boolean) => void;
  setUpdateModalOpen: (open: boolean) => void;
}

export const useAppStore = create<AppState>((set, get) => ({
  profiles: [],
  selectedId: null,
  toolsStatus: null,
  settings: {},
  outputDir: "",
  restoreFilePath: "",
  history: [],
  logs: [],
  isRunning: false,
  testingConn: false,
  connResult: null,

  profileModalOpen: false,
  editingProfile: null,
  settingsModalOpen: false,
  updateModalOpen: false,

  init: async () => {
    const [profiles, settings] = await Promise.all([
      api.listProfiles(),
      api.getSettings(),
    ]);
    const outputDir = settings.defaultOutputDir ?? "";
    set({
      profiles,
      selectedId: profiles[0]?.id ?? null,
      settings,
      outputDir,
    });
    if (outputDir) {
      void get().refreshHistory(outputDir);
    }
    await get().refreshTools();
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

  selectProfile: (id) => set({ selectedId: id, connResult: null }),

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

    set({ testingConn: true, connResult: null });
    try {
      const connResult = await api.testConnection(active.id);
      set({ connResult });
    } catch (err) {
      set({
        connResult: { ok: false, message: String(err), durationMs: 0 },
      });
    } finally {
      set({ testingConn: false });
    }
  },

  setOutputDir: (outputDir) => {
    set({ outputDir });
    void get().refreshHistory(outputDir);
  },

  setRestoreFilePath: (restoreFilePath) => set({ restoreFilePath }),
  setIsRunning: (isRunning) => set({ isRunning }),
  appendLog: (ev) => set((state) => ({ logs: [...state.logs, ev] })),
  clearLogs: () => set({ logs: [] }),

  openProfileModal: (editingProfile) =>
    set({ profileModalOpen: true, editingProfile }),
  closeProfileModal: () =>
    set({ profileModalOpen: false, editingProfile: null }),
  setSettingsModalOpen: (settingsModalOpen) => set({ settingsModalOpen }),
  setUpdateModalOpen: (updateModalOpen) => set({ updateModalOpen }),
}));
