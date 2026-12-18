import { Channel, invoke } from "@tauri-apps/api/core";
import type { WsConnectRequest, WsSendPayload, WsStreamEvent } from "$lib/types/ws";

export async function wsConnect(
  req: WsConnectRequest,
  onEventCallback: (event: WsStreamEvent) => void,
): Promise<void> {
  const onEvent = new Channel<WsStreamEvent>();
  onEvent.onmessage = onEventCallback;
  return invoke<void>("ws_connect", { req, onEvent });
}

export async function wsSend(payload: WsSendPayload): Promise<void> {
  return invoke<void>("ws_send", { payload });
}

export async function wsPing(sessionId: string): Promise<void> {
  return invoke<void>("ws_ping", { sessionId });
}

export async function wsDisconnect(sessionId: string): Promise<boolean> {
  return invoke<boolean>("ws_disconnect", { sessionId });
}
