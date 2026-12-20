import { useLocation } from "react-router-dom";
import { ChevronDown, History } from "lucide-react";
import { useNavHistory } from "../../store/navHistory";
import { usePlayer } from "../../store/player";
export default function HistoryPill() {
  const location = useLocation();
  const theatre = usePlayer((s) => s.theatre);
  const open = useNavHistory((s) => s.panelOpen);
  const setPanelOpen = useNavHistory((s) => s.setPanelOpen);
  const setTheatre = usePlayer((s) => s.setTheatre);
  const sidebarHidden = theatre && /^\/channel\/[^/]+\/?$/.test(location.pathname);
  return (
    <div className="relative ml-1" data-tauri-drag-region>
      <button
        onClick={() => {
          if (sidebarHidden) {
            setTheatre(false);
            setPanelOpen(true);
            return;
          }
          setPanelOpen(!open);
        }}
        className={`flex h-6 items-center gap-1 rounded-full border px-2 text-[11px] ${          open
            ? "border-[var(--accent)] bg-[var(--bg-hover)] text-[var(--accent)]"
            : "border-[var(--border)] text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"}`}
        title="Session history"
        aria-label="Session history"
        aria-expanded={open}
      >
        <History size={13} />
        <ChevronDown
          size={11}
          className={open ? "rotate-180 transition-transform" : "transition-transform"}
        />
      </button>
    </div>
  );
}
