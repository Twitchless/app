import { useEffect, useState } from "react";
import StreamCard from "../components/common/StreamCard";
import GameCardItem from "../components/common/GameCardItem";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
import { loadFollowed } from "../lib/followed";
import { useAuth } from "../store/auth";
import type { GameCard, Stream } from "../types";

export default function HomePage() {
  const session = useAuth((s) => s.session);
  const checked = useAuth((s) => s.checked);
  const loggedIn = Boolean(session?.loggedIn);
  const [live, setLive] = useState<Stream[]>([]);
  const [topGames, setTopGames] = useState<GameCard[]>([]);
  const [streamsLoading, setStreamsLoading] = useState(true);
  const [gamesLoading, setGamesLoading] = useState(true);
  const [showingFollows, setShowingFollows] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!checked) return;
    let cancelled = false;
    setStreamsLoading(true);
    setGamesLoading(true);
    setError(null);
    void (async () => {
      let streams: Stream[] = [];
      let fromFollows = false;
      if (loggedIn) {
        try {
          const followed = await loadFollowed(100);
          streams = followed.items.filter((f) => f.live && f.stream).map((f) => f.stream!);
          fromFollows = streams.length > 0;
        } catch {
        }
      }
      if (streams.length === 0) {
        try {
          const top = await ipc.fetchStreams(24);
          streams = top.items;
        } catch (e) {
          if (!cancelled) setError(String(e));
        }
      }
      if (!cancelled) {
        setLive(streams);
        setShowingFollows(fromFollows);
        setStreamsLoading(false);
      }
    })();
    void (async () => {
      try {
        const games = await ipc.fetchTopGames(12);
        if (!cancelled) setTopGames(games.items);
      } catch {
      } finally {
        if (!cancelled) setGamesLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [checked, loggedIn]);

  if (!checked || (streamsLoading && live.length === 0)) return <Spinner label="Loading home…" />;
  if (error && live.length === 0) {
    return <ErrorBox message={error} onRetry={() => window.location.reload()} />;
  }
  return (
    <div className="space-y-8 p-6">
      <section>
        <h2 className="mb-3 text-lg font-bold">
          {showingFollows ? "Live channels you follow" : "Popular live channels"}
        </h2>
        {live.length === 0 ? (
          <div className="rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-6 text-sm text-[var(--text-dim)]">
            No live channels right now. Check out Browse for categories.
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {live.slice(0, 12).map((s) => (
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
        )}
      </section>
      <section>
        <h2 className="mb-3 text-lg font-bold">Top categories</h2>
        {gamesLoading && topGames.length === 0 ? (
          <div className="text-xs text-[var(--text-dim)]">Loading categories…</div>
        ) : topGames.length === 0 ? (
          <div className="text-xs text-[var(--text-dim)]">Categories are unavailable right now.</div>
        ) : (
          <div className="grid grid-cols-3 gap-4 sm:grid-cols-4 lg:grid-cols-6">
            {topGames.map((g) => (
              <GameCardItem key={g.id} id={g.id} name={g.name} viewers={g.viewers} boxArt={g.boxArt} />
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
