import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function isDesktopWindow(): boolean {
  return typeof window !== "undefined" && isTauri();
}

export async function minimizeWindow(): Promise<void> {
  if (!isDesktopWindow()) return;
  await getCurrentWindow().minimize();
}

export async function toggleMaximizeWindow(): Promise<boolean> {
  if (!isDesktopWindow()) return false;
  const win = getCurrentWindow();
  await win.toggleMaximize();
  return win.isMaximized();
}

export async function closeWindow(): Promise<void> {
  if (!isDesktopWindow()) return;
  await getCurrentWindow().close();
}

export async function isWindowMaximized(): Promise<boolean> {
  if (!isDesktopWindow()) return false;
  return getCurrentWindow().isMaximized();
}

export async function subscribeWindowMaximized(
  cb: (maximized: boolean) => void,
): Promise<() => void> {
  if (!isDesktopWindow()) return () => {};
  const win = getCurrentWindow();
  try {
    cb(await win.isMaximized());
  } catch {
    // Ignore window state query errors during startup.
  }
  const unlisten = await win.onResized(async () => {
    try {
      cb(await win.isMaximized());
    } catch {
      // Ignore transient resize query errors.
    }
  });
  return unlisten;
}
