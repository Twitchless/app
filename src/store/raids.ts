import { create } from "zustand";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { ipc } from "../ipc";
import type { RaidEvent } from "../types";
export interface Raid {
  source: string;
  sourceName: string;
  viewers: number;
  target: { login: string; displayName: string } | null;
  status: "starting" | "going";
}
interface RaidStore {
  byChannel: Record<string, Raid>;
  started: (source: string, sourceName: string, viewers: number) => void;
  landed: (event: RaidEvent) => void;
  clear: (channel: string) => void;
}
const STARTING_TTL = 3 * 60_000;
const GOING_TTL = 60_000;
const timers = new Map<string, ReturnType<typeof setTimeout>>();
function expire(key: string, ms: number) {
  const existing = timers.get(key);
  if (existing) clearTimeout(existing);
  timers.set(
    key,
    setTimeout(() => {
      timers.delete(key);
      useRaids.getState().clear(key);
    }, ms),
  );
}
export const useRaids = create<RaidStore>((set) => ({
  byChannel: {},
  started: (source, sourceName, viewers) => {
    const key = source.toLowerCase();
    set((s) => {
      const previous = s.byChannel[key];
      return {
        byChannel: {
          ...s.byChannel,
          [key]: {
            source: key,
            sourceName: sourceName || previous?.sourceName || source,
            viewers: viewers || previous?.viewers || 0,
            target: previous?.target ?? null,
            status: previous?.status ?? "starting",
          },
        },
      };
    });
    expire(key, STARTING_TTL);
  },
  landed: (event) => {
    const key = event.source.toLowerCase();
    set((s) => {
      const previous = s.byChannel[key];
      return {
        byChannel: {
          ...s.byChannel,
          [key]: {
            source: key,
            sourceName: event.sourceName || previous?.sourceName || key,
            viewers: event.viewers || previous?.viewers || 0,
            target: {
              login: event.target.toLowerCase(),
              displayName: event.targetName || event.target,
            },
            status: "going",
          },
        },
      };
    });
    expire(key, GOING_TTL);
  },
  clear: (channel) => {
    const key = channel.toLowerCase();
    const timer = timers.get(key);
    if (timer) {
      clearTimeout(timer);
      timers.delete(key);
    }
    set((s) => {
      if (!s.byChannel[key]) return s;
      const byChannel = { ...s.byChannel };
      delete byChannel[key];
      return { byChannel };
    });
  },
}));
let raidUnlisten: UnlistenFn | null = null;
export async function initRaidEvents() {
  if (raidUnlisten) return;
  try {
    raidUnlisten = await ipc.onRaidEvent((event) => useRaids.getState().landed(event));
  } catch (e) {
    console.warn("raid events unavailable", e);
  }
}
