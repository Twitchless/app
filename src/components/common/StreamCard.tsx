import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { ipc } from "../../ipc";
import ViewerCard from "../chat/ViewerCard";
import { MentionText, mentionTarget } from "./MentionText";
interface Props {
  login: string;
  displayName: string;
  title: string;
  viewers: number;
  game?: string | null;
  preview?: string | null;
  avatar?: string | null;
}
function fmt(n: number): string {
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1).replace(/\.0$/, "") + "M";
  if (n >= 1_000) return (n / 1_000).toFixed(1).replace(/\.0$/, "") + "K";
  return String(n);
}
export function Viewers({ n }: { n: number }) {
  return (
    <span className="rounded bg-black/70 px-1.5 py-0.5 text-xs font-semibold text-white">
      {fmt(n)}
    </span>
  );
}
function openInNewInstance(login: string) {
  void ipc.openNewInstance(`/channel/${encodeURIComponent(login)}`).catch(() => {});
}
export default function StreamCard({ login, displayName, title, viewers, game, preview, avatar }: Props) {
  const navigate = useNavigate();
  const [userCard, setUserCard] = useState<{ login: string; x: number; y: number } | null>(null);
  return (
    <div
      className="group cursor-pointer"
      onClick={() => navigate(`/channel/${login}`)}
      onAuxClick={(e) => {
        if (e.button !== 1) return;
        e.preventDefault();
        openInNewInstance(login);
      }}
      onMouseDown={(e) => {
        if (e.button === 1) e.preventDefault();
      }}
      title="Middle-click to open in a new Twitchless window"
      data-login={login}
    >
      <div className="relative overflow-hidden rounded-lg bg-[var(--bg-elev)]">
        {preview ? (
          <img
            src={preview}
            alt=""
            className="aspect-video w-full object-cover transition-transform group-hover:scale-[1.03]"
            loading="lazy"
          />
        ) : (
          <div className="aspect-video w-full bg-[var(--bg-hover)]" />
        )}
        <div className="absolute left-2 top-2">
          <Viewers n={viewers} />
        </div>
        <div className="absolute inset-0 flex items-center justify-center opacity-0 transition-opacity group-hover:opacity-100">
          <span className="rounded-md bg-[var(--accent)] px-3 py-1.5 text-sm font-semibold text-white">
            Watch
          </span>
        </div>
      </div>
      <div className="mt-2 flex gap-2">
        {avatar && <img src={avatar} className="h-9 w-9 rounded-full" loading="lazy" decoding="async" alt="" />}
        <div className="min-w-0">
          <div
            className="truncate text-sm font-semibold"
            title={title}
            onClick={(e) => {
              const l = mentionTarget(e);
              if (!l) return;
              e.preventDefault();
              e.stopPropagation();
              setUserCard({ login: l, x: e.clientX, y: e.clientY });
            }}
          >
            <MentionText text={title} />
          </div>
          <div className="truncate text-sm text-[var(--text-dim)]">{displayName}</div>
          {game && <div className="truncate text-sm text-[var(--text-dim)]">{game}</div>}
        </div>
      </div>
      {userCard && (
        <ViewerCard
          login={userCard.login}
          anchor={{ x: userCard.x, y: userCard.y }}
          onClose={() => setUserCard(null)}
        />
      )}
    </div>
  );
}
