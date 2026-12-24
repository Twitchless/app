import { create } from "zustand";
import { ipc } from "../ipc";
import type { Settings } from "../types";
const DEFAULTS: Settings = {
  theme: "dark",
  defaultQuality: "source",
  hwAccel: true,
  volume: 0.8,
  muted: false,
  chatCollapsed: false,
  chatFilterRegex: "",
  hideOffline: false,
  tokenUserId: "",
  tokenUserLogin: "",
  tokenExpiresAt: null,
  twitchClientId: "",
  localFollows: [],
  chatFontSize: "md",
  chatTimestamps: false,
  chatCompact: false,
  chatModerationStyle: "strike",
  chatProfanityFilter: false,
  chatWidth: 340,
  followingSort: "viewers-desc",
  categorySort: "viewers-desc",
};
interface SettingsState {
  settings: Settings;
  loaded: boolean;
  load: () => Promise<void>;
  update: (patch: Partial<Settings>) => Promise<void>;
}
export const useSettings = create<SettingsState>((set, get) => ({
  settings: DEFAULTS,
  loaded: false,
  load: async () => {
    try {
      const s = await ipc.getSettings();
      set({ settings: { ...DEFAULTS, ...s }, loaded: true });
    } catch {
      set({ loaded: true });
    }
  },
  update: async (patch) => {
    const next = { ...get().settings, ...patch };
    set({ settings: next });
    try {
      await ipc.setSettings(next);
    } catch (e) {
      console.error("settings save failed", e);
    }
  },
}));
