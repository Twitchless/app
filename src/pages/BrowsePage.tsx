import { useCallback, useEffect, useRef, useState } from "react";
import GameCardItem from "../components/common/GameCardItem";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
import { useAuth } from "../store/auth";
import type { GameCard } from "../types";
export default function BrowsePage() {
  const loggedIn = useAuth((s) => s.session?.loggedIn);
  const [items, setItems] = useState<GameCard[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pageError, setPageError] = useState<string | null>(null);
  const sentinelRef = useRef<HTMLDivElement | null>(null);
  const loadingRef = useRef(false);
  const cursorRef = useRef<string | null>(null);
  const doneRef = useRef(false);
  const load = useCallback(async (cursor: string | null, replace: boolean) => {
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
      const res = await ipc.fetchTopGames(cursor ? 30 : 100, cursor);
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
    load(null, true);
  }, [load]);
  useEffect(() => {
    const el = sentinelRef.current;
    if (!el) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (
          entries.some((e) => e.isIntersecting) &&
          !loadingRef.current &&
          !doneRef.current &&
          cursorRef.current
        ) {
          load(cursorRef.current, false);
        }
      },
      { rootMargin: "600px 0px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [load, cursor, items.length]);
  return (
    <div className="p-6">
      <h2 className="mb-4 text-lg font-bold">Browse categories</h2>
      {items.length === 0 && loading && <Spinner label="Loading categories…" />}
      {error && <ErrorBox message={error} onRetry={() => load(null, true)} />}
      <div className="grid grid-cols-3 gap-4 sm:grid-cols-4 lg:grid-cols-6">
        {items.map((g) => (
          <GameCardItem key={g.id} id={g.id} name={g.name} viewers={g.viewers} boxArt={g.boxArt} />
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
                ? "Couldn't load more categories — try again in a moment."
                : "Log in to browse more categories."}
            </div>
          ) : (
            <div className="text-sm text-[var(--danger)]">{pageError.replace(/^.*error:/, "")}</div>
          )}
          {cursor && (!/integrity/i.test(pageError) || loggedIn) && (
            <button
              onClick={() => load(cursor, false)}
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
