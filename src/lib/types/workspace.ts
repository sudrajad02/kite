import type { AuthConfig, BodyConfig, HeaderPair, KeyValue, RequestKind } from "./common";
import type { ScriptConfig } from "./script";
import type { WsPayloadFormat } from "./ws";

export type WorkspaceNodeKind = "folder" | "request";

export interface WorkspaceExampleSummary {
  name: string;
  status: number;
}

export interface WorkspaceTreeNode {
  nodeType: WorkspaceNodeKind;
  relPath: string;
  name: string;
  kind: RequestKind | null;
  method: string | null;
  children: WorkspaceTreeNode[];
  examples?: WorkspaceExampleSummary[];
}

export interface WorkspaceInfo {
  rootPath: string;
  name: string;
  environments: string[];
  tree: WorkspaceTreeNode[];
}

export interface HttpRequestData {
  method: string;
  url: string;
  params: KeyValue[];
  headers: KeyValue[];
  auth: AuthConfig;
  body: BodyConfig;
  timeoutMs: number;
  verifyTls: boolean;
  followRedirects: boolean;
  useCookieJar: boolean;
}

export interface SseConfigData {
  autoReconnect: boolean;
  retryMs: number;
  lastEventId: string | null;
}

export interface WsPresetData {
  name: string;
  format: WsPayloadFormat;
  payload: string;
}

export interface WsRequestData {
  url: string;
  headers: KeyValue[];
  subprotocols: string[];
  auth: AuthConfig;
  verifyTls: boolean;
  autoReconnect: boolean;
  reconnectDelayMs: number;
  presets: WsPresetData[];
}

export interface ResponseExample {
  id: string;
  name: string;
  status: number;
  statusText: string;
  headers: HeaderPair[];
  contentType: string | null;
  body: string;
  createdAtMs: number;
}

export interface RequestDocument {
  version: number;
  kind: RequestKind;
  name: string;
  http: HttpRequestData | null;
  sse: SseConfigData | null;
  ws: WsRequestData | null;
  scripts: ScriptConfig | null;
  examples?: ResponseExample[];
}
