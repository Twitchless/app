import { useEffect } from "react";
import { Routes, Route, useLocation, useNavigate } from "react-router-dom";
import TitleBar from "./components/layout/TitleBar";
import Sidebar from "./components/layout/Sidebar";
import TopBar from "./components/layout/TopBar";
import ErrorBoundary from "./components/common/ErrorBoundary";
import HomePage from "./pages/HomePage";
import FollowingPage from "./pages/FollowingPage";
import BrowsePage from "./pages/BrowsePage";
import SearchPage from "./pages/SearchPage";
import ChannelPage from "./pages/ChannelPage";
import ClipRedirect from "./pages/ClipRedirect";
import GamePage from "./pages/GamePage";
import SettingsPage from "./pages/SettingsPage";
import LoginPage from "./pages/LoginPage";
import { ipc } from "./ipc";
import { usePlayer } from "./store/player";
import { useAuth } from "./store/auth";
import { useNavHistory } from "./store/navHistory";
import { initRaidEvents } from "./store/raids";
import { useGlobalShortcuts } from "./hooks/useGlobalShortcuts";
export default function App() {
  const location = useLocation();
  useGlobalShortcuts(location.pathname);
  const navigate = useNavigate();
  const needsReconnect = useAuth((s) => Boolean(s.session?.loggedIn && s.session.needsReconnect));
  const initPlayer = usePlayer((s) => s.init);
  const theatre = usePlayer((s) => s.theatre);
  const isChannelRoute = /^\/channel\/[^/]+$/.test(location.pathname);
  const inTheatre = theatre && isChannelRoute;
  useEffect(() => {
    void initPlayer();
  }, [initPlayer]);
  useEffect(() => {
    void ipc.startupRoute().then((route) => {
      if (route) navigate(route, { replace: true });
    }).catch(() => {});
  }, [navigate]);
  useEffect(() => {
    void initRaidEvents();
  }, []);
  useEffect(() => {
    const p = usePlayer.getState();
    if (isChannelRoute) {
      void p.showSurface();
    } else {
      void p.hideSurface();
      void ipc.raidWatch(null).catch(() => {});
    }
  }, [isChannelRoute]);
  useEffect(() => {
    if (inTheatre) useNavHistory.getState().setPanelOpen(false);
  }, [inTheatre]);
  return (
    <ErrorBoundary scope="shell">
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg)] text-[var(--text)]">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        {!inTheatre && <Sidebar />}
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar />
          {needsReconnect && (
            <div className="flex shrink-0 flex-wrap items-center justify-center gap-x-3 gap-y-1 border-b border-[var(--border)] bg-[var(--danger)]/10 px-4 py-2 text-sm">
              <span>Your Twitch session expired, so follows and chat can&apos;t sign in.</span>
              <button
                onClick={() => navigate("/login")}
                className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-semibold text-white hover:bg-[var(--accent-hover)]"
              >
                Sign in again
              </button>
            </div>
          )}
          <main className="min-h-0 flex-1 overflow-y-auto">
            <ErrorBoundary key={location.pathname}>
            <Routes>
              <Route path="/" element={<HomePage />} />
              <Route path="/following" element={<FollowingPage />} />
              <Route path="/browse" element={<BrowsePage />} />
              <Route path="/search" element={<SearchPage />} />
              <Route path="/channel/:login" element={<ChannelPage />} />
              <Route path="/clip/:slug" element={<ClipRedirect />} />
              <Route path="/game/:name" element={<GamePage />} />
              <Route path="/settings" element={<SettingsPage />} />
              <Route path="/login" element={<LoginPage />} />
            </Routes>
            </ErrorBoundary>
          </main>
        </div>
      </div>
    </div>
    </ErrorBoundary>
  );
}
