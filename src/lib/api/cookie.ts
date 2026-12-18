import { invoke } from "@tauri-apps/api/core";
import type { CookieRecord } from "$lib/types/cookie";

export async function listCookies(domainFilter: string | null = null): Promise<CookieRecord[]> {
  return invoke<CookieRecord[]>("list_cookies", { domainFilter });
}

export async function upsertCookie(cookie: CookieRecord): Promise<void> {
  return invoke<void>("upsert_cookie", { cookie });
}

export async function deleteCookie(id: string): Promise<void> {
  return invoke<void>("delete_cookie", { id });
}

export async function clearCookies(domain: string | null = null): Promise<void> {
  return invoke<void>("clear_cookies", { domain });
}
