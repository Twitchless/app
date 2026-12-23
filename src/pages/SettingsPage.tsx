import { useEffect, useState } from "react";
import { AlertTriangle, Copy, Download, LoaderCircle, LogOut, RefreshCw, Sparkles } from "lucide-react";
import { ipc } from "../ipc";
import { useSettings } from "../store/settings";
import { useAuth } from "../store/auth";
import { usePlayer } from "../store/player";
import type { DependencyUpdateReport, UiErrorEntry } from "../types";
type RuntimeInfo = {
  mpv: { path: string | null; version: string | null; ffmpeg: string | null; error: string | null };
  streamlink: { path: string; version: string | null; error: string | null };
};
type DepsSpecs = {
  mpv: { version: string; sizeMb: number };
  streamlink: { version: string; sizeMb: number };
};
type Progress = { which: string; step: string; pct: number };
const STEP_LABELS: Record<string, string> = {
  download: "Downloading",
  verify: "Verifying checksum",
  extract: "Extracting",
  done: "Finishing",
};
const QUALITY_OPTIONS = [
  ["source", "Source (best)"],
  ["1080p60", "1080p60"],
  ["720p60", "720p60"],
  ["480p30", "480p30"],
  ["360p30", "360p30"],
  ["160p30", "160p30"],
  ["audio_only", "Audio only"],
] as const;
const QUALITY_ALIASES: Record<string, string> = {
  "1440p": "source",
  "1440p60": "source",
  "1080p": "1080p60",
  "936p": "720p60",
  "936p60": "720p60",
  "720p": "720p60",
  "720p30": "720p60",
  "480p": "480p30",
  "360p": "360p30",
  "160p": "160p30",
  audio: "audio_only",
};
export default function SettingsPage() {
  const { settings, update } = useSettings();
  const { session, logout } = useAuth();
  const [runtime, setRuntime] = useState<RuntimeInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [deps, setDeps] = useState<DepsSpecs | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [installing, setInstalling] = useState<string | null>(null);
  const [depError, setDepError] = useState("");
  const [updates, setUpdates] = useState<DependencyUpdateReport | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [confirming, setConfirming] = useState<"streamlink" | "mpv" | null>(null);
  const [restartHint, setRestartHint] = useState("");
  const [lastChecked, setLastChecked] = useState<Date | null>(null);
  const [checkError, setCheckError] = useState("");
  const [uiErrors, setUiErrors] = useState<UiErrorEntry[] | null>(null);
  const [refreshingErrors, setRefreshingErrors] = useState(false);
  const loadUiErrors = () => {
    if (refreshingErrors) return;
    setRefreshingErrors(true);
    const started = Date.now();
    ipc
      .uiErrors()
      .then(setUiErrors)
      .catch(() => setUiErrors(null))
      .finally(() => {
        const remaining = 400 - (Date.now() - started);
        if (remaining > 0) window.setTimeout(() => setRefreshingErrors(false), remaining);
        else setRefreshingErrors(false);
      });
  };
  const [diag, setDiag] = useState<"idle" | "busy" | "copied">("idle");
  const [webToken, setWebToken] = useState("");
  const [hasWebToken, setHasWebToken] = useState(false);
  const [webTokenBusy, setWebTokenBusy] = useState(false);
  const [webTokenStatus, setWebTokenStatus] = useState("");
  const [webTokenError, setWebTokenError] = useState("");
  const checkRuntime = () => {
    setChecking(true);
    ipc
      .runtimeVersions()
      .then(setRuntime)
      .catch(() => setRuntime(null))
      .finally(() => setChecking(false));
  };
  const checkUpdates = async (info: RuntimeInfo | null = runtime, force = false) => {
    setCheckingUpdates(true);
    const started = Date.now();
    try {
      setUpdates(
        await ipc.checkDependencyUpdates(
          info
            ? {
                streamlink: info.streamlink.version,
                streamlinkPath: info.streamlink.path,
                mpv: info.mpv.version,
                mpvPath: info.mpv.path,
              }
            : null,
          force,
        ),
      );
      setCheckError("");
    } catch (e) {
      const message = String(e);
      setCheckError(message);
      void ipc.logFrontendError("dependency update check failed", message).then(loadUiErrors);
    } finally {
      const remaining = 450 - (Date.now() - started);
      if (remaining > 0) await new Promise((r) => window.setTimeout(r, remaining));
      setLastChecked(new Date());
      setCheckingUpdates(false);
    }
  };
  useEffect(() => {
    if (runtime) void checkUpdates(runtime);
  }, [runtime]);
  useEffect(() => {
    ipc
      .runtimeVersions()
      .then(setRuntime)
      .catch(() => setRuntime(null));
    ipc.dependencySpecs().then(setDeps).catch(() => {});
    loadUiErrors();
    let unlisten: (() => void) | undefined;
    void ipc
      .onDepsProgress((p) => setProgress(p))
      .then((f) => {
        unlisten = f;
      })
      .catch(() => {});
    return () => unlisten?.();
  }, []);
  useEffect(() => {
    ipc.authHasWebToken().then(setHasWebToken).catch(() => {});
  }, []);
  const label = (which: "streamlink" | "mpv") => (which === "mpv" ? "The video engine" : "streamlink");
  const runInstall = async (which: "streamlink" | "mpv", fn: () => Promise<{ version: string; restartRequired: boolean }>) => {
    setInstalling(which);
    setConfirming(null);
    setDepError("");
    setRestartHint("");
    setProgress({ which, step: "download", pct: 0 });
    try {
      const res = await fn();
      if (res.restartRequired) {
        setRestartHint(`${label(which)} ${res.version} is downloaded — restart Twitchless to finish the update.`);
      }
      if (which === "mpv" && !usePlayer.getState().initialized) {
        await usePlayer.getState().init();
      }
    } catch (e) {
      const message = String(e);
      setDepError(message);
      void ipc.logFrontendError(`dependency install failed (${which})`, message);
    } finally {
      setInstalling(null);
      setProgress(null);
      checkRuntime();
      checkUpdates();
      loadUiErrors();
    }
  };
  const install = (which: "streamlink" | "mpv") =>
    runInstall(which, () => ipc.installDependency(which));
  const installUpdate = (which: "streamlink" | "mpv") =>
    runInstall(which, () => ipc.installDependencyUpdate(which));
  const copyDiagnostics = async () => {
    setDiag("busy");
    try {
      const text = await ipc.diagnostics();
      await navigator.clipboard?.writeText(text);
      setDiag("copied");
      window.setTimeout(() => setDiag("idle"), 2200);
    } catch {
      setDiag("idle");
    }
  };
  const saveWebToken = async () => {
    const token = webToken.trim();
    if (!token || webTokenBusy) return;
    setWebTokenBusy(true);
    setWebTokenError("");
    setWebTokenStatus("");
    try {
      await ipc.authSetWebToken(token);
      setHasWebToken(true);
      setWebToken("");
      setWebTokenStatus("Saved. Reopen a stream to refresh the quality list.");
    } catch (e) {
      setWebTokenError(String(e));
    } finally {
      setWebTokenBusy(false);
    }
  };
  const removeWebToken = async () => {
    if (webTokenBusy) return;
    setWebTokenBusy(true);
    setWebTokenError("");
    setWebTokenStatus("");
    try {
      await ipc.authSetWebToken(null);
      setHasWebToken(false);
      setWebToken("");
      setWebTokenStatus("Removed.");
    } catch (e) {
      setWebTokenError(String(e));
    } finally {
      setWebTokenBusy(false);
    }
  };
  const msgs = (which: "streamlink" | "mpv") => {
    const p = progress && progress.which === which ? progress : null;
    if (!p) return null;
    return (
      <div className="mt-1.5">
        <div className="flex items-center justify-between text-[11px] text-[var(--text-dim)]">
          <span>{STEP_LABELS[p.step] ?? p.step}…</span>
          <span className="tabular-nums">{Math.round(p.pct * 100)}%</span>
        </div>
        <div className="mt-1 h-1 w-full overflow-hidden rounded bg-[var(--bg)]">
          <div className="h-full bg-[var(--accent)] transition-all" style={{ width: `${p.pct * 100}%` }} />
        </div>
      </div>
    );
  };
  const installButton = (which: "streamlink" | "mpv") => {
    if (!deps) return null;
    const busy = installing === which;
    return (
      <button
        onClick={() => void install(which)}
        disabled={!!installing}
        className="mt-1.5 flex items-center gap-1.5 rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-semibold text-white hover:bg-[var(--accent-hover)] disabled:opacity-60"
      >
        <Download size={12} />
        {busy ? "Installing…" : `Install ${which === "mpv" ? "video engine" : "streamlink"} ${deps[which].version} (~${deps[which].sizeMb} MB)`}
      </button>
    );
  };
  const checkSummary = () => {
    const items = updates ? [updates.streamlink, updates.mpv] : [];
    const pending = items.filter((u) => u.updateAvailable || u.staged).length;
    if (pending > 0) return `${pending} update${pending === 1 ? "" : "s"} available`;
    if (items.some((u) => u.error)) return "the release lookup failed";
    if (items.some((u) => !u.installed)) return "nothing newer found";
    return "everything is up to date";
  };
  const updateBlock = (which: "streamlink" | "mpv") => {
    const u = updates?.[which];
    if (!u) return null;
    if (u.error) {
      return (
        <div className="mt-1 break-all text-[11px] text-[var(--text-dim)]">
          Couldn&apos;t check for updates: {u.error}
        </div>
      );
    }
    if (u.staged) {
      return (
        <div className="mt-1 text-[11px] text-[var(--accent)]">
          {label(which)} {u.stagedVersion ?? "update"} is downloaded — restart Twitchless to finish.
        </div>
      );
    }
    const latest = u.latestLabel ?? u.latest;
    if (confirming === which && u.updateAvailable) {
      return (
        <div className="mt-1.5 rounded-md border border-[var(--border)] p-2">
          <div className="text-[11px] text-[var(--text-dim)]">
            {u.managed ? (
              <>
                Download {label(which)} {latest}
                {u.sizeMb ? ` (~${u.sizeMb} MB)` : ""} and replace {u.installed ?? "the installed copy"}?
              </>
            ) : (
              <>
                Twitchless runs {label(which).toLowerCase()} {u.installed ?? "from another install"}
                {u.installedFrom ? ` from ${u.installedFrom}` : ""}. Download its own copy of {latest}
                {u.sizeMb ? ` (~${u.sizeMb} MB)` : ""} and use that instead?
              </>
            )}
            {which === "mpv" ? " While the player is in use the swap happens on the next start." : ""}
          </div>
          <div className="mt-1.5 flex gap-2">
            <button
              onClick={() => void installUpdate(which)}
              disabled={!!installing}
              className="rounded-md bg-[var(--accent)] px-2.5 py-1 text-xs font-semibold text-white hover:bg-[var(--accent-hover)] disabled:opacity-60"
            >
              Download and install
            </button>
            <button
              onClick={() => setConfirming(null)}
              className="rounded-md border border-[var(--border)] px-2.5 py-1 text-xs hover:bg-[var(--bg)]"
            >
              Cancel
            </button>
          </div>
        </div>
      );
    }
    if (u.updateAvailable) {
      return (
        <div className="mt-1.5 flex flex-wrap items-center gap-2">
          <span className="flex items-center gap-1 text-[11px] text-[var(--accent)]" title={u.releaseUrl ?? undefined}>
            <Sparkles size={11} /> {latest} is available
          </span>
          <button
            onClick={() => setConfirming(which)}
            disabled={!!installing}
            className="rounded-md border border-[var(--accent)] px-2.5 py-1 text-xs font-semibold text-[var(--accent)] hover:bg-[var(--accent)] hover:text-white disabled:opacity-60"
          >
            Update
          </button>
        </div>
      );
    }
    if (u.latest && !u.installed) {
      return (
        <div className="mt-1 text-[11px] text-[var(--text-dim)]">
          Latest release: {latest} — this copy was installed outside Twitchless.
        </div>
      );
    }
    if (u.latest) {
      return (
        <div className="mt-1 text-[11px] text-[var(--text-dim)]">
          Up to date ({u.installed}){u.managed ? "." : " — this copy was installed outside Twitchless."}
        </div>
      );
    }
    return null;
  };
  return (
    <div className="mx-auto max-w-2xl space-y-8 p-6">
      <h2 className="text-lg font-bold">Settings</h2>
      <section className="space-y-4 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
        <h3 className="font-semibold">Playback</h3>
        <label className="flex items-center justify-between">
          <span className="text-sm">Default quality</span>
          <select
            value={QUALITY_ALIASES[settings.defaultQuality] ?? settings.defaultQuality}
            onChange={(e) => update({ defaultQuality: e.target.value })}
            className="rounded-md border border-[var(--border)] bg-[var(--bg)] px-2 py-1.5 text-sm"
          >
            {QUALITY_OPTIONS.map(([q, label]) => (
              <option key={q} value={q}>{label}</option>
            ))}
          </select>
        </label>
        <label className="flex items-center justify-between">
          <span className="text-sm">Hardware acceleration (mpv hwdec)</span>
          <input
            type="checkbox"
            checked={settings.hwAccel}
            onChange={(e) => update({ hwAccel: e.target.checked })}
            className="h-4 w-4 accent-[var(--accent)]"
          />
        </label>
        <label className="flex items-center justify-between">
          <span className="text-sm">Volume ({Math.round(settings.volume * 100)}%)</span>
          <input
            type="range" min={0} max={1} step={0.01}
            value={settings.volume}
            onChange={(e) => update({ volume: Number(e.target.value) })}
            className="w-48 accent-[var(--accent)]"
          />
        </label>
        <p className="text-xs text-[var(--text-dim)]">
          The player uses mpv via libmpv. Hardware acceleration takes effect the next time a stream starts.
        </p>
      </section>
      <section className="space-y-4 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
        <h3 className="font-semibold">Appearance</h3>
        <div className="flex gap-2">
          {(["dark", "light"] as const).map((t) => (
            <button
              key={t}
              onClick={() => {
                update({ theme: t });
                document.documentElement.dataset.theme = t;
              }}
              className={`rounded-md border px-4 py-2 text-sm capitalize ${                settings.theme === t ? "border-[var(--accent)] bg-[var(--accent)] text-white" : "border-[var(--border)]"}`}
            >
              {t}
            </button>
          ))}
        </div>
      </section>
      <section className="space-y-4 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
        <div className="flex items-center justify-between gap-2">
          <h3 className="font-semibold">Runtime</h3>
          <div className="flex items-center gap-2">
            <button
              onClick={() => void checkUpdates(runtime, true)}
              disabled={checkingUpdates}
              className="flex items-center gap-1.5 rounded-md border border-[var(--border)] px-2.5 py-1 text-xs hover:bg-[var(--bg)] disabled:opacity-60"
            >
              {checkingUpdates ? <LoaderCircle size={12} className="animate-spin" /> : <Sparkles size={12} />}
              {checkingUpdates ? "Checking…" : "Check for updates"}
            </button>
            <button
              onClick={checkRuntime}
              disabled={checking}
              className="flex items-center gap-1.5 rounded-md border border-[var(--border)] px-2.5 py-1 text-xs hover:bg-[var(--bg)] disabled:opacity-60"
            >
              <RefreshCw size={12} className={checking ? "animate-spin" : ""} />
              {checking ? "Checking…" : "Re-check"}
            </button>
          </div>
        </div>
        <div className="text-[11px] text-[var(--text-dim)]">
          {checkingUpdates ? (
            "Asking the release pages for the current versions…"
          ) : checkError ? (
            <>The update check failed: {checkError}</>
          ) : lastChecked ? (
            <>
              Checked at {lastChecked.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })} ·{" "}
              {checkSummary()}
            </>
          ) : (
            "Not checked yet."
          )}
        </div>
        {!runtime ? (
          <p className="text-xs text-[var(--text-dim)]">
            {checking ? "Reading installed versions…" : "Could not read the installed versions."}
          </p>
        ) : (
          <div className="space-y-4">
            <div className="text-sm">
              <div className="flex items-baseline justify-between gap-3">
                <span className="text-[var(--text-dim)]">streamlink</span>
                <span className="font-mono text-xs">
                  {runtime.streamlink.version ?? <span className="text-[var(--danger)]">missing</span>}
                </span>
              </div>
              <div className="break-all font-mono text-[11px] text-[var(--text-dim)]">{runtime.streamlink.path}</div>
              {runtime.streamlink.error && (
                <div className="break-all text-[11px] text-[var(--danger)]">{runtime.streamlink.error}</div>
              )}
              {msgs("streamlink")}
              {!runtime.streamlink.version && installButton("streamlink")}
              {updateBlock("streamlink")}
            </div>
            <div className="text-sm">
              <div className="flex items-baseline justify-between gap-3">
                <span className="text-[var(--text-dim)]">libmpv</span>
                <span className="font-mono text-xs">
                  {runtime.mpv.version ?? <span className="text-[var(--danger)]">missing</span>}
                </span>
              </div>
              {runtime.mpv.path && (
                <div className="break-all font-mono text-[11px] text-[var(--text-dim)]">{runtime.mpv.path}</div>
              )}
              {runtime.mpv.ffmpeg && (
                <div className="break-all font-mono text-[11px] text-[var(--text-dim)]">FFmpeg {runtime.mpv.ffmpeg}</div>
              )}
              {runtime.mpv.error && (
                <div className="break-all text-[11px] text-[var(--danger)]">{runtime.mpv.error}</div>
              )}
              {msgs("mpv")}
              {!runtime.mpv.version && installButton("mpv")}
              {updateBlock("mpv")}
            </div>
          </div>
        )}
        {depError && <div className="break-all text-xs text-[var(--danger)]">{depError}</div>}
        {restartHint && <div className="text-xs text-[var(--accent)]">{restartHint}</div>}
        <p className="text-xs text-[var(--text-dim)]">
          Playback runs on the libmpv library and the streamlink executable found on this machine. Updates come from
          the official release pages and are checksum-verified before they are installed; a copy that is currently in
          use is swapped in at the next start. If the one being used was installed elsewhere (winget, pip, the
          Streamlink installer), updating installs Twitchless&apos;s own copy next to the app, which then takes
          precedence.
        </p>
      </section>
      <section className="space-y-4 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
        <h3 className="font-semibold">Support</h3>
        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <h4 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-dim)]">Recent errors</h4>
            <button
              onClick={loadUiErrors}
              disabled={refreshingErrors}
              className="flex items-center gap-1.5 rounded-md border border-[var(--border)] px-2.5 py-1 text-xs hover:bg-[var(--bg)] disabled:opacity-60"
            >
              <RefreshCw size={12} className={refreshingErrors ? "animate-spin" : ""} />
              {refreshingErrors ? "Refreshing…" : "Refresh"}
            </button>
          </div>
          {uiErrors === null ? (
            <div className="text-xs text-[var(--text-dim)]">Could not read the error list.</div>
          ) : uiErrors.length === 0 ? (
            <div className="text-xs text-[var(--text-dim)]">Nothing has failed in this session.</div>
          ) : (
            <>
              <ul className="space-y-1.5">
                {uiErrors.slice(0, 6).map((err, i) => (
                  <li key={`${err.at}-${i}`} className="rounded-md border border-[var(--border)] bg-[var(--bg)] p-2">
                    <div className="flex items-baseline justify-between gap-2 font-mono text-[11px] text-[var(--text-dim)]">
                      <span className="truncate">{err.at}</span>
                      {err.count > 1 && <span className="shrink-0">×{err.count}</span>}
                    </div>
                    <div className="text-xs text-[var(--danger)]">{err.message}</div>
                    {err.detail && (
                      <div className="mt-0.5 break-all font-mono text-[11px] text-[var(--text-dim)]">{err.detail}</div>
                    )}
                  </li>
                ))}
              </ul>
              {uiErrors.length > 6 && (
                <div className="text-[11px] text-[var(--text-dim)]">
                  Showing the 6 most recent of {uiErrors.length} — the full list is in Copy diagnostics.
                </div>
              )}
            </>
          )}
        </div>
        <p className="text-xs text-[var(--text-dim)]">
          Copy a report with your versions, paths, session state, recent errors and the last few hundred log lines.
        </p>
        <button
          onClick={() => void copyDiagnostics()}
          disabled={diag === "busy"}
          className="flex items-center gap-2 rounded-md border border-[var(--border)] px-3 py-1.5 text-sm hover:bg-[var(--bg)] disabled:opacity-60"
        >
          <Copy size={14} />
          {diag === "copied" ? "Copied to clipboard" : diag === "busy" ? "Collecting…" : "Copy diagnostics"}
        </button>
      </section>
      <section className="space-y-4 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
        <h3 className="font-semibold">Keyboard shortcuts</h3>
        <div className="grid grid-cols-2 gap-x-6 gap-y-1.5 text-sm">
          {[
            ["Space", "Play / pause"],
            ["M", "Mute"],
            ["F", "Fullscreen"],
            ["T", "Theatre mode"],
            ["Esc", "Leave theatre or fullscreen"],
          ].map(([key, label]) => (
            <div key={key} className="flex items-center justify-between gap-3">
              <span className="text-[var(--text-dim)]">{label}</span>
              <kbd className="rounded border border-[var(--border)] bg-[var(--bg)] px-1.5 py-0.5 font-mono text-[11px]">
                {key}
              </kbd>
            </div>
          ))}
        </div>
      </section>
      <section className="space-y-4 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
        <h3 className="font-semibold">Account</h3>
        {session?.loggedIn ? (
          <div className="flex items-center justify-between">
            <div>
              <div className="text-sm font-semibold">{session.userLogin}</div>
              <div className="text-xs text-[var(--text-dim)]">Logged in via Twitch</div>
            </div>
            <button
              onClick={logout}
              className="flex items-center gap-2 rounded-md border border-[var(--danger)] px-3 py-1.5 text-sm text-[var(--danger)] hover:bg-[var(--danger)] hover:text-white"
            >
              <LogOut size={14} /> Log out
            </button>
          </div>
        ) : (
          <div className="text-sm text-[var(--text-dim)]">Not logged in. Use the Log in button in the top bar.</div>
        )}
        <div className="space-y-2 border-t border-[var(--border)] pt-4">
          <div className="flex items-center justify-between gap-2">
            <h4 className="text-sm font-semibold">auth-token</h4>
            <span className="text-[11px] text-[var(--text-dim)]">{hasWebToken ? "Saved" : "Not set"}</span>
          </div>
          <p className="text-xs text-[var(--text-dim)]">
            Optional. Unlocks 1440p live streams. Set the default quality to Source to get 1440p. Stored in Windows Credential Manager.
          </p>
          <div className="flex gap-2">
            <input
              type="password"
              value={webToken}
              onChange={(e) => setWebToken(e.target.value)}
              placeholder={hasWebToken ? "Saved - paste a new token to replace it" : "auth-token cookie"}
              autoComplete="off"
              spellCheck={false}
              className="min-w-0 flex-1 rounded-md border border-[var(--border)] bg-[var(--bg)] px-2 py-1.5 text-sm"
            />
            <button
              onClick={() => void saveWebToken()}
              disabled={!webToken.trim() || webTokenBusy}
              className="rounded-md bg-[var(--accent)] px-3 py-1.5 text-sm font-semibold text-white hover:bg-[var(--accent-hover)] disabled:opacity-60"
            >
              {webTokenBusy ? "Saving…" : "Save"}
            </button>
            {hasWebToken && (
              <button
                onClick={() => void removeWebToken()}
                disabled={webTokenBusy}
                className="rounded-md border border-[var(--border)] px-3 py-1.5 text-sm hover:bg-[var(--bg)] disabled:opacity-60"
              >
                Remove
              </button>
            )}
          </div>
          <p className="text-[11px] text-[var(--text-dim)]">
            Where to find it: twitch.tv → F12 → Application → Cookies → https://www.twitch.tv → auth-token.
          </p>
          <p className="text-[11px] text-[var(--text-dim)]">
            If Twitch rejects it, playback falls back to normal.
          </p>
          {webTokenError ? (
            <div className="text-[11px] text-[var(--danger)]">{webTokenError}</div>
          ) : webTokenStatus ? (
            <div className="text-[11px] text-[var(--accent)]">{webTokenStatus}</div>
          ) : null}
          <div className="flex gap-2 rounded-md border border-[var(--danger)]/40 bg-[var(--danger)]/10 p-2.5 text-[11px] leading-relaxed">
            <AlertTriangle size={14} className="mt-0.5 shrink-0 text-[var(--danger)]" />
            <p>
              <span className="font-semibold text-[var(--danger)]">Warning: </span>
              This token is essentially a key that gives full access to your account. Do your own research before you
              enter it. Twitchless never sends it anywhere other than Twitch. It stays completely on your system.
            </p>
          </div>
        </div>
      </section>
    </div>
  );
}
