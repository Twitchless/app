import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { KeyRound, Globe } from "lucide-react";
import { useAuth } from "../store/auth";
import { ipc } from "../ipc";
import logo from "../assets/logo.png";
export default function LoginPage() {
  const navigate = useNavigate();
  const [deviceState, setDeviceState] = useState<"idle" | "waiting" | "done">("idle");
  const [userCode, setUserCode] = useState("");
  const [verifyUrl, setVerifyUrl] = useState("https://www.twitch.tv/activate");
  const [deviceError, setDeviceError] = useState("");
  const [copied, setCopied] = useState(false);
  const copyCode = () => {
    void navigator.clipboard?.writeText(userCode).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };
  const startDeviceLogin = async () => {
    setDeviceError("");
    setDeviceState("waiting");
    try {
      const start = await ipc.authDeviceStart();
      setUserCode(start.userCode);
      setVerifyUrl(start.verificationUri);
      const session = await ipc.authDevicePoll();
      useAuth.getState().setSession(session);
      setDeviceState("done");
      navigate("/");
    } catch (e) {
      setDeviceState("idle");
      const msg = String(e);
      if (!/login cancelled|no device login/i.test(msg)) {
        setDeviceError(msg.replace(/^.*error:/, "").trim() || "Device login failed — try again.");
      }
    }
  };
  return (
    <div className="flex h-full flex-col items-center justify-center gap-6 overflow-auto p-8 text-center">
      <div className="flex flex-col items-center gap-4">
        <img src={logo} className="h-16 w-16" alt="Twitchless" draggable={false} />
        <h1 className="text-2xl font-bold">Welcome to Twitchless</h1>
        <p className="mt-2 max-w-md text-sm text-[var(--text-dim)]">
          A native desktop Twitch client. Browsing works without an account; log in to
          follow channels, chat, and see your followed channels.
        </p>
      </div>
      {deviceState !== "waiting" ? (
        <button
          onClick={startDeviceLogin}
          className="flex items-center gap-2 rounded-md bg-[var(--accent)] px-5 py-2.5 font-semibold text-white hover:bg-[var(--accent-hover)]"
        >
          <KeyRound size={18} /> Log in with Twitch
        </button>
      ) : (
        <div className="flex max-w-md flex-col items-center gap-3 rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5">
          <div className="text-sm text-[var(--text-dim)]">
            <span className="font-semibold text-[var(--text)]">1.</span> Click the link below to open
            Twitch&apos;s activation page in your browser.
          </div>
          <button
            onClick={() => void ipc.openExternal(verifyUrl).catch(() => {})}
            title={verifyUrl}
            className="flex items-center gap-2 rounded-md bg-[var(--accent)] px-4 py-2 text-sm font-semibold text-white hover:bg-[var(--accent-hover)]"
          >
            <Globe size={15} /> Open {verifyUrl.replace(/^https?:\/\//, "")}
          </button>
          <div className="mt-1 text-sm text-[var(--text-dim)]">
            <span className="font-semibold text-[var(--text)]">2.</span> Enter this code on that page
            {copied ? " — copied to your clipboard." : " (click it to copy it):"}
          </div>
          <button
            onClick={copyCode}
            title="Click to copy this code"
            className="rounded-md border-2 border-[var(--accent)] px-6 py-2 font-mono text-2xl font-bold tracking-[0.3em] text-[var(--accent)] hover:bg-[var(--bg-hover)]"
          >
            {userCode || "…"}
          </button>
          <div className="mt-1 text-sm text-[var(--text-dim)]">
            <span className="font-semibold text-[var(--text)]">3.</span> Click
            <span className="font-semibold text-[var(--text)]"> Authorize </span>
            on Twitch. This window continues on its own once you approve.
          </div>
          <div className="mt-1 flex items-center gap-2 text-xs text-[var(--text-dim)]">
            <span className="inline-block h-2 w-2 animate-pulse rounded-full bg-[var(--accent)]" />
            Waiting for you to authorize…
          </div>
        </div>
      )}
      {deviceError && (
        <div className="max-w-md rounded-md border border-[var(--danger)] bg-[var(--danger)]/10 p-3 text-sm text-[var(--danger)]">
          {deviceError}
        </div>
      )}
      <p className="max-w-md text-xs text-[var(--text-dim)]">
        Tokens are stored in your OS keychain and never leave this device. Twitchless requests
        only the minimum scopes needed to read follows and use chat.
      </p>
      <button onClick={() => navigate("/")} className="text-sm text-[var(--text-dim)] underline">
        Continue without logging in
      </button>
    </div>
  );
}
