import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useParams } from "react-router-dom";
import SortMenu from "../components/common/SortMenu";
import StreamCard from "../components/common/StreamCard";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
import { loadFollowedChannels } from "../lib/followed";
import { useAuth } from "../store/auth";
import { useSettings } from "../store/settings";
import type { CategorySort, FollowedChannel, GameCard, Stream } from "../types";
const SORT_OPTIONS: { key: CategorySort; label: string }[] = [
  { key: "viewers-desc", label: "Viewers — high to low" },
  { key: "followed-first", label: "Followed first" },
];
function normalizeSort(value: unknown): CategorySort {
  return SORT_OPTIONS.some((o) => o.key === value) ? (value as CategorySort) : "viewers-desc";
}
export default function GamePage() {
  const { name } = useParams<{ name: string }>();
  const loggedIn = useAuth((s) => s.session?.loggedIn);
  const settings = useSettings((s) => s.settings);
  const updateSettings = useSettings((s) => s.update);
  const [meta, setMeta] = useState<GameCard | null>(null);
  const [items, setItems] = useState<Stream[]>([]);
  const [followed, setFollowed] = useState<FollowedChannel[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pageError, setPageError] = useState<string | null>(null);
  const sentinelRef = useRef<HTMLDivElement | null>(null);
  const loadingRef = useRef(false);
  const cursorRef = useRef<string | null>(null);
  const doneRef = useRef(false);
  const load = useCallback(async (gameName: string, cursor: string | null, replace: boolean) => {
    if (loadingRef.current) return;
    loadingRef.current = true;
    if (replace) {
      setLoading(true);
      setError(null);
      doneRef.current = false;
    } else {
      setPageError(null);
    }
    try {
      const res = await ipc.fetchGameStreams(gameName, 24, cursor);
      setMeta((prev) => (prev ?? res.game));
      setItems((prev) => (replace ? res.items : [...prev, ...res.items]));
      setCursor(res.cursor ?? null);
      cursorRef.current = res.cursor ?? null;
      if (!res.cursor) doneRef.current = true;
    } catch (e) {
      const msg = String(e);
      if (replace) setError(msg);
      else {
        setPageError(msg);
        if (/integrity/i.test(msg)) doneRef.current = true;
      }
    } finally {
      loadingRef.current = false;
      setLoading(false);
    }
  }, []);
  useEffect(() => {
    if (name) load(decodeURIComponent(name), null, true);
  }, [name, load]);
  useEffect(() => {
    let cancelled = false;
    loadFollowedChannels(Boolean(loggedIn), settings.localFollows ?? [])
      .then((list) => {
        if (!cancelled) setFollowed(list);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [loggedIn, settings.localFollows]);
  useEffect(() => {
    const el = sentinelRef.current;
    if (!el || !name) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (
          entries.some((e) => e.isIntersecting) &&
          !loadingRef.current &&
          !doneRef.current &&
          cursorRef.current
        ) {
          load(decodeURIComponent(name), cursorRef.current, false);
        }
      },
      { rootMargin: "600px 0px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [name, load, cursor, items.length]);
  const sort = normalizeSort(settings.categorySort);
  const decodedName = name ? decodeURIComponent(name) : "";
  const gameLabel = meta?.name ?? decodedName;
  const sorted = useMemo(() => {
    const list = [...items];
    const followedLogins = new Set(followed.map((f) => f.login.toLowerCase()));
    if (sort === "followed-first") {
      const target = gameLabel.toLowerCase();
      list.push(
        ...followed
          .filter(
            (f) =>
              f.live &&
              f.stream &&
              (f.stream.game ?? "").toLowerCase() === target &&
              !list.some((s) => s.broadcasterLogin.toLowerCase() === f.login.toLowerCase()),
          )
          .map((f) => ({
            id: f.stream!.id,
            title: f.stream!.title,
            viewers: f.stream!.viewers,
            startedAt: f.stream!.startedAt,
            preview: f.stream!.preview,
            game: f.stream!.game,
            broadcasterLogin: f.login,
            broadcasterName: f.displayName,
            avatar: f.avatar,
          })),
      );
    }
    if (sort === "followed-first") {
      list.sort((a, b) => {
        const fa = followedLogins.has(a.broadcasterLogin.toLowerCase()) ? 1 : 0;
        const fb = followedLogins.has(b.broadcasterLogin.toLowerCase()) ? 1 : 0;
        return fb - fa || b.viewers - a.viewers;
      });
    } else {
      list.sort((a, b) => b.viewers - a.viewers);
    }
    return list;
  }, [items, sort, followed, gameLabel]);
  if (!name) return null;
  if (loading && items.length === 0) return <Spinner label="Loading streams…" />;
  if (error) return <ErrorBox message={error} onRetry={() => load(decodedName, null, true)} />;
  return (
    <div className="p-6">
      <div className="mb-5 flex items-center gap-4">
        {meta?.boxArt && (
          <img
            src={meta.boxArt.replace("{width}x{height}", "144x192")}
            className="h-24 w-18 rounded-md"
            alt=""
          />
        )}
        <div>
          <h2 className="text-xl font-bold">{gameLabel}</h2>
          {meta?.viewers != null && (
            <div className="text-sm text-[var(--text-dim)]">{meta.viewers.toLocaleString()} viewers</div>
          )}
        </div>
        <div className="ml-auto shrink-0">
          <SortMenu
            value={sort}
            options={SORT_OPTIONS}
            onChange={(key) => void updateSettings({ categorySort: key })}
            title="Sort streams"
          />
        </div>
      </div>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
        {sorted.map((s) => (
          <StreamCard
            key={s.id}
            login={s.broadcasterLogin}
            displayName={s.broadcasterName}
            title={s.title}
            viewers={s.viewers}
            game={s.game}
            preview={s.preview}
            avatar={s.avatar}
          />
        ))}
      </div>
      {loading && items.length > 0 && (
        <div className="mt-6 flex justify-center">
          <Spinner label="Loading more…" />
        </div>
      )}
      {pageError && (
        <div className="mt-6 flex flex-col items-center gap-2">
          {/integrity/i.test(pageError) ? (
            <div className="text-sm text-[var(--text-dim)]">
              {loggedIn
                ? "Couldn't load more streams — try again in a moment."
                : "Log in to browse more streams."}
            </div>
          ) : (
            <div className="text-sm text-[var(--danger)]">{pageError.replace(/^.*error:/, "")}</div>
          )}
          {cursor && (!/integrity/i.test(pageError) || loggedIn) && (
            <button
              onClick={() => load(decodedName, cursor, false)}
              className="rounded-md bg-[var(--accent)] px-4 py-2 text-sm font-semibold text-white hover:bg-[var(--accent-hover)]"
            >
              Retry
            </button>
          )}
        </div>
      )}
      <div ref={sentinelRef} className="h-1" />
    </div>
  );
}
