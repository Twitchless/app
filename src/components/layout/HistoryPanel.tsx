import { useEffect, useMemo } from "react";
import { useNavigate } from "react-router-dom";
import {
  Compass,
  Gamepad2,
  Heart,
  History,
  Home,
  LogIn,
  Play,
  Scissors,
  Search,
  Settings,
  Video,
  X,
  type LucideIcon,
} from "lucide-react";
import { useNavHistory } from "../../store/navHistory";
const MAX_ROWS = 40;
function describe(path: string): { label: string; Icon: LucideIcon } {
  const [rawPath, rawQuery = ""] = path.split("?");
  const params = new URLSearchParams(rawQuery);
  const dec = (s: string) => {
    try {
      return decodeURIComponent(s);
    } catch {
      return s;
    }
  };
  const segments = rawPath.split("/").filter(Boolean);
  if (segments.length === 0) return { label: "Home", Icon: Home };
  const [head, ...rest] = segments;
  const tail = rest.map(dec).join("/");
  switch (head) {
    case "following":
      return { label: "Following", Icon: Heart };
    case "browse":
      return { label: "Browse", Icon: Compass };
    case "settings":
      return { label: "Settings", Icon: Settings };
    case "login":
      return { label: "Log in", Icon: LogIn };
    case "search": {
      const q = params.get("q") ?? "";
      return { label: q ? `Search — ${dec(q)}` : "Search", Icon: Search };
    }
    case "game":
      return { label: `Category — ${tail}`, Icon: Gamepad2 };
    case "clip":
      return { label: `Clip — ${tail}`, Icon: Scissors };
    case "channel": {
      const login = dec(tail);
      if (params.get("clip")) return { label: `Clip — ${login}`, Icon: Scissors };
      if (params.get("vod")) return { label: `VOD — ${login}`, Icon: Video };
      return { label: `Livestream — ${login}`, Icon: Play };
    }
    default:
      return { label: dec(rawPath), Icon: History };
  }
}
export default function HistoryPanel() {
  const navigate = useNavigate();
  const entries = useNavHistory((s) => s.entries);
  const index = useNavHistory((s) => s.index);
  const goTo = useNavHistory((s) => s.goTo);
  const setPanelOpen = useNavHistory((s) => s.setPanelOpen);
  const current = entries[index] ?? null;
  const rows = useMemo(() => {
    const seen = new Set<string>();
    const out: { path: string; label: string; Icon: LucideIcon }[] = [];
    for (let i = entries.length - 1; i >= 0 && out.length < MAX_ROWS; i--) {
      const path = entries[i];
      if (seen.has(path)) continue;
      seen.add(path);
      out.push({ path, ...describe(path) });
    }
    return out;
  }, [entries]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPanelOpen(false);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [setPanelOpen]);
  const pick = (path: string) => {
    setPanelOpen(false);
    const target = goTo(path);
    if (target) navigate(target);
  };
  return (
    <div className="mt-3 flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center justify-between px-2">
        <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-dim)]">
          Session history
        </span>
        <button
          onClick={() => setPanelOpen(false)}
          title="Close history"
          aria-label="Close history"
          className="rounded p-1 text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"
        >
          <X size={13} />
        </button>
      </div>
      <div className="mt-1 min-h-0 flex-1 overflow-y-auto">
        {rows.map(({ path, label, Icon }) => {
          const isCurrent = path === current;
          return (
            <button
              key={path}
              onClick={() => (isCurrent ? undefined : pick(path))}
              disabled={isCurrent}
              title={label}
              aria-current={isCurrent ? "page" : undefined}
              className={`flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm ${                isCurrent
                  ? "cursor-default bg-[var(--bg-hover)] font-semibold text-[var(--accent)]"
                  : "text-[var(--text)] hover:bg-[var(--bg-hover)]"}`}
            >
              <Icon size={14} className="shrink-0 opacity-80" />
              <span className="min-w-0 flex-1 truncate">{label}</span>
              {isCurrent && (
                <span className="shrink-0 text-[10px] uppercase tracking-wide">here</span>
              )}
            </button>
          );
        })}
        {rows.length <= 1 && (
          <p className="px-2 py-2 text-xs text-[var(--text-dim)]">
            Nothing else yet — pages you open this session show up here.
          </p>
        )}
      </div>
    </div>
  );
}
