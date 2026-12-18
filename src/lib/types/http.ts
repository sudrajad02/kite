import type { AuthConfig, BodyConfig, HeaderPair, KeyValue, ProxyConfig } from "./common";
import type { CookieRecord } from "./cookie";
import type { ScriptConfig, ScriptExecutionReport } from "./script";

export interface HttpRequestSpec {
  requestId: string;
  method: string;
  url: string;
  params: KeyValue[];
  headers: KeyValue[];
  auth: AuthConfig;
  body: BodyConfig;
  timeoutMs: number;
  verifyTls: boolean;
  followRedirects: boolean;
  proxy: ProxyConfig;
  useCookieJar: boolean;
  workspaceRoot: string | null;
  envSlug: string | null;
  scripts: ScriptConfig | null;
}

export interface HttpTiming {
  ttfbMs: number;
  downloadMs: number;
  totalMs: number;
}

export interface HttpResponse {
  status: number;
  statusText: string;
  httpVersion: string;
  headers: HeaderPair[];
  contentType: string | null;
  bodyText: string;
  isBinary: boolean;
  sizeBytes: number;
  isTruncated: boolean;
  previewBytes: number;
  tempFilePath: string | null;
  timing: HttpTiming;
  finalUrl: string;
  sentCookies: CookieRecord[];
  receivedCookies: CookieRecord[];
  scriptReport: ScriptExecutionReport | null;
}
