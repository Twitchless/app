import React from "react";
import ReactDOM from "react-dom/client";
import { HashRouter } from "react-router-dom";
import App from "./App";
import ErrorBoundary from "./components/common/ErrorBoundary";
import Splash from "./components/common/Splash";
import "./styles.css";
import { useSettings } from "./store/settings";
import { useAuth } from "./store/auth";
import { useChat } from "./store/chat";
const SPLASH_MIN_MS = 650;
const SPLASH_FADE_MS = 380;
function Bootstrap() {
  const loadSettings = useSettings((s) => s.load);
  const checkAuth = useAuth((s) => s.check);
  const chatConnect = useChat((s) => s.connect);
  const loaded = useSettings((s) => s.loaded);
  const [ready, setReady] = React.useState(false);
  const [fading, setFading] = React.useState(false);
  const [splashGone, setSplashGone] = React.useState(false);
  React.useEffect(() => {
    (async () => {
      const started = Date.now();
      await checkAuth();
      await loadSettings();
      chatConnect().catch(() => {});
      const elapsed = Date.now() - started;
      if (elapsed < SPLASH_MIN_MS) {
        await new Promise((r) => setTimeout(r, SPLASH_MIN_MS - elapsed));
      }
      setReady(true);
    })();
  }, []);
  React.useEffect(() => {
    if (!ready) return;
    setFading(true);
    const t = window.setTimeout(() => setSplashGone(true), SPLASH_FADE_MS);
    return () => window.clearTimeout(t);
  }, [ready]);
  React.useEffect(() => {
    if (loaded) {
      document.documentElement.dataset.theme = useSettings.getState().settings.theme;
    }
  }, [loaded]);
  return (
    <ErrorBoundary scope="shell">
      <App />
      {!splashGone && <Splash fading={fading} done={ready} />}
    </ErrorBoundary>
  );
}
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <HashRouter>
      <Bootstrap />
    </HashRouter>
  </React.StrictMode>,
);
