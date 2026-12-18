import { Channel, invoke } from "@tauri-apps/api/core";
import type { SseConnectRequest, SseStreamEvent } from "$lib/types/sse";

export async function sseConnect(
  req: SseConnectRequest,
  onEventCallback: (event: SseStreamEvent) => void,
): Promise<void> {
  const onEvent = new Channel<SseStreamEvent>();
  onEvent.onmessage = onEventCallback;
  return invoke<void>("sse_connect", { req, onEvent });
}

export async function sseDisconnect(sessionId: string): Promise<boolean> {
  return invoke<boolean>("sse_disconnect", { sessionId });
}
