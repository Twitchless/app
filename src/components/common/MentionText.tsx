import type { MouseEvent as ReactMouseEvent, ReactNode } from "react";
const MENTION_RE = /(^|\s)@([A-Za-z0-9_]{3,25})/g;
export function MentionText({ text }: { text: string }) {
  if (!text.includes("@")) return <>{text}</>;
  const parts: ReactNode[] = [];
  let last = 0;
  let idx = 0;
  for (const m of text.matchAll(MENTION_RE)) {
    const at = m.index ?? 0;
    const nameStart = at + m[1].length;
    if (nameStart > last) parts.push(<span key={`m${idx++}`}>{text.slice(last, nameStart)}</span>);
    const login = m[2];
    parts.push(
      <span
        key={`m${idx++}`}
        data-usercard={login.toLowerCase()}
        className="cursor-pointer font-medium text-[var(--accent)] hover:underline"
      >
        @{login}
      </span>,
    );
    last = nameStart + login.length + 1;
  }
  if (last < text.length) parts.push(<span key={`m${idx++}`}>{text.slice(last)}</span>);
  return <>{parts}</>;
}
export function mentionTarget(e: ReactMouseEvent): string | null {
  const el = (e.target as HTMLElement).closest("[data-usercard]");
  return el ? el.getAttribute("data-usercard") : null;
}
