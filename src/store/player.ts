import { create } from "zustand";
import { ipc } from "../ipc";
let suppressVolumeEchoUntil = 0;
let lastBounds: { x: number; y: number; width: number; height: number } | null = null;
let boundsPending = false;
let boundsDeadline = 0;
let initPromise: Promise<void> | null = null;
const BOUNDS_MIN_INTERVAL_MS = 16;
function sendBounds(rect: { x: number; y: number; width: number; height: number }) {
  lastBounds = rect;
  const now = Date.now();
  if (boundsPending && now < boundsDeadline) return;
  boundsDeadline = now + BOUNDS_MIN_INTERVAL_MS;
  boundsPending = true;
  requestAnimationFrame(() => {
    boundsPending = false;
    if (lastBounds) void ipc.playerSetBounds(lastBounds).catch(() => {});
  });
}
export interface PerfInfo {
  width: number | null;
  height: number | null;
  fps: number | null;
  sourceFps: number | null;
  displayFps: number | null;
  codec: string | null;
  delaySecs: number | null;
  droppedFrames: number | null;
  decoderDroppedFrames: number | null;
  mistimedFrames: number | null;
  videoBitrateKbps: number | null;
}
interface PlayerState {
  initialized: boolean;
  channel: string | null;
  isVod: boolean;
  vodId: string | null;
  clipSlug: string | null;
  quality: string | null;
  paused: boolean;
  buffering: boolean;
  volume: number;
  muted: boolean;
  qualities: string[];
  error: string | null;
  vodPosition: number;
  vodDuration: number;
  perf: PerfInfo | null;
  theatre: boolean;
  lastVolume: number;
  setTheatre: (v: boolean) => void;
  toggleMute: () => Promise<void>;
  init: () => Promise<void>;
  fetchPerf: () => Promise<void>;
  play: (channel: string, quality?: string) => Promise<void>;
  playVod: (videoId: string, quality?: string) => Promise<void>;
  playClip: (slug: string) => Promise<void>;
  stop: () => Promise<void>;
  togglePause: () => Promise<void>;
  setVolume: (v: number) => Promise<void>;
  setQuality: (quality: string) => Promise<void>;
  seek: (seconds: number) => Promise<void>;
  refreshQualities: (channel: string) => Promise<void>;
  syncBounds: (rect: { x: number; y: number; width: number; height: number }) => void;
  hideSurface: () => Promise<void>;
  showSurface: () => Promise<void>;
  clearError: () => void;
}
export const usePlayer = create<PlayerState>((set, get) => ({
  initialized: false,
  channel: null,
  isVod: false,
  vodId: null,
  clipSlug: null,
  quality: null,
  paused: false,
  buffering: false,
  volume: 0.8,
  muted: false,
  qualities: [],
  error: null,
  vodPosition: 0,
  vodDuration: 0,
  perf: null,
  theatre: false,
  lastVolume: 0.5,
  setTheatre: (v) => set({ theatre: v }),
  toggleMute: async () => {
    const { muted, volume, lastVolume } = get();
    await get().setVolume(muted || volume <= 0.001 ? lastVolume || 0.5 : 0);
  },
  fetchPerf: async () => {
    try {
      const p = await ipc.playerPerf();
      set({
        perf: p.hasPerf
          ? {
              width: p.width ?? null,
              height: p.height ?? null,
              fps: p.fps ?? null,
              sourceFps: p.sourceFps ?? null,
              displayFps: p.displayFps ?? null,
              codec: p.codec ?? null,
              delaySecs: p.delaySecs ?? null,
              droppedFrames: p.droppedFrames ?? null,
              decoderDroppedFrames: p.decoderDroppedFrames ?? null,
              mistimedFrames: p.mistimedFrames ?? null,
              videoBitrateKbps: p.videoBitrateKbps ?? null,
            }
          : null,
      });
    } catch {
    }
  },
  init: async () => {
    if (get().initialized) return;
    if (!initPromise) {
      initPromise = (async () => {
        try {
          await ipc.playerInit();
          set({ initialized: true });
          const un1 = await ipc.onPlayerState((s) => {
            if (s.paused !== undefined) set({ paused: s.paused });
            if (s.buffering !== undefined) set({ buffering: s.buffering });
            if (s.ended) set({ buffering: false });
          });
          const un2 = await ipc.onPlayerTime((t) => {
            if (t.position !== undefined) set({ vodPosition: t.position });
            if (t.duration !== undefined) set({ vodDuration: t.duration });
          });
          const un3 = await ipc.onPlayerVolume((v) => {
            if (Date.now() >= suppressVolumeEchoUntil) set({ volume: v.volume });
          });
          const un4 = await ipc.onPlayerError((e) => {
            set({ error: e.message, buffering: false });
          });
          void un1;
          void un2;
          void un3;
          void un4;
        } catch (e) {
          set({ error: String(e) });
        } finally {
          initPromise = null;
        }
      })();
    }
    await initPromise;
  },
  play: async (channel, quality) => {
    const current = get();
    if (current.channel === channel && current.buffering && !current.error) return;
    if (!current.initialized) await get().init();
    set({ error: null, buffering: true, channel, isVod: false, vodId: null, clipSlug: null, paused: false });
    try {
      await ipc.playerStop().catch(() => {});
      await ipc.playerPlay(channel, quality);
      const st = await ipc.playerState();
      set({ channel: st.channel ?? channel, quality: st.quality ?? null, paused: false });
      if (lastBounds) void ipc.playerSetBounds(lastBounds).catch(() => {});
    } catch (e) {
      set({ error: String(e), buffering: false, channel: null });
    }
  },
  playVod: async (videoId, quality) => {
    if (!get().initialized) await get().init();
    set({ error: null, buffering: true, channel: null, isVod: true, vodId: videoId, clipSlug: null });
    try {
      await ipc.playerPlayVod(videoId, quality);
      const st = await ipc.playerState();
      set({ paused: false, vodPosition: st.position ?? 0, vodDuration: st.duration ?? 0 });
      if (lastBounds) void ipc.playerSetBounds(lastBounds).catch(() => {});
    } catch (e) {
      set({ error: String(e), buffering: false });
    }
  },
  playClip: async (slug) => {
    if (!get().initialized) await get().init();
    set({ error: null, buffering: true, channel: null, isVod: false, vodId: null, clipSlug: slug });
    try {
      await ipc.playerPlayClip(slug);
      const st = await ipc.playerState();
      set({ paused: false, vodPosition: st.position ?? 0, vodDuration: st.duration ?? 0 });
      if (lastBounds) void ipc.playerSetBounds(lastBounds).catch(() => {});
    } catch (e) {
      set({ error: String(e), buffering: false });
    }
  },
  stop: async () => {
    try {
      await ipc.playerStop();
    } finally {
      set({
        channel: null,
        quality: null,
        paused: false,
        buffering: false,
        vodPosition: 0,
        vodDuration: 0,
        isVod: false,
        vodId: null,
        clipSlug: null,
        perf: null,
        theatre: false,
      });
    }
  },
  togglePause: async () => {
    try {
      const paused = await ipc.playerTogglePause();
      set({ paused });
    } catch (e) {
      set({ error: String(e) });
    }
  },
  setVolume: async (v) => {
    set({ volume: v, muted: v <= 0.001, lastVolume: v > 0.001 ? v : get().lastVolume });
    suppressVolumeEchoUntil = Date.now() + 400;
    try {
      await ipc.playerSetVolume(v, true);
    } catch {
    }
  },
  setQuality: async (quality) => {
    const ch = get().channel;
    if (!ch) return;
    set({ buffering: true });
    try {
      await ipc.playerSetQuality(ch, quality);
      set({ quality, paused: false });
    } catch (e) {
      set({ error: String(e) });
    }
  },
  seek: async (seconds) => {
    try {
      await ipc.playerSeek(seconds);
    } catch (e) {
      set({ error: String(e) });
    }
  },
  refreshQualities: async (channel) => {
    try {
      const list = await ipc.playerGetQualities(channel);
      set({ qualities: list });
    } catch {
      set({ qualities: [] });
    }
  },
  syncBounds: (rect) => {
    sendBounds(rect);
  },
  hideSurface: async () => {
    try {
      await ipc.playerHide();
    } catch {
    }
  },
  showSurface: async () => {
    try {
      await ipc.playerShow();
    } catch {
    }
  },
  clearError: () => set({ error: null }),
}));
