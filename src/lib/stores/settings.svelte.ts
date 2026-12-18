import { getAppSettings, saveAppSettings } from "$lib/api/settings";
import type { AppSettings, SplitDirection, ThemeMode } from "$lib/types/settings";

export const DEFAULT_FONT_SIZE = 13;
export const MIN_FONT_SIZE = 11;
export const MAX_FONT_SIZE = 18;
const FONT_SIZE_STORAGE_KEY = "kite:font-size";

function loadStoredFontSize(): number {
  if (typeof localStorage === "undefined") return DEFAULT_FONT_SIZE;
  try {
    const raw = localStorage.getItem(FONT_SIZE_STORAGE_KEY);
    if (!raw) return DEFAULT_FONT_SIZE;
    const parsed = Number.parseInt(raw, 10);
    if (Number.isFinite(parsed)) {
      return Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, parsed));
    }
  } catch {
    // ignore storage errors
  }
  return DEFAULT_FONT_SIZE;
}

const DEFAULT_SETTINGS: AppSettings = {
  theme: "system",
  splitDirection: "horizontal",
  defaultTimeoutMs: 30_000,
  defaultVerifyTls: true,
  proxy: { mode: "system" },
  recentWorkspaces: [],
  lastWorkspace: null,
  activeEnvironments: {},
};

class SettingsStore {
  value = $state<AppSettings>({ ...DEFAULT_SETTINGS });
  systemDark = $state<boolean>(false);
  loaded = $state<boolean>(false);
  fontSize = $state<number>(loadStoredFontSize());

  resolvedTheme = $derived<"dark" | "light">(
    this.value.theme === "system" ? (this.systemDark ? "dark" : "light") : this.value.theme,
  );

  private mediaQuery: MediaQueryList | null = null;

  initThemeWatcher() {
    if (typeof window === "undefined") return;
    this.mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    this.systemDark = this.mediaQuery.matches;
    this.applyDomTheme();
    this.applyDomFontSize();
    this.mediaQuery.addEventListener("change", (e) => {
      this.systemDark = e.matches;
      this.applyDomTheme();
    });
  }

  applyDomTheme() {
    if (typeof document === "undefined") return;
    document.documentElement.dataset.theme = this.resolvedTheme;
  }

  applyDomFontSize() {
    if (typeof document === "undefined") return;
    const root = document.documentElement;
    root.style.setProperty("--font-size-ui", `${this.fontSize}px`);
    root.style.setProperty("--font-size-code", `${this.fontSize}px`);
    root.style.setProperty("--text-xs", `${Math.max(10, this.fontSize - 1)}px`);
    root.style.setProperty("--text-sm", `${this.fontSize + 1}px`);
  }

  setFontSize(next: number): void {
    const clamped = Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, Math.round(next)));
    this.fontSize = clamped;
    this.applyDomFontSize();
    try {
      localStorage.setItem(FONT_SIZE_STORAGE_KEY, String(clamped));
    } catch {
      // ignore storage errors
    }
  }

  stepFontSize(delta: number): void {
    this.setFontSize(this.fontSize + delta);
  }

  resetFontSize(): void {
    this.setFontSize(DEFAULT_FONT_SIZE);
  }

  async load(): Promise<void> {
    try {
      const loaded = await getAppSettings();
      this.value = loaded;
    } catch {
      this.value = { ...DEFAULT_SETTINGS };
    } finally {
      this.loaded = true;
      this.applyDomTheme();
      this.applyDomFontSize();
    }
  }

  async update(patch: Partial<AppSettings>): Promise<void> {
    this.value = { ...this.value, ...patch };
    this.applyDomTheme();
    await saveAppSettings(this.value);
  }

  async setTheme(theme: ThemeMode): Promise<void> {
    await this.update({ theme });
  }

  async setSplitDirection(splitDirection: SplitDirection): Promise<void> {
    await this.update({ splitDirection });
  }

  async recordWorkspace(rootPath: string): Promise<void> {
    const recents = [
      rootPath,
      ...this.value.recentWorkspaces.filter((p) => p !== rootPath),
    ].slice(0, 10);
    await this.update({
      lastWorkspace: rootPath,
      recentWorkspaces: recents,
    });
  }

  async setWorkspaceEnvironment(rootPath: string, slug: string): Promise<void> {
    await this.update({
      activeEnvironments: {
        ...this.value.activeEnvironments,
        [rootPath]: slug,
      },
    });
  }
}

export const settingsStore = new SettingsStore();
