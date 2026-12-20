import { useEffect, useState } from "react";
import type { CSSProperties } from "react";
import { useNavigate } from "react-router-dom";
import { X } from "lucide-react";
import { ipc } from "../../ipc";
interface CardData {
  id: string;
  login: string;
  displayName: string;
  description: string | null;
  avatar: string | null;
  followers: number | null;
  createdAt: string | null;
  viewers: number | null;
  game: string | null;
}
function fmtCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}
function fmtDate(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}
export default function ViewerCard({
  login,
  anchor,
  onClose,
  preferDown = false,
}: {
  login: string;
  anchor: { x: number; y: number };
  onClose: () => void;
  preferDown?: boolean;
}) {
  const nav = useNavigate();
  const [data, setData] = useState<CardData | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let dead = false;
    setData(null);
    setError(null);
    ipc
      .fetchUserCard(login)
      .then((d) => {
        if (!dead) setData(d);
      })
      .catch((e) => {
        if (!dead) setError(String(e).replace(/^[a-z]+: /i, ""));
      });
    return () => {
      dead = true;
    };
  }, [login]);
  const CARD_W = 288;
  const MARGIN = 8;
  const left = Math.max(MARGIN, Math.min(anchor.x, window.innerWidth - CARD_W - MARGIN));
  const openUp = !preferDown && anchor.y > window.innerHeight - 328;
  const pos: CSSProperties = openUp
    ? { left, bottom: window.innerHeight - anchor.y + 6 }
    : { left, top: anchor.y + 6 };
  const maxHeight = openUp
    ? Math.max(180, anchor.y - MARGIN - 6)
    : Math.max(180, window.innerHeight - anchor.y - MARGIN - 6);
  return (
    <>
      <div className="fixed inset-0 z-[60]" onClick={onClose} onContextMenu={(e) => { e.preventDefault(); onClose(); }} />
      <div
        className="fixed z-[61] w-72 rounded-lg border border-[var(--border)] bg-[var(--bg-elevated,var(--bg))] shadow-2xl"
        style={{ ...pos, maxHeight, overflowY: "auto" }}
      >
        {data === null && error === null && (
          <div className="flex h-24 items-center justify-center">
            <div className="h-6 w-6 animate-spin rounded-full border-2 border-[var(--border)] border-t-[var(--accent)]" />
          </div>
        )}
        {error !== null && (
          <div className="p-4 text-center text-xs text-[var(--text-dim)]">
            {error}
          </div>
        )}
        {data !== null && (
          <div>
            <div className="flex items-start gap-3 p-3">
              {data.avatar ? (
                <img src={data.avatar} alt="" className="h-12 w-12 shrink-0 rounded-full" loading="lazy" decoding="async" />
              ) : (
                <div className="h-12 w-12 shrink-0 rounded-full bg-[var(--bg-hover)]" />
              )}
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-1.5">
                  <span className="truncate font-semibold" style={{ color: data.displayName ? undefined : undefined }}>
                    {data.displayName}
                  </span>
                  {data.viewers !== null && data.viewers !== undefined && (
                    <span className="shrink-0 rounded bg-[#eb0400] px-1 text-[9px] font-bold uppercase text-white">
                      live
                    </span>
                  )}
                </div>
                <div className="truncate text-xs text-[var(--text-dim)]">@{data.login}</div>
                {data.viewers !== null && data.viewers !== undefined && (
                  <div className="mt-0.5 text-xs text-[var(--text-dim)]">
                    {fmtCount(data.viewers)} watching{data.game ? ` · ${data.game}` : ""}
                  </div>
                )}
              </div>
              <button onClick={onClose} className="p-0.5 text-[var(--text-dim)] hover:text-[var(--text)]">
                <X size={14} />
              </button>
            </div>
            {data.description && (
              <div className="line-clamp-3 px-3 pb-2 text-xs leading-4 text-[var(--text-dim)]">{data.description}</div>
            )}
            <div className="flex items-center justify-between border-t border-[var(--border)] px-3 py-2 text-xs text-[var(--text-dim)]">
              <span>{data.followers !== null && data.followers !== undefined ? `${fmtCount(data.followers)} followers` : ""}</span>
              <span>{data.createdAt ? `Joined ${fmtDate(data.createdAt)}` : ""}</span>
            </div>
            <button
              onClick={() => {
                onClose();
                nav(`/channel/${data.login}`);
              }}
              className="w-full border-t border-[var(--border)] px-3 py-2 text-center text-xs font-medium text-[var(--accent)] hover:bg-[var(--bg-hover)]"
            >
              View channel
            </button>
          </div>
        )}
      </div>
    </>
  );
}
