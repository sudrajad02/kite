import type { ProxyConfig } from "./common";

export type ThemeMode = "dark" | "light" | "system";
export type SplitDirection = "horizontal" | "vertical";

export interface AppSettings {
  theme: ThemeMode;
  splitDirection: SplitDirection;
  defaultTimeoutMs: number;
  defaultVerifyTls: boolean;
  proxy: ProxyConfig;
  recentWorkspaces: string[];
  lastWorkspace: string | null;
  activeEnvironments: Record<string, string>;
}
