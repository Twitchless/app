import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate, useParams, useSearchParams } from "react-router-dom";
import { Users } from "lucide-react";
import PlayerView from "../components/player/PlayerView";
import ChatPanel from "../components/chat/ChatPanel";
import StreamCard from "../components/common/StreamCard";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
import { useAuth } from "../store/auth";
import { useSettings } from "../store/settings";
import { usePlayer } from "../store/player";
import { useChat } from "../store/chat";
import { useRaids } from "../store/raids";
import type { ChannelDetail, Clip, Video } from "../types";
function fmt(n: number): string {
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1).replace(/\.0$/, "") + "M";
  if (n >= 1_000) return (n / 1_000).toFixed(1).replace(/\.0$/, "") + "K";
  return String(n);
}
function timeAgo(iso: string | null): string {
  if (!iso) return "";
  const s = (Date.now() - new Date(iso).getTime()) / 1000;
  if (s < 3600) return `${Math.max(1, Math.floor(s / 60))}m ago`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`;
  return `${Math.floor(s / 86400)}d ago`;
}
function fmtLen(s: number): string {
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  return h > 0 ? `${h}h${String(m).padStart(2, "0")}m` : `${m}m`;
}
export default function ChannelPage() {
  const { login } = useParams<{ login: string }>();
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const clipParam = searchParams.get("clip");
  const vodParam = searchParams.get("vod");
  const session = useAuth((s) => s.session);
  const settings = useSettings((s) => s.settings);
  const updateSettings = useSettings((s) => s.update);
  const [channel, setChannel] = useState<ChannelDetail | null>(null);
  const [videos, setVideos] = useState<Video[]>([]);
  const [clips, setClips] = useState<Clip[]>([]);
  const [vod, setVod] = useState<Video | null>(null);
  const [clip, setClip] = useState<Clip | null>(null);
  const [clipResolving, setClipResolving] = useState(!!clipParam);
  const [mediaError, setMediaError] = useState<string | null>(null);
  const loadSeq = useRef(0);
  const [vodResolving, setVodResolving] = useState(!!vodParam);
  const [mediaTab, setMediaTab] = useState<"vods" | "clips">("vods");
  const videosRef = useRef<Video[]>(videos);
  const clipsRef = useRef<Clip[]>(clips);
  videosRef.current = videos;
  clipsRef.current = clips;
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const savedChatWidth = useSettings((s) => s.settings.chatWidth);
  const [chatWidth, setChatWidth] = useState(useSettings.getState().settings.chatWidth);
  const chatWidthRef = useRef(chatWidth);
  const chatWidthTouched = useRef(false);
  chatWidthRef.current = chatWidth;
  const dragging = useRef(false);
  const load = useCallback(async (login: string) => {
    const seq = ++loadSeq.current;
    setLoading(true);
    setError(null);
    setMediaError(null);
    try {
      const c = await ipc.fetchChannel(login);
      if (seq !== loadSeq.current) return;
      setChannel(c);
      setLoading(false);
      void Promise.allSettled([
        ipc.fetchVideos(login, 15, null, c.id),
        ipc.fetchClips(login, 15, c.id),
      ]).then(([videos, clips]) => {
        if (seq !== loadSeq.current) return;
        if (videos.status === "fulfilled") setVideos(videos.value.items);
        if (clips.status === "fulfilled") setClips(clips.value.items);
        if (videos.status === "rejected" && clips.status === "rejected") {
          setMediaError("Couldn't load this channel's VODs and clips.");
        }
      });
    } catch (e) {
      if (seq !== loadSeq.current) return;
      setError(String(e));
      setLoading(false);
    }
  }, [session?.loggedIn]);
  useEffect(() => {
    if (login) {
      setVod(null);
      setClip(null);
      setClips([]);
      setVideos([]);
      load(login);
    }
  }, [login]);
  useEffect(() => {
    if (!channel?.login) return;
    const login = channel.login;
    void useChat.getState().enterChannel(login);
    return () => useChat.getState().leaveChannel(login);
  }, [channel?.login]);
  const livePlayerChannel = usePlayer((s) => s.channel);
  const raidWatchId =
    channel?.id && channel.live && !vodParam && !clipParam && livePlayerChannel === channel.login
      ? channel.id
      : null;
  useEffect(() => {
    if (!raidWatchId) return;
    void ipc.raidWatch(raidWatchId).catch(() => {});
  }, [raidWatchId]);
  const raid = useRaids((s) => (login ? s.byChannel[login.toLowerCase()] : undefined));
  const raidedTo = useRef<string | null>(null);
  useEffect(() => {
    const target = raid?.target?.login;
    if (!raid || raid.status !== "going" || !target) return;
    if (vodParam || clipParam) return;
    if (raidedTo.current === target) return;
    raidedTo.current = target;
    const timer = setTimeout(() => {
      if (login) useRaids.getState().clear(login);
      navigate(`/channel/${target}`);
    }, 2600);
    return () => clearTimeout(timer);
  }, [raid?.status, raid?.target?.login, login, navigate, vodParam, clipParam]);
  const backToLiveUrl = () => {
    if (clipParam || vodParam) navigate(`/channel/${login}`, { replace: true });
  };
  const onPlayRequested = () => {
    if (!channel) return;
    const hadParams = !!clipParam || !!vodParam;
    backToLiveUrl();
    if (!hadParams) void usePlayer.getState().play(channel.login, settings.defaultQuality);
  };
  const onPlayVod = (v: Video) => {
    navigate(`/channel/${login}?vod=${v.id}`, { replace: true });
  };
  const onPlayClip = (c: Clip) => {
    navigate(`/channel/${login}?clip=${c.slug}`, { replace: true });
  };
  const onBackToLive = () => {
    backToLiveUrl();
    if (!channel?.live) void usePlayer.getState().stop();
  };
  useEffect(() => {
    if (!clipParam) {
      setClip(null);
      setClipResolving(false);
      return;
    }
    if (usePlayer.getState().clipSlug === clipParam) {
      setClipResolving(false);
      return;
    }
    let cancelled = false;
    setClipResolving(true);
    void (async () => {
      try {
        const local = clipsRef.current.find((c) => c.slug === clipParam) ?? null;
        const c = local ?? (await ipc.fetchClip(clipParam));
        if (cancelled) return;
        if (c.broadcasterLogin && login && c.broadcasterLogin.toLowerCase() !== login.toLowerCase()) {
          navigate(`/channel/${c.broadcasterLogin}?clip=${clipParam}`, { replace: true });
          return;
        }
        setVod(null);
        setClip(c);
        setMediaTab("clips");
        void updateSettings({ chatCollapsed: true });
        void usePlayer.getState().playClip(c.slug);
      } catch (e) {
        console.error("clip not found", e);
      } finally {
        if (!cancelled) setClipResolving(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [clipParam, login]);
  useEffect(() => {
    if (!vodParam) {
      setVod(null);
      setVodResolving(false);
      return;
    }
    if (usePlayer.getState().vodId === vodParam) {
      setVodResolving(false);
      return;
    }
    let cancelled = false;
    setVodResolving(true);
    void (async () => {
      try {
        const local = videosRef.current.find((v) => v.id === vodParam) ?? null;
        const v = local ?? (await ipc.fetchVideo(vodParam));
        if (cancelled) return;
        setClip(null);
        setVod(v);
        setMediaTab("vods");
        void updateSettings({ chatCollapsed: true });
        void usePlayer.getState().playVod(v.id);
      } catch (e) {
        console.error("vod not found", e);
      } finally {
        if (!cancelled) setVodResolving(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [vodParam, login]);
  const autoOpenedFor = useRef<string | null>(null);
  useEffect(() => {
    if (!channel?.live || livePlayerChannel !== channel.login) {
      autoOpenedFor.current = null;
      return;
    }
    if (autoOpenedFor.current === channel.login) return;
    autoOpenedFor.current = channel.login;
    if (useSettings.getState().settings.chatCollapsed) {
      void updateSettings({ chatCollapsed: false });
    }
  }, [channel?.login, channel?.live, livePlayerChannel]);
  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      if (!dragging.current) return;
      chatWidthTouched.current = true;
      const width = window.innerWidth - e.clientX;
      setChatWidth(Math.min(600, Math.max(240, width)));
    };
    const onUp = () => {
      if (!dragging.current) return;
      dragging.current = false;
      document.body.style.cursor = "";
      void useSettings.getState().update({ chatWidth: chatWidthRef.current });
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, []);
  useEffect(() => {
    if (!chatWidthTouched.current) setChatWidth(savedChatWidth);
  }, [savedChatWidth]);
  if (!login) return null;
  if (loading || clipResolving || vodResolving) return <Spinner label={`Loading ${login}…`} />;
  if (error || !channel) return <ErrorBox message={error ?? "Unknown error"} onRetry={() => load(login)} />;
  return (
    <div className="flex h-full min-h-0">
      <div className="flex min-w-0 flex-1 flex-col overflow-y-auto">
        {(channel.live || vod || clip) && (
          <PlayerView
            login={channel.login}
            live={!!channel.live}
            title={channel.displayName}
            streamTitle={channel.stream?.title ?? channel.description ?? ""}
            game={channel.stream?.game ?? clip?.game ?? null}
            viewers={channel.stream?.viewers ?? null}
            startedAt={channel.stream?.startedAt ?? null}
            vod={vod}
            clip={clip}
            onPlayRequested={onPlayRequested}
            onBackToLive={onBackToLive}
          />
        )}
        <div className="flex items-start gap-4 border-b border-[var(--border)] bg-[var(--bg-elev)] p-4">
          <img src={channel.avatar ?? ""} className="h-14 w-14 rounded-full" alt="" />
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <h2 className="truncate text-lg font-bold">{channel.displayName}</h2>
              {(channel.isPartner || channel.isAffiliate) && (
                <span className="rounded bg-[var(--accent)] px-1.5 py-0.5 text-[10px] font-bold text-white">
                  {channel.isPartner ? "PARTNER" : "AFFILIATE"}
                </span>
              )}
              {channel.live && (
                <span className="rounded bg-[var(--live)] px-1.5 py-0.5 text-[10px] font-bold text-white">LIVE</span>
              )}
            </div>
            <div className="mt-1 flex flex-wrap items-center gap-3 text-sm text-[var(--text-dim)]">
              {channel.followers > 0 && (
                <span className="flex items-center gap-1"><Users size={13} /> {fmt(channel.followers)} followers</span>
              )}
              {channel.team?.displayName && <span>Team: {channel.team.displayName}</span>}
              <span>Joined {channel.createdAt?.slice(0, 10)}</span>
            </div>
            {channel.description && (
              <p className="mt-2 whitespace-pre-wrap text-sm text-[var(--text-dim)]">{channel.description}</p>
            )}
            {channel.socials?.length > 0 && (
              <div className="mt-2 flex flex-wrap gap-2">
                {channel.socials.map((s) => (
                  <button
                    key={s.url}
                    onClick={() => void ipc.openExternal(s.url).catch(() => {})}
                    className="rounded border border-[var(--border)] px-2 py-0.5 text-xs hover:border-[var(--accent)]"
                  >
                    {s.name}
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
        {(videos.length > 0 || clips.length > 0 || mediaError) && (
          <div className="border-b border-[var(--border)] p-4">
            <div className="mb-3 flex items-center gap-2">
              <button
                onClick={() => setMediaTab("vods")}
                className={`rounded px-3 py-1.5 text-sm font-semibold ${                  mediaTab === "vods"
                    ? "bg-[var(--accent)] text-white"
                    : "text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"}`}
              >
                VODs
              </button>
              <button
                onClick={() => setMediaTab("clips")}
                className={`rounded px-3 py-1.5 text-sm font-semibold ${                  mediaTab === "clips"
                    ? "bg-[var(--accent)] text-white"
                    : "text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"}`}
              >
                Clips
              </button>
            </div>
            {mediaTab === "vods" ? (
              videos.length === 0 ? (
                <div className="py-6 text-center text-xs text-[var(--text-dim)]">{mediaError ?? "No VODs available"}</div>
              ) : (
                <div className="grid grid-cols-3 gap-4">
                  {videos.map((v) => (
                    <div
                      key={v.id}
                      className={`group cursor-pointer ${vod?.id === v.id ? "ring-2 ring-[var(--accent)] rounded-lg" : ""}`}
                      onClick={() => onPlayVod(v)}
                      title={`Play VOD: ${v.title}`}
                    >
                      <div className="relative overflow-hidden rounded-lg">
                        {v.preview && (
                          <img src={v.preview} className="aspect-video w-full object-cover" loading="lazy" alt="" />
                        )}
                        <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 text-xs text-white">
                          {fmtLen(v.length)}
                        </span>
                        <div className="absolute inset-0 hidden items-center justify-center bg-black/30 group-hover:flex">
                          <span className="rounded bg-[var(--accent)] px-2 py-1 text-xs font-semibold text-white">Play VOD</span>
                        </div>
                      </div>
                      <div className="mt-1 truncate text-sm font-semibold" title={v.title}>{v.title}</div>
                      <div className="text-xs text-[var(--text-dim)]">
                        {v.views.toLocaleString()} views · {timeAgo(v.createdAt)}
                      </div>
                    </div>
                  ))}
                </div>
              )
            ) : clips.length === 0 ? (
              <div className="py-6 text-center text-xs text-[var(--text-dim)]">{mediaError ?? "No clips available"}</div>
            ) : (
              <div className="grid grid-cols-3 gap-4">
                {clips.map((c) => (
                  <div
                    key={c.id}
                    className={`group cursor-pointer ${clip?.slug === c.slug ? "ring-2 ring-[var(--accent)] rounded-lg" : ""}`}
                    onClick={() => onPlayClip(c)}
                    title={`Play clip: ${c.title}`}
                  >
                    <div className="relative overflow-hidden rounded-lg">
                      {c.preview && (
                        <img src={c.preview} className="aspect-video w-full object-cover" loading="lazy" alt="" />
                      )}
                      <span className="absolute bottom-1 right-1 rounded bg-black/70 px-1 text-xs text-white">
                        {fmtLen(c.length)}
                      </span>
                      <div className="absolute inset-0 hidden items-center justify-center bg-black/30 group-hover:flex">
                        <span className="rounded bg-[var(--accent)] px-2 py-1 text-xs font-semibold text-white">Play clip</span>
                      </div>
                    </div>
                    <div className="mt-1 truncate text-sm font-semibold" title={c.title}>{c.title}</div>
                    <div className="truncate text-xs text-[var(--text-dim)]">
                      {c.views.toLocaleString()} views
                      {c.curator ? ` · clipped by ${c.curator}` : ""}
                      {c.createdAt ? ` · ${timeAgo(c.createdAt)}` : ""}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
        {channel.schedule?.segments?.length ? (
          <div className="border-b border-[var(--border)] p-4">
            <h3 className="mb-2 text-sm font-semibold uppercase tracking-wide text-[var(--text-dim)]">Schedule</h3>
            <div className="space-y-1">
              {channel.schedule.segments.slice(0, 5).map((seg, i) => (
                <div key={i} className="flex items-center gap-3 text-sm">
                  <span className="w-32 shrink-0 text-[var(--text-dim)]">
                    {seg.startAt ? new Date(seg.startAt).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" }) : ""}
                  </span>
                  <span className="truncate">{seg.title || "Stream"}</span>
                </div>
              ))}
            </div>
          </div>
        ) : null}
      </div>
      {!settings.chatCollapsed && (
        <>
          <div
            onMouseDown={() => { dragging.current = true; document.body.style.cursor = "col-resize"; }}
            className="w-1 shrink-0 cursor-col-resize bg-[var(--border)] hover:bg-[var(--accent)]"
          />
          <div style={{ width: chatWidth }} className="shrink-0">
            <ChatPanel
              channelLogin={channel.login}
              channelDisplayName={channel.displayName}
              channelId={channel.id}
            />
          </div>
        </>
      )}
    </div>
  );
}
