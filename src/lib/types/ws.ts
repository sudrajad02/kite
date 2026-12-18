import type { AuthConfig, HeaderPair, KeyValue } from "./common";

export interface WsConnectRequest {
  sessionId: string;
  url: string;
  headers: KeyValue[];
  subprotocols: string[];
  auth: AuthConfig;
  verifyTls: boolean;
  autoReconnect: boolean;
  reconnectDelayMs: number;
  workspaceRoot: string | null;
  envSlug: string | null;
  preRequestScript: string | null;
}

export type WsPayloadFormat = "text" | "json" | "binaryHex" | "binaryBase64";

export interface WsSendPayload {
  sessionId: string;
  format: WsPayloadFormat;
  payload: string;
  workspaceRoot: string | null;
  envSlug: string | null;
}

export type WsDirection = "sent" | "received";
export type WsFrameKind = "text" | "binary";

export type WsStreamEvent =
  | {
      type: "connected";
      sessionId: string;
      url: string;
      negotiatedProtocol: string | null;
      headers: HeaderPair[];
      timestampMs: number;
    }
  | {
      type: "message";
      sessionId: string;
      seq: number;
      direction: WsDirection;
      kind: WsFrameKind;
      text: string | null;
      binaryBase64: string | null;
      binaryHex: string | null;
      sizeBytes: number;
      timestampMs: number;
    }
  | {
      type: "pong";
      sessionId: string;
      latencyMs: number | null;
      payloadHex: string;
      timestampMs: number;
    }
  | {
      type: "reconnecting";
      sessionId: string;
      attempt: number;
      delayMs: number;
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
      code: number | null;
      reason: string;
      timestampMs: number;
    };
