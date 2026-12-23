import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { RefreshCw, Search, Settings2, Smile, Send, X } from "lucide-react";
import { useSettings } from "../../store/settings";
import { useChat, type ChatLine } from "../../store/chat";
import { useRaids } from "../../store/raids";
import { useAuth } from "../../store/auth";
import { ipc } from "../../ipc";
import ViewerCard from "./ViewerCard";
const EMPTY_LINES: ChatLine[] = [];
const FONT_SIZES = [
  { key: "sm", label: "S", cls: "text-[13px] leading-[18px]" },
  { key: "md", label: "M", cls: "text-sm leading-5" },
  { key: "lg", label: "L", cls: "text-[15px] leading-[22px]" },
] as const;
const MODERATION_OPTIONS = [
  { key: "none", label: "Do nothing" },
  { key: "hide", label: "Remove" },
  { key: "dim", label: "Dim" },
  { key: "strike", label: "Strike" },
] as const;
const PROFANITY_RE =
  /\b(?:fuck\w*|shit\w*|bitch\w*|cunt\w*|asshole\w*|bastard\w*|puss(?:y|ies)\w*|whore\w*|slut\w*|nigg(?:er|a)s?|faggot\w*|retard\w*|dumbass\w*|motherfuck\w*|bullshit\w*|dick(?:s|head\w*)?|cock(?:s)?|twat\w*|wanker\w*|bollocks\w*)\b/gi;
function maskProfanity(text: string): string {
  return text.replace(PROFANITY_RE, (m) => "*".repeat(m.length));
}
function clock(ts: number): string {
  const d = new Date(ts);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}
