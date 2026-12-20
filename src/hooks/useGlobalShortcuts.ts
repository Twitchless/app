import { useEffect } from "react";
import { usePlayer } from "../store/player";
import { useNavHistory } from "../store/navHistory";
import { isFullscreen, toggleFullscreen } from "../lib/fullscreen";
function typingInField(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  const tag = el.tagName?.toLowerCase();
  return (
    el.isContentEditable ||
    tag === "input" ||
    tag === "textarea" ||
    tag === "select" ||
    !!el.closest("[contenteditable=true], [role=dialog]")
  );
}
export function useGlobalShortcuts(pathname: string): void {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
      if (typingInField(e.target)) return;
      const p = usePlayer.getState();
      const playing = Boolean(p.channel || p.vodId || p.clipSlug);
      const onChannelPage = /^\/channel\/[^/]+$/.test(pathname);
      switch (e.key) {
        case " ":
          if (!playing) return;
          e.preventDefault();
          void p.togglePause();
          return;
        case "m":
        case "M":
          if (!playing) return;
          e.preventDefault();
          void p.toggleMute();
          return;
        case "f":
        case "F":
          if (!playing) return;
          e.preventDefault();
          void toggleFullscreen();
          return;
        case "t":
        case "T":
          if (!onChannelPage) return;
          e.preventDefault();
          if (!p.theatre) useNavHistory.getState().setPanelOpen(false);
          p.setTheatre(!p.theatre);
          return;
        case "Escape":
          if (p.theatre && !isFullscreen()) p.setTheatre(false);
          return;
        default:
          return;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pathname]);
}
