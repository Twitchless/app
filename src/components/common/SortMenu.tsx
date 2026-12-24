import { useEffect, useRef, useState } from "react";
import { ArrowUpDown, Check, ChevronDown } from "lucide-react";
export interface SortOption<T extends string> {
  key: T;
  label: string;
}
interface Props<T extends string> {
  value: T;
  options: readonly SortOption<T>[];
  onChange: (key: T) => void;
  title: string;
  widthClass?: string;
}
export default function SortMenu<T extends string>({
  value,
  options,
  onChange,
  title,
  widthClass = "w-56",
}: Props<T>) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);
  const current = options.find((o) => o.key === value) ?? options[0];
  return (
    <div className="relative" ref={ref}>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="menu"
        aria-expanded={open}
        title={title}
        className="flex items-center gap-1.5 rounded-md border border-[var(--border)] px-2 py-1 text-xs font-normal normal-case tracking-normal text-[var(--text-dim)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]"
      >
        <ArrowUpDown size={12} />
        {current.label}
        <ChevronDown size={12} className={`transition-transform ${open ? "rotate-180" : ""}`} />
      </button>
      {open && (
        <div
          role="menu"
          className={`absolute right-0 z-20 mt-1 ${widthClass} overflow-hidden rounded-md border border-[var(--border)] bg-[var(--bg-elev)] py-1 shadow-lg`}
        >
          {options.map((o) => (
            <button
              key={o.key}
              role="menuitemradio"
              aria-checked={o.key === value}
              onClick={() => {
                onChange(o.key);
                setOpen(false);
              }}
              className={`flex w-full items-center gap-2 px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] ${o.key === value ? "font-semibold text-[var(--accent)]" : ""}`}
            >
              <Check size={12} className={o.key === value ? "" : "opacity-0"} />
              {o.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
