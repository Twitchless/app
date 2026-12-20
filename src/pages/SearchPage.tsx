import { useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import StreamCard from "../components/common/StreamCard";
import GameCardItem from "../components/common/GameCardItem";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
import type { SearchResult } from "../types";
export default function SearchPage() {
  const [params] = useSearchParams();
  const q = params.get("q") ?? "";
  const [result, setResult] = useState<SearchResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!q) return;
    let cancelled = false;
    (async () => {
      setLoading(true);
      setError(null);
      setResult(null);
      try {
        const data = await ipc.searchTwitch(q);
        if (!cancelled) setResult(data);
      } catch (e) {
        if (!cancelled) setError(String(e));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [q, attempt]);
  if (!q) return <div className="p-10 text-center text-[var(--text-dim)]">Type something in the search bar above.</div>;
  if (loading || (!result && !error)) return <Spinner label={`Searching "${q}"…`} />;
  if (error) return <ErrorBox message={error} onRetry={() => setAttempt((n) => n + 1)} />;
  return (
    <div className="space-y-8 p-6">
      <section>
        <h2 className="mb-3 text-lg font-bold">Channels</h2>
        {(result?.channels.length ?? 0) === 0 ? (
          <div className="text-sm text-[var(--text-dim)]">No channels found.</div>
        ) : (
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {result!.channels.map((c) => (
              <div
                key={c.id}
                className="group cursor-pointer rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-3 hover:border-[var(--accent)]"
                onClick={() => (window.location.hash = `#/channel/${c.login}`)}
                data-login={c.login}
              >
                <div className="flex items-center gap-3">
                  {c.avatar ? (
                    <img src={c.avatar} className="h-12 w-12 rounded-full" alt="" />
                  ) : (
                    <div className="h-12 w-12 shrink-0 rounded-full bg-[var(--bg-hover)]" />
                  )}
                  <div className="min-w-0">
                    <div className="truncate font-semibold">{c.displayName}</div>
                    {c.live ? (
                      <div className="text-sm text-[var(--live)]">
                        Live{c.viewers != null ? ` · ${c.viewers.toLocaleString()} viewers` : ""}
                      </div>
                    ) : (
                      <div className="text-sm text-[var(--text-dim)]">Offline</div>
                    )}
                  </div>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
      <section>
        <h2 className="mb-3 text-lg font-bold">Categories</h2>
        {(result?.games.length ?? 0) === 0 ? (
          <div className="text-sm text-[var(--text-dim)]">No categories found.</div>
        ) : (
          <div className="grid grid-cols-3 gap-4 sm:grid-cols-4 lg:grid-cols-6">
            {result!.games.map((g) => (
              <GameCardItem key={g.id} id={g.id} name={g.name} boxArt={g.boxArt} />
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
