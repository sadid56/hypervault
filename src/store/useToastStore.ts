import { create } from "zustand";

export type ToastTone = "success" | "error" | "warning" | "info";

export interface ToastItem {
  id: string;
  title: string;
  description?: string;
  tone: ToastTone;
}

interface ToastState {
  toasts: ToastItem[];
  showToast: (opts: Omit<ToastItem, "id">) => void;
  dismissToast: (id: string) => void;
}

let counter = 0;

export const useToastStore = create<ToastState>((set, get) => ({
  toasts: [],

  showToast: (opts) => {
    const id = `toast-${++counter}-${Date.now()}`;
    const duration =
      opts.tone === "error" || opts.tone === "warning" ? 7500 : 4500;

    set((state) => ({
      toasts: [...state.toasts.slice(-3), { ...opts, id }],
    }));

    setTimeout(() => {
      get().dismissToast(id);
    }, duration);
  },

  dismissToast: (id) =>
    set((state) => ({
      toasts: state.toasts.filter((t) => t.id !== id),
    })),
}));

export const toast = {
  success: (title: string, description?: string) =>
    useToastStore.getState().showToast({ title, description, tone: "success" }),
  error: (title: string, description?: string) =>
    useToastStore.getState().showToast({ title, description, tone: "error" }),
  warning: (title: string, description?: string) =>
    useToastStore.getState().showToast({ title, description, tone: "warning" }),
  info: (title: string, description?: string) =>
    useToastStore.getState().showToast({ title, description, tone: "info" }),
};
