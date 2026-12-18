import type { KiteErrorPayload } from "$lib/types/common";

export function formatKiteError(err: unknown): string {
  if (typeof err === "string") return err;
  if (err && typeof err === "object") {
    const payload = err as Partial<KiteErrorPayload> & { message?: string };
    if (payload.message) {
      return payload.code ? `[${payload.code}] ${payload.message}` : payload.message;
    }
  }
  return "An unexpected error occurred";
}

export function isUntrustedWorkspaceError(err: unknown): boolean {
  if (err && typeof err === "object") {
    const payload = err as Partial<KiteErrorPayload>;
    return payload.code === "UNTRUSTED_WORKSPACE";
  }
  return false;
}
