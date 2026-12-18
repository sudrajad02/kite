import { invoke } from "@tauri-apps/api/core";
import type { AppSettings } from "$lib/types/settings";

export async function getAppSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_app_settings");
}

export async function saveAppSettings(settings: AppSettings): Promise<void> {
  return invoke<void>("save_app_settings", { settings });
}
