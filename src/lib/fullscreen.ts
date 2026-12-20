import { getCurrentWindow } from "@tauri-apps/api/window";
let wasMaximized = false;
let inFullscreen = false;
export function playerRoot(): HTMLElement | null {
  return document.querySelector<HTMLElement>("[data-player-root]");
}
export function isFullscreen(): boolean {
  return !!document.fullscreenElement;
}
export async function enterFullscreen(): Promise<boolean> {
  const el = playerRoot();
  if (!el) return false;
  try {
    const w = getCurrentWindow();
    wasMaximized = await w.isMaximized();
    if (wasMaximized) await w.unmaximize();
  } catch {
    wasMaximized = false;
  }
  try {
    await el.requestFullscreen();
    inFullscreen = true;
    return true;
  } catch {
    try {
      if (wasMaximized) await getCurrentWindow().maximize();
    } catch {
    }
    wasMaximized = false;
    return false;
  }
}
export async function exitFullscreen(): Promise<boolean> {
  try {
    await document.exitFullscreen();
    return true;
  } catch {
    inFullscreen = false;
    wasMaximized = false;
    return false;
  }
}
export async function toggleFullscreen(): Promise<boolean> {
  return document.fullscreenElement ? exitFullscreen() : enterFullscreen();
}
export function noteFullscreenChange(active: boolean): void {
  if (active) {
    inFullscreen = true;
    return;
  }
  const restore = inFullscreen && wasMaximized;
  inFullscreen = false;
  wasMaximized = false;
  if (restore) {
    void getCurrentWindow().maximize().catch(() => {});
  }
}