const URL_RE = /((?:https?:\/\/|www\.)[^\s\u0000-\u001f]+|(?<![\w@.-])(?:[a-z0-9-]+\.)*(?:clips\.twitch\.tv|twitch\.tv|twitch\.amazon\.com|youtube\.com|youtu\.be|google\.com|imgur\.com|reddit\.com|redd\.it|twitter\.com|x\.com|instagram\.com|facebook\.com|tiktok\.com|discord\.gg|discord\.com|github\.com|gist\.github\.com|streamable\.com|medal\.tv|amzn\.to|bit\.ly|t\.co|goo\.gl|soundcloud\.com|spotify\.com|open\.spotify\.com|wikipedia\.org|imdb\.com|amazon\.com|steampowered\.com|steamcommunity\.com|ibb\.co|prnt\.sc)(?:[/:?#][^\s\u0000-\u001f]*)?(?![\w-]))/gi;
function splitTrailingPunctuation(url: string): { url: string; tail: string } {
  let end = url.length;
  while (end > 0) {
    const ch = url[end - 1];
    if (/[.,;:!?\u2018\u2019\u201c\u201d'"]/i.test(ch)) {
      end--;
      continue;
    }
    if (ch === ")" || ch === "]" || ch === "}") {
      const open = (url.slice(0, end).match(/[([{]/g) ?? []).length;
      const close = (url.slice(0, end).match(/[)\]}]/g) ?? []).length;
      if (close > open) {
        end--;
        continue;
      }
    }
    break;
  }
  return { url: url.slice(0, end), tail: url.slice(end) };
}
const CLIP_URL_RE = /^https?:\/\/(?:www\.|m\.)?(?:clips\.twitch\.tv|twitch\.tv\/[^/?#]+\/clip)\/([A-Za-z0-9_-]+)/i;
function clipSlug(url: string): string | null {
  const m = url.match(CLIP_URL_RE);
  return m ? m[1] : null;
}
function linkify(text: string, keyBase: string): React.ReactNode[] {
  if (!text) return [];
  const parts: React.ReactNode[] = [];
  let last = 0;
  let idx = 0;
  for (const m of text.matchAll(URL_RE)) {
    const start = m.index ?? 0;
    if (start > last) parts.push(text.slice(last, start));
    const { url, tail } = splitTrailingPunctuation(m[0]);
    if (url) {
      const href = url.startsWith("www.") ? `https://${url}` : url;
      const slug = clipSlug(href);
      parts.push(
        <a
          key={`${keyBase}-l${idx++}`}
          href={slug ? `#/clip/${slug}` : href}
          data-clip={slug ?? undefined}
          onClick={
            slug
              ? undefined
              : (e) => {
                  e.preventDefault();
                  void ipc.openExternal(href).catch(() => {});
                }
          }
          title={slug ? "Open this clip in Twitchless" : href}
          className="break-all text-[var(--accent)] underline hover:text-[var(--accent-hover)]"
        >
          {url}
        </a>,
      );
    }
    if (tail) parts.push(tail);
    last = start + m[0].length;
  }
  if (last < text.length) parts.push(text.slice(last));
  return parts;
}
interface Props {
  channelLogin: string;
  channelDisplayName: string;
  channelId?: string | null;
}
function renderText(text: string, emoteMap: Record<string, string>, stv: Set<string>): React.ReactNode[] {
  const parts: React.ReactNode[] = [];
  let buffer = "";
  let idx = 0;
  const tokens = text.split(/(\s+)/);
  for (const tk of tokens) {
    const url = emoteMap[tk];
    if (url) {
      if (buffer) { parts.push(buffer); buffer = ""; }
      const cls = stv.has(tk) ? "chat-emote stv" : "chat-emote";
      parts.push(<img key={`e${idx++}`} src={url} alt={tk} title={tk} className={cls} loading="lazy" decoding="async" />);
    } else {
      buffer += tk;
    }
  }
  if (buffer) parts.push(...renderPlain(buffer, `t${idx}`));
  return parts;
}
function renderMessage(
  line: ChatLine,
  emoteMap: Record<string, string>,
  stv: Set<string>,
  filterProfanity: boolean,
): React.ReactNode[] {
  const raw = line.text ?? "";
  const text = filterProfanity ? maskProfanity(raw) : raw;
  if (line.emotes && line.emotes.length > 0) {
    const parts2: React.ReactNode[] = [];
    let cursor = 0;
    const sorted = [...line.emotes].sort((a, b) => a.start - b.start);
    for (const em of sorted) {
      if (em.start > text.length || em.end > text.length) continue;
      if (em.start > cursor) parts2.push(...renderPlain(text.slice(cursor, em.start), `s${cursor}`));
      parts2.push(
        <img key={`em${em.start}-${em.id}`} src={em.url} alt={em.token} title={em.token} className="chat-emote" loading="lazy" decoding="async" />,
      );
      cursor = em.end;
    }
    if (cursor < text.length) parts2.push(...renderPlain(text.slice(cursor), `s${cursor}`));
    return parts2;
  }
  return renderText(text, emoteMap, stv);
}
const MENTION_RE = /(^|\s)@([A-Za-z0-9_]{3,25})/g;
function renderPlain(text: string, keyBase: string): React.ReactNode[] {
  if (!text.includes("@")) return linkify(text, keyBase);
  const parts: React.ReactNode[] = [];
  let last = 0;
  let idx = 0;
  for (const m of text.matchAll(MENTION_RE)) {
    const at = m.index ?? 0;
    const nameStart = at + m[1].length;
    if (nameStart > last) parts.push(...linkify(text.slice(last, nameStart), `${keyBase}-p${idx}`));
    const login = m[2];
    parts.push(
      <span
        key={`${keyBase}-m${idx++}`}
        data-usercard={login.toLowerCase()}
        className="cursor-pointer font-medium text-[var(--accent)] hover:underline"
      >
        @{login}
      </span>,
    );
    last = nameStart + login.length + 1;
  }
  if (last < text.length) parts.push(...linkify(text.slice(last), `${keyBase}-t`));
  return parts;
}
function hashColor(name: string): string {
  let h = 0;
  for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) | 0;
  const hue = Math.abs(h) % 360;
  return `hsl(${hue} 65% 60%)`;
}
export default function ChatPanel({ channelLogin, channelDisplayName, channelId }: Props) {
  const loadEmotes = useChat((s) => s.loadEmotes);
  const sendMessage = useChat((s) => s.send);
  const reconnectChat = useChat((s) => s.reconnect);
  const navigate = useNavigate();
  const session = useAuth((s) => s.session);
  const [input, setInput] = useState("");
  const [replyTo, setReplyTo] = useState<ChatLine | null>(null);
  const [showPicker, setShowPicker] = useState(false);
  const [emoteQuery, setEmoteQuery] = useState("");
  const emoteSearchRef = useRef<HTMLInputElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const [completion, setCompletion] = useState<{
    matches: string[];
    index: number;
    start: number;
    end: number;
    value: string;
  } | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const [atBottom, setAtBottom] = useState(true);
  const [showChatSettings, setShowChatSettings] = useState(false);
  const [reconnecting, setReconnecting] = useState(false);
  const [reconnectError, setReconnectError] = useState("");
  const chatSettingsRef = useRef<HTMLDivElement>(null);
  const [userCard, setUserCard] = useState<{ login: string; x: number; y: number } | null>(null);
  const settings = useSettings((s) => s.settings);
  const update = useSettings((s) => s.update);
  const density = FONT_SIZES.find((f) => f.key === settings.chatFontSize) ?? FONT_SIZES[1];
  const rowPad = settings.chatCompact ? "py-0.5" : "py-1";
  const modStyle = settings.chatModerationStyle ?? "strike";
  const profanityFilter = settings.chatProfanityFilter ?? false;
  const deletedClass = (line: ChatLine) => {
    if (!line.deleted || modStyle === "none") return "";
    return modStyle === "strike" ? "deleted-line deleted-strike" : "deleted-line";
  };
  const channel = channelLogin.toLowerCase();
  const lines = useChat((s) => s.byChannel[channel] ?? EMPTY_LINES);
  const raid = useRaids((s) => s.byChannel[channel]);
  const emoteMap = useChat((s) => s.emoteMap);
  const pickerEmotes = useChat((s) => s.pickerEmotes);
  const stvTokens = useChat((s) => s.seventvTokens);
  const badges = useChat((s) => s.badges);
  const viewerEmotes = useChat((s) => s.viewerEmotes);
  useEffect(() => {
    if (channelId) loadEmotes(channelId);
  }, [channelId, loadEmotes]);
  useEffect(() => {
    if (!showChatSettings) return;
    const onDown = (e: MouseEvent) => {
      if (!chatSettingsRef.current?.contains(e.target as Node)) setShowChatSettings(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [showChatSettings]);
  useEffect(() => {
    if (showPicker) {
      emoteSearchRef.current?.focus();
    } else {
      setEmoteQuery("");
    }
  }, [showPicker]);
  useEffect(() => {
    setEmoteQuery("");
  }, [channel]);
  const pickerEntries = useMemo(() => {
    const all = Object.entries(pickerEmotes);
    const q = emoteQuery.trim().toLowerCase();
    if (!q) return all;
    return all.filter(([token]) => token.toLowerCase().includes(q));
  }, [pickerEmotes, emoteQuery]);
  const emoteTokens = useMemo(
    () => Object.keys(pickerEmotes).sort((a, b) => a.localeCompare(b)),
    [pickerEmotes],
  );
  const lastScrollTopRef = useRef(0);
  useLayoutEffect(() => {
    const el = listRef.current;
    if (el && atBottom) {
      el.scrollTop = el.scrollHeight;
      lastScrollTopRef.current = el.scrollTop;
    }
  }, [lines, atBottom]);
  const onScroll = () => {
    const el = listRef.current;
    if (!el) return;
    const top = el.scrollTop;
    const prev = lastScrollTopRef.current;
    lastScrollTopRef.current = top;
    const nearBottom = el.scrollHeight - top - el.clientHeight < 40;
    if (nearBottom) {
      if (!atBottom) setAtBottom(true);
    } else if (top < prev) {
      setAtBottom(false);
    }
  };
  const badgeImg = (setId: string, version: string) => {
    const b =
      badges.find((x) => x.setId === setId && x.version === version) ??
      badges.find((x) => x.setId === setId && x.version === "1");
    if (!b) return null;
    return <img src={b.imageUrl1x} title={b.title} className="mr-1 inline-block h-[18px] w-[18px] align-middle" alt="" loading="lazy" decoding="async" />;
  };
  const openClip = async (slug: string) => {
    try {
      const c = await ipc.fetchClip(slug);
      if (!c.broadcasterLogin) throw new Error("clip has no channel");
      navigate(`/channel/${c.broadcasterLogin}?clip=${c.slug}`);
    } catch (err) {
      console.error("open clip failed", err);
      navigate(`/clip/${slug}`);
    }
  };
  const send = async () => {
    const text = input.trim();
    if (!text) return;
    try {
      await sendMessage(text, replyTo);
      setInput("");
      setReplyTo(null);
    } catch (e) {
      console.error("send failed", e);
    }
  };
  const reconnect = async () => {
    if (reconnecting) return;
    setReconnecting(true);
    setReconnectError("");
    try {
      await reconnectChat();
    } catch (e) {
      setReconnectError(String(e));
    } finally {
      setReconnecting(false);
    }
  };
  const insertEmote = (
    token: string,
    index: number,
    session: { matches: string[]; index: number; start: number; end: number; value: string } | null = completion,
  ) => {
    if (!session) return;
    const next = input.slice(0, session.start) + token + " " + input.slice(session.end);
    const caret = session.start + token.length + 1;
    setInput(next);
    setCompletion({ ...session, index, end: caret, value: next });
    requestAnimationFrame(() => {
      const el = inputRef.current;
      if (el) el.setSelectionRange(caret, caret);
    });
  };
  const onComposerKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape" && completion) {
      e.preventDefault();
      setCompletion(null);
      return;
    }
    if (e.key === "Tab") {
      const value = e.currentTarget.value;
      const caret = e.currentTarget.selectionStart ?? value.length;
      let session = completion && completion.value === value && completion.end === caret ? completion : null;
      if (!session) {
        const prefix = (value.slice(0, caret).match(/(\S+)$/) ?? [])[1] ?? "";
        if (!prefix) {
          setCompletion(null);
          return;
        }
        const q = prefix.toLowerCase();
        let matches = emoteTokens.filter((token) => token.toLowerCase().startsWith(q));
        if (matches.length === 0) {
          setCompletion(null);
          return;
        }
        matches.sort((a, b) => a.length - b.length || a.localeCompare(b));
        matches = matches.slice(0, 24);
        session = { matches, index: -1, start: caret - prefix.length, end: caret, value };
      }
      e.preventDefault();
      const step = e.shiftKey ? -1 : 1;
      const index =
        session.index === -1
          ? e.shiftKey
            ? session.matches.length - 1
            : 0
          : (session.index + step + session.matches.length) % session.matches.length;
      insertEmote(session.matches[index], index, session);
      return;
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      setCompletion(null);
      send();
    }
  };
  return (
    <div className="flex h-full min-h-0 flex-col border-l border-[var(--border)] bg-[var(--bg-elev)]">
      <div className="flex h-11 shrink-0 items-center justify-between border-b border-[var(--border)] px-3">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate text-sm font-semibold">Chat</span>
          <span className="truncate text-xs text-[var(--text-dim)]">{channelDisplayName}</span>
        </div>
        <button
          onClick={() => void reconnect()}
          disabled={reconnecting}
          title="Reconnect chat"
          aria-label="Reconnect chat"
          className="rounded p-1 text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)] disabled:opacity-50"
        >
          <RefreshCw size={14} className={reconnecting ? "animate-spin" : ""} />
        </button>
      </div>
      {reconnectError && (
        <div className="break-words border-b border-[var(--border)] px-3 py-1 text-[11px] text-[var(--danger)]">
          {reconnectError}
        </div>
      )}
      {raid && (
        <div className="raid-banner shrink-0 border-b border-[var(--border)] bg-[var(--accent)]/10 px-3 py-2">
          <div className="flex items-center gap-1.5">
            <span className="raid-pulse h-1.5 w-1.5 rounded-full bg-[var(--accent)]" />
            <span className="text-[10px] font-bold uppercase tracking-wider text-[var(--accent)]">
              {raid.status === "going" ? "Raid" : "Raid starting"}
            </span>
          </div>
          <div className="mt-0.5 text-xs leading-4">
            <span className="font-semibold">{raid.sourceName}</span>{" "}
            {raid.status === "going" && raid.target ? (
              <>
                is raiding{" "}
                <button
                  onClick={() => {
                    const target = raid.target?.login;
                    if (!target) return;
                    useRaids.getState().clear(channelLogin);
                    navigate(`/channel/${target}`);
                  }}
                  className="font-semibold text-[var(--accent)] hover:underline"
                >
                  {raid.target.displayName}
                </button>{" "}
                — taking you there…
              </>
            ) : (
              <>
                is raiding with {raid.viewers.toLocaleString()} viewers
                {session?.loggedIn
                  ? " — you'll be moved when it goes through."
                  : " — sign in to follow the raid automatically."}
              </>
            )}
          </div>
        </div>
      )}
      <div
        ref={listRef}
        onScroll={onScroll}
        onClick={(e) => {
          const t = (e.target as HTMLElement).closest("[data-usercard]");
          if (t) {
            e.preventDefault();
            e.stopPropagation();
            const login = t.getAttribute("data-usercard");
            if (login) setUserCard({ login, x: e.clientX, y: e.clientY });
            return;
          }
          const c = (e.target as HTMLElement).closest("[data-clip]");
          if (c) {
            e.preventDefault();
            const slug = c.getAttribute("data-clip");
            if (slug) void openClip(slug);
          }
        }}
        className="min-h-0 flex-1 overflow-y-auto px-3 py-2"
      >
        {lines.length === 0 && (
          <div className="py-10 text-center text-xs text-[var(--text-dim)]">
            Welcome to the chat room! Messages will appear here.
          </div>
        )}
        {lines.map((line) => {
          if (line.deleted && modStyle === "hide") return null;
          if (line.type === "usernotice") {
            return (
              <div key={line.key} className="msg-highlight chat-line my-1 rounded p-1.5 text-xs">
                <span className="font-semibold text-[var(--accent)]">{line.systemMsg ?? line.kind}</span>
                {line.text && <span> — {renderText(line.text, emoteMap, stvTokens)}</span>}
              </div>
            );
          }
          const nameColor = line.color && line.color !== "" ? line.color : hashColor(line.user ?? "");
          return (
            <div
              key={line.key}
              className={`chat-line group relative line-fade break-words ${density.cls} ${rowPad} ${                line.highlighted ? "msg-highlight" : ""} ${line.firstMsg ? "first-msg" : ""} ${deletedClass(line)}`}
              onDoubleClick={() => setReplyTo(line)}
            >
              {settings.chatTimestamps && (
                <span className="mr-1.5 shrink-0 tabular-nums text-[10px] text-[var(--text-dim)] opacity-70">
                  {clock(line.ts)}
                </span>
              )}
              {line.replyParentUser && (
                <div className="text-[11px] text-[var(--text-dim)]">
                  ↩ replying to @{line.replyParentUser}: {(line.replyParentText ?? "").slice(0, 40)}
                </div>
              )}
              {line.badges?.map((b) => (
                <span key={`${b.setId}-${b.version}`}>{badgeImg(b.setId, b.version)}</span>
              ))}
              <span
                style={{ color: nameColor }}
                data-usercard={(line.user ?? "").toLowerCase()}
                className="cursor-pointer font-semibold hover:underline"
              >
                {line.displayName ?? line.user}
              </span>
              <span className="text-[var(--text-dim)]">: </span>
              <span>{renderMessage(line, emoteMap, stvTokens, profanityFilter)}</span>
            </div>
          );
        })}
      </div>
      {!atBottom && (
        <button
          onClick={() => {
            const el = listRef.current;
            if (el) {
              el.scrollTop = el.scrollHeight;
              lastScrollTopRef.current = el.scrollTop;
              setAtBottom(true);
            }
          }}
          className="mx-3 mb-1 rounded border border-[var(--border)] py-1 text-xs text-[var(--text-dim)] hover:bg-[var(--bg-hover)]"
        >
          Chat paused — click to resume
        </button>
      )}
      {replyTo && (
        <div className="mx-3 mb-1 flex items-center justify-between rounded border border-[var(--border)] bg-[var(--bg)] px-2 py-1 text-xs">
          <span className="truncate text-[var(--text-dim)]">
            Replying to @{replyTo.user}: {(replyTo.text ?? "").slice(0, 40)}
          </span>
          <button onClick={() => setReplyTo(null)} className="ml-2 text-[var(--text-dim)] hover:text-[var(--text)]">✕</button>
        </div>
      )}
      {showPicker && (
        <div className="mx-3 mb-2 rounded border border-[var(--border)] bg-[var(--bg)] p-2">
          <div className="mb-2 flex items-center gap-1.5 rounded border border-[var(--border)] bg-[var(--bg-elev)] px-2 py-1 focus-within:border-[var(--accent)]">
            <Search size={13} className="shrink-0 text-[var(--text-dim)]" />
            <input
              ref={emoteSearchRef}
              value={emoteQuery}
              onChange={(e) => setEmoteQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && pickerEntries.length > 0) {
                  e.preventDefault();
                  setInput((v) => v + pickerEntries[0][0] + " ");
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  setEmoteQuery("");
                }
              }}
              placeholder="Search emotes"
              className="w-full bg-transparent text-xs outline-none placeholder:text-[var(--text-dim)]"
            />
            {emoteQuery && (
              <button
                onClick={() => setEmoteQuery("")}
                title="Clear search"
                className="shrink-0 text-[var(--text-dim)] hover:text-[var(--text)]"
              >
                <X size={13} />
              </button>
            )}
          </div>
          <div className="max-h-52 overflow-y-auto">
            <div className="grid grid-cols-7 gap-1">
              {pickerEntries.map(([token, url]) => (
                <button
                  key={token}
                  title={token}
                  onClick={() => {
                    setInput((v) => v + token + " ");
                    emoteSearchRef.current?.focus();
                  }}
                >
                  <img src={url} alt={token} className="chat-emote" loading="lazy" decoding="async" />
                </button>
              ))}
            </div>
            {pickerEntries.length === 0 && (
              <div className="py-6 text-center text-xs text-[var(--text-dim)]">
                No emotes match “{emoteQuery}”
              </div>
            )}
          </div>
          <div className="mt-2 border-t border-[var(--border)] pt-2 text-[10px] text-[var(--text-dim)]">
            {emoteQuery ? `${pickerEntries.length} of ${Object.keys(pickerEmotes).length} emotes` : `${Object.keys(pickerEmotes).length} emotes`}
            {viewerEmotes.length > 0 ? ` · ${viewerEmotes.length} available to you` : ""}
          </div>
        </div>
      )}
      <div className="shrink-0 border-t border-[var(--border)] p-3">
        <div className="relative flex items-center gap-2 rounded-md border border-[var(--border)] bg-[var(--bg)] px-2 py-1.5 focus-within:border-[var(--accent)]">
          {completion && (
            <div className="absolute bottom-full left-0 right-0 z-30 mb-2 rounded-md border border-[var(--border)] bg-[var(--bg)] p-1.5 shadow-xl">
              <div className="flex gap-1 overflow-x-auto pb-0.5">
                {completion.matches.map((token, i) => (
                  <button
                    key={token}
                    type="button"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => insertEmote(token, i)}
                    title={token}
                    className={`flex shrink-0 flex-col items-center gap-0.5 rounded px-1 py-0.5 ${i === completion.index ? "bg-[var(--bg-hover)] ring-1 ring-[var(--accent)]" : "hover:bg-[var(--bg-hover)]"}`}
                  >
                    <img src={pickerEmotes[token]} alt="" className="h-7 w-7 object-contain" loading="lazy" decoding="async" />
                    <span className="max-w-[64px] truncate text-[9px] text-[var(--text-dim)]">{token}</span>
                  </button>
                ))}
              </div>
              <div className="mt-1 text-center text-[9px] text-[var(--text-dim)]">
                Tab to cycle · Shift+Tab back · Enter to send
              </div>
            </div>
          )}
          <input
            ref={inputRef}
            value={input}
            onChange={(e) => {
              setInput(e.target.value);
              setCompletion(null);
            }}
            onKeyDown={onComposerKeyDown}
            onBlur={() => setCompletion(null)}
            placeholder={
              session?.loggedIn ? "Send a message" : "Log in to chat"
            }
            disabled={!session?.loggedIn}
            className="w-full bg-transparent text-sm outline-none placeholder:text-[var(--text-dim)]"
          />
          <button onClick={() => setShowPicker((v) => !v)} title="Emote picker" className="text-[var(--text-dim)] hover:text-[var(--text)]">
            <Smile size={18} />
          </button>
          <button onClick={send} title="Send" className="text-[var(--accent)] hover:opacity-80" disabled={!session?.loggedIn}>
            <Send size={16} />
          </button>
        </div>
        <div ref={chatSettingsRef} className="relative mt-1 flex items-center justify-between">
          <span className="text-[10px] text-[var(--text-dim)]">Double-click a message to reply</span>
          <button
            onClick={() => setShowChatSettings((v) => !v)}
            title="Chat settings"
            aria-label="Chat settings"
            className={`rounded p-1 hover:bg-[var(--bg-hover)] ${showChatSettings ? "text-[var(--accent)]" : "text-[var(--text-dim)]"} hover:text-[var(--text)]`}
          >
            <Settings2 size={14} />
          </button>
          {showChatSettings && (
            <div className="absolute bottom-full right-0 z-40 mb-2 w-64 rounded-md border border-[var(--border)] bg-[var(--bg)] p-3 text-xs shadow-xl">
              <div className="mb-2 font-semibold">Chat density</div>
              <div className="mb-3 flex items-center justify-between gap-2">
                <span className="text-[var(--text-dim)]">Text size</span>
                <div className="flex gap-1">
                  {FONT_SIZES.map((f) => (
                    <button
                      key={f.key}
                      onClick={() => void update({ chatFontSize: f.key })}
                      className={`h-6 w-7 rounded border text-[11px] ${                        settings.chatFontSize === f.key
                          ? "border-[var(--accent)] bg-[var(--accent)] text-white"
                          : "border-[var(--border)] hover:bg-[var(--bg-hover)]"}`}
                    >
                      {f.label}
                    </button>
                  ))}
                </div>
              </div>
              <label className="mb-2 flex items-center justify-between gap-2">
                <span className="text-[var(--text-dim)]">Timestamps</span>
                <input
                  type="checkbox"
                  checked={settings.chatTimestamps}
                  onChange={(e) => void update({ chatTimestamps: e.target.checked })}
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </label>
              <label className="flex items-center justify-between gap-2">
                <span className="text-[var(--text-dim)]">Compact rows</span>
                <input
                  type="checkbox"
                  checked={settings.chatCompact}
                  onChange={(e) => void update({ chatCompact: e.target.checked })}
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </label>
              <div className="mt-2 border-t border-[var(--border)] pt-2">
                <div className="mb-1 text-[var(--text-dim)]">Deleted messages</div>
                <div className="grid grid-cols-2 gap-1">
                  {MODERATION_OPTIONS.map((o) => (
                    <button
                      key={o.key}
                      onClick={() => void update({ chatModerationStyle: o.key })}
                      className={`h-6 rounded border text-[11px] ${                        modStyle === o.key
                          ? "border-[var(--accent)] bg-[var(--accent)] text-white"
                          : "border-[var(--border)] hover:bg-[var(--bg-hover)]"}`}
                    >
                      {o.label}
                    </button>
                  ))}
                </div>
              </div>
              <label className="mt-2 flex items-center justify-between gap-2 border-t border-[var(--border)] pt-2">
                <span className="text-[var(--text-dim)]">Profanity filter</span>
                <input
                  type="checkbox"
                  checked={profanityFilter}
                  onChange={(e) => void update({ chatProfanityFilter: e.target.checked })}
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </label>
            </div>
          )}
        </div>
      </div>
      {userCard && (
        <ViewerCard login={userCard.login} anchor={{ x: userCard.x, y: userCard.y }} onClose={() => setUserCard(null)} />
      )}
    </div>
  );
}
