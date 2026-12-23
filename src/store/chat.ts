import { create } from "zustand";
import { ipc } from "../ipc";
import { useRaids } from "./raids";
import type { BadgeDef, ChatMessage, EmoteDef, ViewerEmote } from "../types";
export interface ChatLine extends ChatMessage {
  key: string;
  ts: number;
  deleted?: boolean;
  replyTo?: { user: string; text: string } | null;
}
interface ChatState {
  connected: boolean;
  lines: ChatLine[];
  byChannel: Record<string, ChatLine[]>;
  activeChannel: string | null;
  emoteMap: Record<string, string>;
  pickerEmotes: Record<string, string>;
  seventvTokens: Set<string>;
  badges: BadgeDef[];
  viewerEmotes: ViewerEmote[];
  filterRegex: string;
  history: string[];
  connecting: boolean;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
  reconnect: () => Promise<void>;
  enterChannel: (login: string) => Promise<void>;
  leaveChannel: (login: string) => void;
  send: (text: string, replyTo?: ChatLine | null) => Promise<void>;
  sendWhisper: (login: string, text: string) => Promise<void>;
  loadEmotes: (channelId: string) => Promise<void>;
  setFilter: (regex: string) => void;
  deleteMessage: (msgId: string) => Promise<void>;
  clearLocal: () => void;
  pushHistory: (text: string) => void;
}
let keySeq = 0;
let emoteLoadSeq = 0;
const LOCKED_EMOTE_TYPES = new Set(["subscriptions", "follower", "bitstier"]);
let chatUnlisten: (() => void) | null = null;
const MAX_LINES = 200;
const MAX_CHANNEL_HISTORY = 8;
const FLUSH_MS = 100;
type ModEvent = { kind: "delete"; msgId: string } | { kind: "user"; user: string } | { kind: "clear" };
let pendingBatches: Record<string, ChatLine[]> = {};
let pendingMods: Record<string, ModEvent[]> = {};
let flushTimer: ReturnType<typeof setTimeout> | null = null;
function enqueueLine(line: ChatLine, chan: string) {
  (pendingBatches[chan] ??= []).push(line);
  if (flushTimer === null) {
    flushTimer = setTimeout(flushBatches, FLUSH_MS);
  }
}
function enqueueMod(chan: string, ev: ModEvent) {
  (pendingMods[chan] ??= []).push(ev);
  if (flushTimer === null) {
    flushTimer = setTimeout(flushBatches, FLUSH_MS);
  }
}
function flushBatches() {
  flushTimer = null;
  const batches = pendingBatches;
  pendingBatches = {};
  const mods = pendingMods;
  pendingMods = {};
  if (Object.keys(batches).length === 0 && Object.keys(mods).length === 0) return;
  setBatchedLines(batches, mods);
}
function markDeleted(lines: ChatLine[], mods: ModEvent[]): ChatLine[] {
  let out = lines;
  for (const mod of mods) {
    if (mod.kind === "clear") {
      if (!out.some((l) => !l.deleted)) continue;
      out = out.map((l) => (l.deleted ? l : { ...l, deleted: true }));
    } else if (mod.kind === "delete") {
      if (!out.some((l) => l.msgId === mod.msgId && !l.deleted)) continue;
      out = out.map((l) => (l.msgId === mod.msgId && !l.deleted ? { ...l, deleted: true } : l));
    } else {
      const user = mod.user.toLowerCase();
      if (!out.some((l) => (l.user ?? "").toLowerCase() === user && !l.deleted)) continue;
      out = out.map((l) =>
        (l.user ?? "").toLowerCase() === user && !l.deleted ? { ...l, deleted: true } : l,
      );
    }
  }
  return out;
}
function setBatchedLines(batches: Record<string, ChatLine[]>, mods: Record<string, ModEvent[]> = {}) {
  const st = useChat.getState();
  const byChannel = { ...st.byChannel };
  for (const [chan, incoming] of Object.entries(batches)) {
    byChannel[chan] = (byChannel[chan] ?? []).concat(incoming).slice(-MAX_LINES);
  }
  for (const [chan, events] of Object.entries(mods)) {
    if (byChannel[chan]) byChannel[chan] = markDeleted(byChannel[chan], events);
  }
  const trimmed = trimChannels(byChannel, st.activeChannel);
  const active = st.activeChannel;
  const lines = active !== null && trimmed[active] ? trimmed[active] : st.lines;
  useChat.setState({ byChannel: trimmed, lines });
}
function trimChannels(
  byChannel: Record<string, ChatLine[]>,
  active: string | null,
): Record<string, ChatLine[]> {
  const keys = Object.keys(byChannel);
  if (keys.length <= MAX_CHANNEL_HISTORY) return byChannel;
  const next = { ...byChannel };
  for (const key of keys) {
    if (Object.keys(next).length <= MAX_CHANNEL_HISTORY) break;
    if (key === active || key === "__whispers__" || key === "__notice__") continue;
    delete next[key];
  }
  return next;
}
function shouldFilter(line: ChatLine, re: RegExp | null): boolean {
  if (!re) return false;
  const text = line.text ?? "";
  const user = line.user ?? "";
  return re.test(text) || re.test(user);
}
export const useChat = create<ChatState>((set, get) => ({
  connected: false,
  lines: [],
  byChannel: {},
  activeChannel: null,
  emoteMap: {},
  pickerEmotes: {},
  seventvTokens: new Set<string>(),
  badges: [],
  viewerEmotes: [],
  filterRegex: "",
  history: [],
  connecting: false,
  connect: async () => {
    if (get().connected || get().connecting) return;
    set({ connecting: true });
    try {
      await ipc.chatConnect();
      set({ connected: true });
      chatUnlisten = await ipc.onChatEvent((msg) => {
        if (msg.type === "usernotice") {
          if (msg.kind === "raid" && msg.raid && !msg.raid.incoming) {
            useRaids
              .getState()
              .started(msg.channel ?? "", msg.displayName ?? msg.user ?? "", msg.raid.viewerCount);
          } else if (msg.kind === "unraid") {
            useRaids.getState().clear(msg.user ?? "");
          }
        }
        if (msg.type === "clearmsg") {
          const chan = (msg.channel ?? "").toLowerCase();
          if (chan && msg.msgId) enqueueMod(chan, { kind: "delete", msgId: msg.msgId });
          return;
        }
        if (msg.type === "clearchat") {
          const chan = (msg.channel ?? "").toLowerCase();
          if (!chan) return;
          if (msg.kind === "clear") enqueueMod(chan, { kind: "clear" });
          else if (msg.user) enqueueMod(chan, { kind: "user", user: msg.user });
          return;
        }
        if (msg.type !== "message" && msg.type !== "usernotice" && msg.type !== "whisper" && msg.type !== "notice") {
          return;
        }
        const line: ChatLine = { ...msg, key: `m${++keySeq}`, ts: Date.now() };
        const re = get().filterRegex ? safeRegex(get().filterRegex) : null;
        if (shouldFilter(line, re)) return;
        const chan = msg.channel ?? (msg.type === "whisper" ? "__whispers__" : "__notice__");
        enqueueLine(line, chan);
      });
    } finally {
      set({ connecting: false });
    }
  },
  disconnect: async () => {
    try {
      await ipc.chatDisconnect();
    } finally {
      if (chatUnlisten) {
        chatUnlisten();
        chatUnlisten = null;
      }
      if (flushTimer !== null) {
        clearTimeout(flushTimer);
        flushTimer = null;
      }
      pendingBatches = {};
      pendingMods = {};
      set({ connected: false, lines: [], byChannel: {}, activeChannel: null });
    }
  },
  reconnect: async () => {
    const active = get().activeChannel;
    await ipc.chatDisconnect().catch(() => {});
    if (chatUnlisten) {
      chatUnlisten();
      chatUnlisten = null;
    }
    set({ connected: false, connecting: false });
    await get().connect();
    if (active) await get().enterChannel(active);
  },
  enterChannel: async (login) => {
    const st = get();
    const active = login.toLowerCase();
    const previous = st.activeChannel;
    if (previous && previous !== active) {
      ipc.chatPart(previous).catch(() => {});
    }
    if (!st.connected) await st.connect();
    await ipc.chatJoin(active);
    if (flushTimer !== null) {
      clearTimeout(flushTimer);
      flushTimer = null;
      const batches = pendingBatches;
      pendingBatches = {};
      const mods = pendingMods;
      pendingMods = {};
      setBatchedLines(batches, mods);
    }
    set((s) => {
      const byChannel = trimChannels({ ...s.byChannel }, active);
      return {
        byChannel,
        activeChannel: active,
        lines: byChannel[active] ?? [],
      };
    });
  },
  leaveChannel: (login) => {
    const loginLower = login.toLowerCase();
    ipc.chatPart(loginLower).catch(() => {});
    set((s) => {
      const leaving = s.activeChannel === loginLower;
      return {
        byChannel: trimChannels({ ...s.byChannel }, null),
        activeChannel: leaving ? null : s.activeChannel,
        lines: leaving ? [] : s.lines,
      };
    });
  },
  send: async (text, replyTo) => {
    const st = get();
    if (!st.activeChannel) return;
    const message = replyTo?.user ? `@${replyTo.user} ${text}` : text;
    await ipc.chatSend(st.activeChannel, message);
    set((s) => ({ history: [...s.history.slice(-30), text] }));
  },
  sendWhisper: async (login, text) => {
    await ipc.chatWhisper(login, text);
  },
  loadEmotes: async (channelId) => {
    const loadSeq = ++emoteLoadSeq;
    try {
      const [badges, emotes, viewer, stv, btffz] = await Promise.all([
        ipc.fetchChatBadges(channelId).catch(() => []),
        ipc.fetchChatEmotes(channelId).catch(() => []),
        get().viewerEmotes.length ? Promise.resolve([]) : ipc.fetchViewerEmotes().then((v) => v.emotes).catch(() => []),
        ipc.fetchSeventvEmotes(channelId).catch(() => ({ emotes: [] })),
        ipc.fetchBttvFfzEmotes(channelId).catch(() => ({ emotes: [] })),
      ]);
      if (loadSeq !== emoteLoadSeq) return;
      const viewerList = viewer.length ? viewer : get().viewerEmotes;
      const emoteMap: Record<string, string> = {};
      const pickerEmotes: Record<string, string> = {};
      const unlocked = new Set(viewerList.map((e) => e.token));
      for (const e of btffz.emotes) {
        emoteMap[e.name] = e.url;
        pickerEmotes[e.name] = e.url;
      }
      for (const e of stv.emotes) {
        emoteMap[e.name] = e.url;
        pickerEmotes[e.name] = e.url;
      }
      for (const e of emotes) {
        const url = `https://static-cdn.jtvnw.net/emoticons/v2/${e.id}/default/dark/2.0`;
        emoteMap[e.name] = url;
        if (!LOCKED_EMOTE_TYPES.has(e.emoteType ?? "") || unlocked.has(e.name)) pickerEmotes[e.name] = url;
      }
      for (const e of viewerList) {
        emoteMap[e.token] = e.url;
        pickerEmotes[e.token] = e.url;
      }
      const seventvTokens = new Set(stv.emotes.map((e) => e.name));
      set({ badges, emoteMap, pickerEmotes, viewerEmotes: viewerList, seventvTokens });
    } catch (e) {
      if (loadSeq === emoteLoadSeq) console.error("emote load failed", e);
    }
  },
  setFilter: (regex) => set({ filterRegex: regex }),
  deleteMessage: async (msgId) => {
    const st = get();
    if (!st.activeChannel) return;
    await ipc.chatDelete(st.activeChannel, msgId);
    set((s) => ({
      lines: s.lines.map((l) => (l.msgId === msgId ? { ...l, deleted: true } : l)),
      byChannel: Object.fromEntries(
        Object.entries(s.byChannel).map(([k, v]) => [
          k,
          v.map((l) => (l.msgId === msgId ? { ...l, deleted: true } : l)),
        ]),
      ),
    }));
  },
  clearLocal: () => set({ lines: [] }),
  pushHistory: (text) => set((s) => ({ history: [...s.history.slice(-30), text] })),
}));
function safeRegex(src: string): RegExp | null {
  try {
    return new RegExp(src);
  } catch {
    return null;
  }
}
