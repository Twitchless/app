import { create } from "zustand";
import { ipc } from "../ipc";
import { useSettings } from "./settings";
import type { Session } from "../types";
interface AuthState {
  session: Session | null;
  checked: boolean;
  busy: boolean;
  check: () => Promise<void>;
  login: () => Promise<void>;
  logout: () => Promise<void>;
  setSession: (s: Session) => void;
}
let watcher: number | null = null;
function startWatcher() {
  if (watcher !== null) return;
  watcher = window.setInterval(() => {
    const s = useAuth.getState();
    if (s.session?.loggedIn) void s.check();
  }, 5 * 60 * 1000);
}
async function syncSettings() {
  await useSettings.getState().load();
}
export const useAuth = create<AuthState>((set, get) => ({
  session: null,
  checked: false,
  busy: false,
  check: async () => {
    try {
      const s = await ipc.authSession();
      set({ session: s, checked: true });
      if (s.loggedIn) startWatcher();
    } catch {
      set({ session: get().session, checked: true });
    }
  },
  login: async () => {
    set({ busy: true });
    try {
      const s = await ipc.authLogin();
      set({ session: s, checked: true });
      startWatcher();
      await syncSettings();
    } finally {
      set({ busy: false });
    }
  },
  logout: async () => {
    try {
      await ipc.authLogout();
    } finally {
      set({ session: null });
    }
  },
  setSession: (s) => {
    set({ session: s, checked: true });
    if (s.loggedIn) {
      startWatcher();
      void syncSettings();
    }
  },
}));
