import type { AuthConfig, BodyConfig, HeaderPair, KeyValue, ProxyConfig } from "./common";

export interface SseConnectRequest {
  sessionId: string;
  method: string;
  url: string;
  params: KeyValue[];
  headers: KeyValue[];
  auth: AuthConfig;
  body: BodyConfig;
  verifyTls: boolean;
  proxy: ProxyConfig;
  autoReconnect: boolean;
  retryMs: number;
  lastEventId: string | null;
  workspaceRoot: string | null;
  envSlug: string | null;
  preRequestScript: string | null;
}

export type SseStreamEvent =
  | {
      type: "connected";
      sessionId: string;
      status: number;
      headers: HeaderPair[];
      timestampMs: number;
    }
  | {
      type: "event";
      sessionId: string;
      seq: number;
      id: string | null;
      event: string;
      data: string;
      retry: number | null;
      timestampMs: number;
    }
  | {
      type: "reconnecting";
      sessionId: string;
      attempt: number;
      delayMs: number;
      lastEventId: string | null;
      reason: string;
      timestampMs: number;
    }
  | {
      type: "error";
      sessionId: string;
      message: string;
      timestampMs: number;
    }
  | {
      type: "closed";
      sessionId: string;
      reason: string;
      timestampMs: number;
    };
