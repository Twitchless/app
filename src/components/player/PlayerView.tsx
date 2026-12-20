import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { useNavigate } from "react-router-dom";
import {
  Play, Pause, Volume2, VolumeX, Maximize, Minimize, SkipBack, SkipForward, Radio, Gauge, RectangleHorizontal, User,
} from "lucide-react";
import { usePlayer } from "../../store/player";
import { exitFullscreen, enterFullscreen, noteFullscreenChange } from "../../lib/fullscreen";
import type { PerfInfo } from "../../store/player";
import { useSettings } from "../../store/settings";
import { ipc } from "../../ipc";
import ViewerCard from "../chat/ViewerCard";
import { MentionText, mentionTarget } from "../common/MentionText";
import type { Clip, Video } from "../../types";
interface Props {
  login: string;
  live: boolean;
  title: string | null;
  streamTitle: string | null;
  game: string | null;
  viewers: number | null;
  startedAt: string | null;
  vod: Video | null;
  clip: Clip | null;
  onPlayRequested: () => void;
  onBackToLive: () => void;
}
function ViewerCount({ viewers, chatCount }: { viewers: number | null; chatCount: number | null }) {
  if (viewers === null) return null;
  return (
    <span className="inline-flex items-center gap-1.5 font-bold tabular-nums text-[var(--live)]">
      <User size={14} strokeWidth={2.5} />
      {viewers.toLocaleString()}
      {chatCount !== null && <span className="ml-0.5">({chatCount.toLocaleString()})</span>}
    </span>
  );
}
function fmtTime(s: number): string {
  if (!Number.isFinite(s) || s < 0) s = 0;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = Math.floor(s % 60);
  return h > 0
    ? `${h}:${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}`
    : `${m}:${String(sec).padStart(2, "0")}`;
}
function sliderVars(pct: number): CSSProperties {
  return { "--slider-pct": `${pct}%` } as unknown as CSSProperties;
}
function useUptime(startedAt: string | null): number | null {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!startedAt) return;
    const t = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(t);
  }, [startedAt]);
  if (!startedAt) return null;
  const start = new Date(startedAt).getTime();
  if (Number.isNaN(start)) return null;
  return Math.max(0, Math.floor((now - start) / 1000));
}
function PerfRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-6 py-0.5">
      <span className="text-[var(--text-dim)]">{label}</span>
      <span className="tabular-nums">{value}</span>
    </div>
  );
}
function PerfMenu({ active }: { active: boolean }) {
  const [open, setOpen] = useState(false);
  const perf = usePlayer((s) => s.perf);
  const fetchPerf = usePlayer((s) => s.fetchPerf);
  const closeTimer = useRef<number | null>(null);
  useEffect(() => {
    if (!open || !active) return;
    void fetchPerf();
    const t = window.setInterval(() => void fetchPerf(), 500);
    return () => window.clearInterval(t);
  }, [open, active, fetchPerf]);
  useEffect(() => {
    if (!active) setOpen(false);
  }, [active]);
  const enter = () => {
    if (closeTimer.current !== null) {
      window.clearTimeout(closeTimer.current);
      closeTimer.current = null;
    }
    setOpen(true);
  };
  const leave = () => {
    if (closeTimer.current !== null) window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => setOpen(false), 250);
  };
  if (!active) return null;
  const p: PerfInfo | null = perf;
  const res = p?.width && p?.height ? `${p.width}×${p.height}` : "—";
  const sourceFps = p?.sourceFps ?? null;
  const outputFps = p?.fps ?? sourceFps;
  const rateLimited = sourceFps != null && outputFps != null && Math.abs(sourceFps - outputFps) > 1;
  const fps =
    outputFps != null
      ? rateLimited
        ? `${Math.round(outputFps)} of ${Math.round(sourceFps as number)} fps`
        : `${Math.round(outputFps)} fps`
      : "—";
  const codec = p?.codec ? p.codec.toUpperCase() : "—";
  const delay = p?.delaySecs != null ? `${p.delaySecs.toFixed(1)}s` : "—";
  const bitrate = p?.videoBitrateKbps != null ? `${Math.round(p.videoBitrateKbps)} kbps` : "—";
  const dropped = p?.decoderDroppedFrames != null ? String(p.decoderDroppedFrames) : "—";
  return (
    <div className="relative" onMouseEnter={enter} onMouseLeave={leave}>
      <button
        className={`flex items-center gap-1 rounded px-1 py-1 text-xs ${open ? "text-[var(--text)]" : "text-[var(--text-dim)]"} hover:text-[var(--text)]`}
        onClick={() => setOpen((o) => !o)}
      >
        <Gauge size={14} />
        {res !== "—" ? res : "Perf"}
      </button>
      {open && (
        <div
          className="absolute left-0 top-full z-40 mt-1 w-64 rounded-md border border-[var(--border)] bg-[var(--bg-elev)] p-3 text-xs shadow-xl"
          onMouseEnter={enter}
          onMouseLeave={leave}
        >
          <div className="mb-1.5 font-semibold">Performance</div>
          <PerfRow label="Resolution" value={res} />
          <PerfRow label="Frame rate" value={fps} />
          <PerfRow label="Bitrate" value={bitrate} />
          <PerfRow label="Stream delay" value={delay} />
          <PerfRow label="Dropped frames" value={dropped} />
          <PerfRow label="Codec" value={codec} />
        </div>
      )}
    </div>
  );
}
export default function PlayerView({
  login, live, title, streamTitle, game, viewers, startedAt, vod, clip, onPlayRequested, onBackToLive,
}: Props) {
  const navigate = useNavigate();
  const play = usePlayer((s) => s.play);
  const stop = usePlayer((s) => s.stop);
  const togglePause = usePlayer((s) => s.togglePause);
  const setVolume = usePlayer((s) => s.setVolume);
  const seek = usePlayer((s) => s.seek);
  const syncBounds = usePlayer((s) => s.syncBounds);
  const clearError = usePlayer((s) => s.clearError);
  const initialized = usePlayer((s) => s.initialized);
  const activeChannel = usePlayer((s) => s.channel);
  const activeVodId = usePlayer((s) => s.vodId);
  const activeClipSlug = usePlayer((s) => s.clipSlug);
  const playClip = usePlayer((s) => s.playClip);
  const paused = usePlayer((s) => s.paused);
  const buffering = usePlayer((s) => s.buffering);
  const volume = usePlayer((s) => s.volume);
  const muted = usePlayer((s) => s.muted);
  const playerError = usePlayer((s) => s.error);
  const vodPosition = usePlayer((s) => s.vodPosition);
  const vodDuration = usePlayer((s) => s.vodDuration);
  const theatre = usePlayer((s) => s.theatre);
  const setTheatre = usePlayer((s) => s.setTheatre);
  const toggleMute = usePlayer((s) => s.toggleMute);
  const settings = useSettings((s) => s.settings);
  const containerRef = useRef<HTMLDivElement>(null);
  const [userCard, setUserCard] = useState<{ login: string; x: number; y: number } | null>(null);
  const uptimeSecs = useUptime(startedAt);
  const seekPct = vodDuration > 0 ? Math.min(100, Math.max(0, (vodPosition / vodDuration) * 100)) : 0;
  const volumePct = (muted ? 0 : volume) * 100;
  const [fullscreen, setFullscreen] = useState(false);
  const [chatCount, setChatCount] = useState<number | null>(null);
  const isLiveHere = !vod && !clip && activeChannel === login;
  const isVodHere = !!vod && activeVodId === vod.id;
  const isClipHere = !!clip && activeClipSlug === clip.slug;
  const playerActive = isLiveHere || isVodHere || isClipHere;
  useEffect(() => {
    setChatCount(null);
    if (!live) return;
    let active = true;
    const load = () => {
      ipc
        .fetchChatCount(login)
        .then((n) => {
          if (active) setChatCount(n);
        })
        .catch(() => {});
    };
    load();
    const t = window.setInterval(load, 60_000);
    return () => {
      active = false;
      window.clearInterval(t);
    };
  }, [login, live]);
  const syncBoundsStable = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    let top = rect.top;
    let height = rect.height;
    if (!document.fullscreenElement) {
      const main = el.closest("main");
      if (main) {
        const mr = main.getBoundingClientRect();
        const clippedTop = Math.max(top, mr.top);
        const clippedBottom = Math.min(top + height, mr.bottom);
        height = clippedBottom - clippedTop;
        top = clippedTop;
      }
    }
    syncBounds({
      x: rect.left + window.scrollX,
      y: top + window.scrollY,
      width: rect.width,
      height: Math.max(0, height),
    });
  }, [syncBounds]);
  useEffect(() => {
    syncBoundsStable();
    const ro = new ResizeObserver(syncBoundsStable);
    if (containerRef.current) ro.observe(containerRef.current);
    window.addEventListener("resize", syncBoundsStable);
    document.addEventListener("scroll", syncBoundsStable, { passive: true, capture: true });
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", syncBoundsStable);
      document.removeEventListener("scroll", syncBoundsStable, { capture: true } as EventListenerOptions);
    };
  }, [syncBoundsStable]);
  useEffect(() => {
    if (!login || !initialized) return;
    if (vod || clip) return;
    const p = usePlayer.getState();
    if (p.channel === login) return;
    if (live) {
      void p.play(login, settings.defaultQuality);
    } else if (p.channel) {
      void p.stop();
    }
  }, [login, live, vod, clip, settings.defaultQuality, initialized]);
  useEffect(() => {
    return () => {
      const p = usePlayer.getState();
      if (p.channel || p.vodId || p.clipSlug) void p.stop();
    };
  }, []);
  useEffect(() => {
    const onChange = () => {
      const active = !!document.fullscreenElement;
      setFullscreen(active);
      noteFullscreenChange(active);
    };
    document.addEventListener("fullscreenchange", onChange);
    return () => document.removeEventListener("fullscreenchange", onChange);
  }, []);
  const toggleFullscreen = () => {
    void (async () => {
      if (document.fullscreenElement) await exitFullscreen();
      else await enterFullscreen();
    })();
  };
  const retry = () => {
    clearError();
    if (clip) void playClip(clip.slug);
    else if (vod) void usePlayer.getState().playVod(vod.id, settings.defaultQuality);
    else void play(login, settings.defaultQuality);
  };
  return (
    <div className="relative" data-player-root>
      <div
        ref={containerRef}
        className="relative aspect-video w-full bg-black"
        onClick={() => playerActive && togglePause()}
      >
        {!playerActive && (
          <button
            onClick={() => { onPlayRequested(); }}
            className="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-gradient-to-b from-[#1f1f23] to-black text-white"
          >
            {live ? (
              <>
                <div className="flex h-16 w-16 items-center justify-center rounded-full bg-[var(--accent)] hover:bg-[var(--accent-hover)]">
                  <Play size={28} className="ml-1" />
                </div>
                <div className="text-sm font-semibold">Watch {title}</div>
                {viewers !== null && (
                  <div className="text-xs text-white/70">
                    <ViewerCount viewers={viewers} chatCount={chatCount} />
                  </div>
                )}
              </>
            ) : (
              <>
                <div className="text-3xl opacity-40">😴</div>
                <div className="text-sm font-semibold text-white/80">{title} is offline</div>
                <div className="text-xs text-white/50">Pick a VOD or clip below to watch, or come back later.</div>
              </>
            )}
          </button>
        )}
        {playerActive && buffering && (
          <div className="absolute inset-0 z-20 flex items-center justify-center bg-black/50">
            <div className="spinner h-10 w-10" />
          </div>
        )}
        {playerError && (
          <div className="absolute inset-0 z-30 flex flex-col items-center justify-center gap-2 bg-black/80 p-6 text-center text-white">
            <div className="text-sm font-semibold text-[var(--danger)]">Playback error</div>
            <div className="max-w-md text-xs opacity-80">{playerError}</div>
            <button
              onClick={retry}
              className="mt-2 rounded bg-[var(--accent)] px-3 py-1.5 text-xs font-semibold"
            >
              Retry
            </button>
          </div>
        )}
      </div>
      {playerActive && (
        <div className="flex flex-wrap items-center gap-2 border-b border-[var(--border)] bg-[var(--bg-elev)] px-3 py-2 text-[var(--text)]">
          <button onClick={() => togglePause()} className="p-1.5 hover:opacity-80" title="Play/Pause">
            {paused ? <Play size={18} /> : <Pause size={18} />}
          </button>
          {isLiveHere ? (
            <div className="flex items-center gap-2 text-xs">
              <span className="h-2 w-2 animate-pulse rounded-full bg-[var(--live)]" /> LIVE
              {viewers !== null && <ViewerCount viewers={viewers} chatCount={chatCount} />}
              {uptimeSecs !== null && (
                <span
                  className="tabular-nums opacity-70"
                  title={`Live for ${fmtTime(uptimeSecs)} (started ${new Date(startedAt as string).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })})`}
                >
                  · {fmtTime(uptimeSecs)}
                </span>
              )}
            </div>
          ) : (
            <div className="flex min-w-0 flex-1 items-center gap-2 text-xs">
              <button onClick={() => seek(vodPosition - 10)} className="p-1 hover:opacity-80" title="Back 10s">
                <SkipBack size={14} />
              </button>
              <input
                type="range"
                min={0}
                max={Math.max(1, vodDuration)}
                value={Math.min(vodPosition, Math.max(1, vodDuration))}
                onChange={(e) => seek(Number(e.target.value))}
                className="range-slider min-w-0 flex-1"
                style={sliderVars(seekPct)}
                title="Seek"
              />
              <button onClick={() => seek(vodPosition + 10)} className="p-1 hover:opacity-80" title="Forward 10s">
                <SkipForward size={14} />
              </button>
              <span className="shrink-0 tabular-nums opacity-80">
                {fmtTime(vodPosition)} / {fmtTime(vodDuration)}
              </span>
            </div>
          )}
          {isLiveHere && <div className="flex-1" />}
          <PerfMenu active={playerActive} />
          {(isVodHere || isClipHere) && live && (
            <button
              onClick={onBackToLive}
              className="flex items-center gap-1.5 rounded border border-[var(--border)] px-2 py-1 text-xs text-[var(--text-dim)] hover:text-[var(--text)] hover:border-[var(--accent)]"
              title="Return to the live stream"
            >
              <Radio size={13} className="text-[var(--live)]" /> Go to LIVE
            </button>
          )}
          <button
            onClick={() => { void toggleMute(); }}
            className="p-1.5 hover:opacity-80"
            title={muted ? "Unmute" : "Mute"}
          >
            {muted ? <VolumeX size={18} /> : <Volume2 size={18} />}
          </button>
          <input
            type="range" min={0} max={1} step={0.01}
            value={muted ? 0 : volume}
            onChange={(e) => setVolume(Number(e.target.value))}
            className="range-slider w-24 shrink-0"
            style={sliderVars(volumePct)}
            title="Volume"
          />
          <button
            onClick={() => setTheatre(!theatre)}
            className={`p-1.5 hover:opacity-80 ${theatre ? "text-[var(--accent)]" : ""}`}
            title={theatre ? "Exit theatre mode" : "Theatre mode"}
          >
            <RectangleHorizontal size={18} />
          </button>
          <button
            onClick={toggleFullscreen}
            className="p-1.5 hover:opacity-80"
            title={fullscreen ? "Exit fullscreen" : "Fullscreen"}
          >
            {fullscreen ? <Minimize size={18} /> : <Maximize size={18} />}
          </button>
          <button
            onClick={() => { void stop(); }}
            className="ml-1 rounded border border-[var(--border)] px-2 py-1 text-xs text-[var(--text-dim)] hover:text-[var(--text)]"
            title="Stop playback"
          >
            Stop
          </button>
        </div>
      )}
      <div className="flex items-start justify-between gap-4 bg-[var(--bg-elev)] p-4">
        <div
          className="min-w-0"
          onClick={(e) => {
            const l = mentionTarget(e);
            if (!l) return;
            e.preventDefault();
            e.stopPropagation();
            setUserCard({ login: l, x: e.clientX, y: e.clientY });
          }}
        >
          {clip ? (
            <>
              <h1 className="truncate text-lg font-bold">CLIP: <MentionText text={clip.title} /></h1>
              <p className="truncate text-sm text-[var(--text-dim)]">{title}</p>
            </>
          ) : vod ? (
            <>
              <h1 className="truncate text-lg font-bold">VOD: <MentionText text={vod.title} /></h1>
              <p className="truncate text-sm text-[var(--text-dim)]">{title}</p>
            </>
          ) : (
            <p className="truncate text-sm text-[var(--text)]"><MentionText text={streamTitle ?? ""} /></p>
          )}
        </div>
        {game && (
          <button
            onClick={() => navigate(`/game/${encodeURIComponent(game)}`)}
            className="shrink-0 rounded bg-[var(--bg-hover)] px-2 py-1 text-xs hover:bg-[var(--accent)] hover:text-white"
            title={`Browse ${game}`}
          >
            {game}
          </button>
        )}
      </div>
      {settings.chatCollapsed && <div className="h-2" />}
      {userCard && (
        <ViewerCard
          login={userCard.login}
          anchor={{ x: userCard.x, y: userCard.y }}
          preferDown
          onClose={() => setUserCard(null)}
        />
      )}
    </div>
  );
}
