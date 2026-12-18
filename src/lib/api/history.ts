import { invoke } from "@tauri-apps/api/core";
import type { HistoryEntry, HistoryQuery } from "$lib/types/history";

export async function listHistory(query: HistoryQuery): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("list_history", { query });
}

export async function getHistoryEntry(id: string): Promise<HistoryEntry | null> {
  return invoke<HistoryEntry | null>("get_history_entry", { id });
}

export async function deleteHistoryEntry(id: string): Promise<void> {
  return invoke<void>("delete_history_entry", { id });
}

export async function clearHistory(): Promise<void> {
  return invoke<void>("clear_history");
}
