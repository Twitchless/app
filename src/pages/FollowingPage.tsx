import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { ArrowUpDown, Check, ChevronDown } from "lucide-react";
import StreamCard from "../components/common/StreamCard";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
import { useAuth } from "../store/auth";
import { useSettings } from "../store/settings";
import type { FollowedChannel, FollowingSort } from "../types";
const DEFAULT_SORT: FollowingSort = "viewers-desc";
const SORT_OPTIONS: { key: FollowingSort; label: string }[] = [
  { key: "viewers-desc", label: "Viewers — high to low" },
  { key: "viewers-asc", label: "Viewers — low to high" },
  { key: "followed-desc", label: "Newest follows first" },
  { key: "followed-asc", label: "Oldest follows first" },
];
export function normalizeSort(value: unknown): FollowingSort {
  return SORT_OPTIONS.some((o) => o.key === value) ? (value as FollowingSort) : DEFAULT_SORT;
}
export function sortChannels(items: FollowedChannel[], key: FollowingSort): FollowedChannel[] {
  const sorted = [...items];
  if (key === "viewers-desc") {
    return sorted.sort((a, b) => (b.stream?.viewers ?? 0) - (a.stream?.viewers ?? 0));
  }
  if (key === "viewers-asc") {
    return sorted.sort((a, b) => (a.stream?.viewers ?? 0) - (b.stream?.viewers ?? 0));
  }
  const dir = key === "followed-desc" ? -1 : 1;
  return sorted.sort((a, b) => {
    const x = a.followedAt ?? "";
    const y = b.followedAt ?? "";
    if (!x && !y) return 0;
    if (!x) return 1;
    if (!y) return -1;
    return dir * x.localeCompare(y);
  });
}
function SortMenu({ value, onChange }: { value: FollowingSort; onChange: (key: FollowingSort) => void }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);
  const current = SORT_OPTIONS.find((o) => o.key === value) ?? SORT_OPTIONS[0];
  return (
    <div className="relative" ref={ref}>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="menu"
        aria-expanded={open}
        title="Sort channels"
        className="flex items-center gap-1.5 rounded-md border border-[var(--border)] px-2 py-1 text-xs font-normal normal-case tracking-normal text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"
      >
        <ArrowUpDown size={12} />
        {current.label}
        <ChevronDown size={12} className={`transition-transform ${open ? "rotate-180" : ""}`} />
      </button>
      {open && (
        <div
          role="menu"
          className="absolute right-0 z-20 mt-1 w-56 overflow-hidden rounded-md border border-[var(--border)] bg-[var(--bg-elev)] py-1 shadow-lg"
        >
          {SORT_OPTIONS.map((o) => (
            <button
              key={o.key}
              role="menuitemradio"
              aria-checked={o.key === value}
              onClick={() => {
                onChange(o.key);
                setOpen(false);
              }}
              className={`flex w-full items-center gap-2 px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] ${                o.key === value ? "font-semibold text-[var(--accent)]" : ""}`}
            >
              <Check size={12} className={o.key === value ? "" : "opacity-0"} />
              {o.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
export default function FollowingPage() {
  const navigate = useNavigate();
  const session = useAuth((s) => s.session);
  const settings = useSettings((s) => s.settings);
  const updateSettings = useSettings((s) => s.update);
  const [items, setItems] = useState<FollowedChannel[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const sort = normalizeSort(settings.followingSort);
  const reload = { current: 0 };
  useEffect(() => {
    (async () => {
      try {
        const favs = settings.localFollows ?? [];
        const twitchRes = session?.loggedIn
          ? await ipc.fetchFollowed(null, 100).catch(() => ({ items: [] as FollowedChannel[] }))
          : { items: [] as FollowedChannel[] };
        const merged: FollowedChannel[] = [...twitchRes.items];
        const have = new Set(merged.map((m) => m.login.toLowerCase()));
        const missing = favs.filter((l) => !have.has(l.toLowerCase()));
        if (missing.length > 0) {
          const infos = await Promise.all(
            missing.map((l) =>
              ipc
                .fetchChannel(l)
                .then((c) => ({
                  id: c.id,
                  login: c.login,
                  displayName: c.displayName,
                  avatar: c.avatar,
                  followedAt: null,
                  live: !!c.live,
                  stream: c.stream ?? null,
                }))
                .catch(() => null),
            ),
          );
          merged.push(...(infos.filter(Boolean) as FollowedChannel[]));
        }
        setItems(merged);
      } catch (e) {
        setError(String(e));
        setItems([]);
      }
    })();
  }, [session?.loggedIn, settings.localFollows]);
  if (items === null) return <Spinner label="Loading followed channels…" />;
  if (error) return <ErrorBox message={error} onRetry={() => setItems(null)} />;
  const live = sortChannels(items.filter((i) => i.live), sort);
  const offline = sortChannels(items.filter((i) => !i.live), sort);
  return (
    <div className="space-y-8 p-6">
      <h2 className="text-lg font-bold">Following ({items.length})</h2>
      <section>
        <div className="mb-3 flex items-center justify-between gap-3">
          <h3 className="text-sm font-semibold uppercase tracking-wide text-[var(--text-dim)]">Live now</h3>
          <SortMenu value={sort} onChange={(key) => void updateSettings({ followingSort: key })} />
        </div>
        {live.length === 0 ? (
          <div className="text-sm text-[var(--text-dim)]">Nobody is live right now.</div>
        ) : (
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {live.map((f) =>
              f.stream ? (
                <StreamCard
                  key={f.id}
                  login={f.login}
                  displayName={f.displayName}
                  title={f.stream.title}
                  viewers={f.stream.viewers}
                  game={f.stream.game}
                  preview={f.stream.preview}
                  avatar={f.avatar}
                />
              ) : null,
            )}
          </div>
        )}
      </section>
      {offline.length > 0 && (
        <section>
          <h3 className="mb-3 text-sm font-semibold uppercase tracking-wide text-[var(--text-dim)]">Offline</h3>
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
            {offline.map((f) => (
              <div
                key={f.id}
                onClick={() => navigate(`/channel/${f.login}`)}
                title={`Open ${f.displayName}'s channel`}
                className="flex cursor-pointer items-center gap-3 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-3 hover:border-[var(--accent)]"
              >
                <img src={f.avatar ?? ""} className="h-10 w-10 rounded-full grayscale" loading="lazy" alt="" />
                <div className="min-w-0">
                  <div className="truncate text-sm font-semibold">{f.displayName}</div>
                  <div className="text-xs text-[var(--text-dim)]">Offline</div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
