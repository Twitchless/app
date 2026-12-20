import { NavLink } from "react-router-dom";
import { Home, Heart, Compass, Settings } from "lucide-react";
import { useEffect } from "react";
import { useAuth } from "../../store/auth";
import { ipc } from "../../ipc";
import { loadFollowed } from "../../lib/followed";
import { create } from "zustand";
import { useNavHistory } from "../../store/navHistory";
import HistoryPanel from "./HistoryPanel";
interface SidebarState {
  liveFollows: { login: string; displayName: string; avatar: string | null; viewers?: number; game?: string | null }[];
  failures: number;
  lastError: string | null;
  refresh: () => Promise<void>;
}
export const useSidebar = create<SidebarState>((set) => ({
  liveFollows: [],
  failures: 0,
  lastError: null,
  refresh: async () => {
    const session = useAuth.getState().session;
    if (!session?.loggedIn) {
      set({ liveFollows: [], failures: 0, lastError: null });
      return;
    }
    try {
      const res = await loadFollowed(100);
      const live = res.items
        .filter((f) => f.live)
        .map((f) => ({
          login: f.login,
          displayName: f.displayName,
          avatar: f.avatar,
          viewers: f.stream?.viewers,
          game: f.stream?.game ?? null,
        }))
        .sort((a, b) => (b.viewers ?? 0) - (a.viewers ?? 0));
      set({ liveFollows: live, failures: 0, lastError: null });
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      set((s) => ({ failures: s.failures + 1, lastError: message }));
      void ipc.logFrontendError("sidebar live channels refresh failed", message);
    }
  },
}));
function retryDelay(failures: number) {
  return Math.min(15_000 * 2 ** Math.min(failures - 1, 2), 60_000);
}
const nav = [
  { to: "/", icon: Home, label: "Home" },
  { to: "/following", icon: Heart, label: "Following" },
  { to: "/browse", icon: Compass, label: "Browse" },
  { to: "/settings", icon: Settings, label: "Settings" },
];
export default function Sidebar() {
  const { liveFollows, failures, lastError, refresh } = useSidebar();
  const loggedIn = useAuth((s) => s.session?.loggedIn);
  const historyOpen = useNavHistory((s) => s.panelOpen);
  useEffect(() => {
    if (!loggedIn) return;
    let cancelled = false;
    let timer: number | undefined;
    let running = false;
    const run = async () => {
      if (running) return;
      running = true;
      window.clearTimeout(timer);
      try {
        await refresh();
      } finally {
        running = false;
      }
      if (cancelled) return;
      const fails = useSidebar.getState().failures;
      timer = window.setTimeout(run, fails > 0 ? retryDelay(fails) : 60_000);
    };
    void run();
    const kick = () => {
      if (document.visibilityState === "visible") void run();
    };
    document.addEventListener("visibilitychange", kick);
    window.addEventListener("focus", kick);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", kick);
      window.removeEventListener("focus", kick);
    };
  }, [loggedIn, refresh]);
  return (
    <aside
      className={`flex shrink-0 flex-col gap-1 border-r border-[var(--border)] bg-[var(--bg-elev)] py-3 ${        historyOpen
          ? "w-72 max-w-[45vw] items-stretch px-2"
          : "w-14 items-center md:w-52 md:items-stretch md:px-2"}`}
    >
      {nav.map(({ to, icon: Icon, label }) => (
        <NavLink
          key={to}
          to={to}
          className={({ isActive }) =>
            `flex items-center gap-3 rounded-md px-2 py-2 text-sm ${              historyOpen ? "justify-start" : "justify-center md:justify-start"} ${              isActive
                ? "bg-[var(--bg-hover)] text-[var(--accent)] font-semibold"
                : "text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"}`
          }
          title={label}
        >
          <Icon size={20} />
          <span className={historyOpen ? "inline" : "hidden md:inline"}>{label}</span>
        </NavLink>
      ))}
      {historyOpen && <HistoryPanel />}
      {!historyOpen && (liveFollows.length > 0 || failures > 0) && (
        <>
          <div className="mt-4 hidden px-2 text-[11px] font-semibold uppercase tracking-wide text-[var(--text-dim)] md:block">
            Live channels
          </div>
          {liveFollows.length === 0 ? (
            <div
              className="hidden px-2 py-1 text-[11px] leading-tight text-[var(--text-dim)] md:block"
              title={lastError ?? undefined}
            >
              Couldn&apos;t load live channels — retrying…
            </div>
          ) : (
            <div className="hidden min-h-0 flex-1 flex-col gap-1 overflow-y-auto md:flex">
              {liveFollows.slice(0, 25).map((f) => (
                <NavLink
                  key={f.login}
                  to={`/channel/${f.login}`}
                  onAuxClick={(e) => {
                    if (e.button !== 1) return;
                    e.preventDefault();
                    void ipc.openNewInstance(`/channel/${encodeURIComponent(f.login)}`).catch(() => {});
                  }}
                  onMouseDown={(e) => {
                    if (e.button === 1) e.preventDefault();
                  }}
                  className="flex items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-[var(--bg-hover)]"
                >
                  <img src={f.avatar ?? ""} className="h-7 w-7 shrink-0 rounded-full" loading="lazy" alt="" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate">{f.displayName}</span>
                    {f.game && (
                      <span className="block truncate text-[11px] leading-tight text-[var(--text-dim)]">{f.game}</span>
                    )}
                  </span>
                  {typeof f.viewers === "number" && (
                    <span className="shrink-0 text-[11px] tabular-nums text-[var(--text-dim)]">
                      {f.viewers >= 1000 ? `${(f.viewers / 1000).toFixed(f.viewers >= 10000 ? 0 : 1).replace(".0", "")}K` : f.viewers}
                    </span>
                  )}
                  <span className="h-2 w-2 shrink-0 rounded-full bg-[var(--live)]" />
                </NavLink>
              ))}
            </div>
          )}
        </>
      )}
    </aside>
  );
}
