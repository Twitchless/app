import { Minus, Square, X, ChevronLeft, ChevronRight } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useLocation, useNavigate } from "react-router-dom";
import { useEffect } from "react";
import logo from "../../assets/logo.png";
import { useNavHistory, canGoBack, canGoForward } from "../../store/navHistory";
import HistoryPill from "./HistoryPill";
function windowOp(op: (w: ReturnType<typeof getCurrentWindow>) => void) {
  try {
    op(getCurrentWindow());
  } catch {
  }
}
export default function TitleBar() {
  const navigate = useNavigate();
  const location = useLocation();
  const record = useNavHistory((s) => s.record);
  const jump = useNavHistory((s) => s.jump);
  const back = useNavHistory(canGoBack);
  const forward = useNavHistory(canGoForward);
  useEffect(() => {
    record(location.pathname + location.search);
  }, [location.pathname, location.search, record]);
  const go = (delta: number) => {
    const path = jump(delta);
    if (path) navigate(path);
  };
  return (
    <div
      data-tauri-drag-region
      className="flex h-9 shrink-0 items-center justify-between border-b border-[var(--border)] bg-[var(--bg-elev)] pl-3 select-none"
    >
      <div className="flex items-center gap-2" data-tauri-drag-region>
        <img src={logo} className="h-5 w-5" alt="" draggable={false} data-tauri-drag-region />
        <span className="text-sm font-semibold tracking-wide">Twitchless</span>
        <div className="ml-2 flex items-center gap-0.5" data-tauri-drag-region>
          <button
            onClick={() => go(-1)}
            disabled={!back}
            className="flex h-6 w-6 items-center justify-center rounded text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)] disabled:cursor-default disabled:opacity-35 disabled:hover:bg-transparent disabled:hover:text-[var(--text-dim)]"
            title="Back"
            aria-label="Back"
          >
            <ChevronLeft size={16} />
          </button>
          <button
            onClick={() => go(1)}
            disabled={!forward}
            className="flex h-6 w-6 items-center justify-center rounded text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)] disabled:cursor-default disabled:opacity-35 disabled:hover:bg-transparent disabled:hover:text-[var(--text-dim)]"
            title="Forward"
            aria-label="Forward"
          >
            <ChevronRight size={16} />
          </button>
          <HistoryPill />
        </div>
      </div>
      <div className="flex">
        <button
          onClick={() => windowOp((w) => void w.minimize())}
          className="flex h-9 w-11 items-center justify-center hover:bg-[var(--bg-hover)]"
          aria-label="Minimize"
        >
          <Minus size={14} />
        </button>
        <button
          onClick={() => windowOp((w) => void w.toggleMaximize())}
          className="flex h-9 w-11 items-center justify-center hover:bg-[var(--bg-hover)]"
          aria-label="Maximize"
        >
          <Square size={11} />
        </button>
        <button
          onClick={() => windowOp((w) => void w.close())}
          className="flex h-9 w-11 items-center justify-center hover:bg-[var(--danger)] hover:text-white"
          aria-label="Close"
        >
          <X size={15} />
        </button>
      </div>
    </div>
  );
}
