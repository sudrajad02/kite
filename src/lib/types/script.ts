export interface ScriptConfig {
  preRequest: string | null;
  postResponse: string | null;
}

export type ScriptPhase = "preRequest" | "postResponse";

export type ScriptLogLevel = "log" | "info" | "warn" | "error";

export interface ScriptConsoleEntry {
  level: ScriptLogLevel;
  message: string;
  timestampMs: number;
  phase: ScriptPhase;
}

export interface TestAssertionResult {
  name: string;
  passed: boolean;
  error: string | null;
  durationMs: number;
}

export interface ScriptExecutionReport {
  preRequestRan: boolean;
  postResponseRan: boolean;
  console: ScriptConsoleEntry[];
  tests: TestAssertionResult[];
  error: string | null;
  durationMs: number;
  envUpdatesCount: number;
}

export interface WorkspaceTrustStatus {
  workspaceRoot: string;
  trusted: boolean;
  hasScripts: boolean;
  trustedAtMs: number | null;
}
