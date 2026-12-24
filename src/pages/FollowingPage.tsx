import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import SortMenu from "../components/common/SortMenu";
import StreamCard from "../components/common/StreamCard";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { loadFollowedChannels } from "../lib/followed";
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
        const merged = await loadFollowedChannels(Boolean(session?.loggedIn), settings.localFollows ?? []);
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
          <SortMenu value={sort} options={SORT_OPTIONS} onChange={(key) => void updateSettings({ followingSort: key })} title="Sort channels" />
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
