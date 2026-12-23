import { useNavigate } from "react-router-dom";
interface Props {
  id: string;
  name: string;
  viewers?: number;
  boxArt: string | null;
}
function fmt(n?: number): string {
  if (!n) return "";
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1).replace(/\.0$/, "") + "M";
  if (n >= 1_000) return (n / 1_000).toFixed(1).replace(/\.0$/, "") + "K";
  return String(n);
}
export default function GameCardItem({ id, name, viewers, boxArt }: Props) {
  const navigate = useNavigate();
  const art = boxArt?.replace("{width}x{height}", "285x380");
  return (
    <div className="group cursor-pointer" onClick={() => navigate(`/game/${encodeURIComponent(name)}`)} data-game={id}>
      <div className="relative overflow-hidden rounded-lg">
        {art ? (
          <img src={art} alt={name} className="aspect-[3/4] w-full object-cover transition-transform group-hover:scale-[1.03]" loading="lazy" />
        ) : (
          <div className="aspect-[3/4] w-full rounded-lg bg-[var(--bg-hover)]" />
        )}
      </div>
      <div className="mt-2">
        <div className="truncate text-sm font-semibold">{name}</div>
        {typeof viewers === "number" && viewers > 0 && (
          <div className="text-sm text-[var(--text-dim)]">{fmt(viewers)} viewers</div>
        )}
      </div>
    </div>
  );
}
