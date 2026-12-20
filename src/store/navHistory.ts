import { create } from "zustand";
const MAX_ENTRIES = 60;
interface NavHistoryState {
  entries: string[];
  index: number;
  panelOpen: boolean;
  setPanelOpen: (open: boolean) => void;
  record: (path: string) => void;
  jump: (delta: number) => string | null;
  goTo: (path: string) => string | null;
}
export const useNavHistory = create<NavHistoryState>((set, get) => ({
  entries: [],
  index: -1,
  panelOpen: false,
  setPanelOpen: (open) => set({ panelOpen: open }),
  record: (path) => {
    const { entries, index } = get();
    if (entries[index] === path) return;
    const next = [...entries.slice(0, index + 1), path].slice(-MAX_ENTRIES);
    set({ entries: next, index: next.length - 1 });
  },
  jump: (delta) => {
    const { entries, index } = get();
    const target = index + delta;
    if (target < 0 || target >= entries.length) return null;
    set({ index: target });
    return entries[target];
  },
  goTo: (path) => {
    const { entries, index } = get();
    let found = -1;
    for (let i = entries.length - 1; i >= 0; i--) {
      if (entries[i] === path) {
        found = i;
        break;
      }
    }
    if (found < 0 || found === index) return null;
    set({ index: found });
    return entries[found];
  },
}));
export const canGoBack = (s: NavHistoryState) => s.index > 0;
export const canGoForward = (s: NavHistoryState) => s.index < s.entries.length - 1;
