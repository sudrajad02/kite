import {
  clearHistory as apiClearHistory,
  deleteHistoryEntry,
  listHistory,
} from "$lib/api/history";
import { formatKiteError } from "$lib/api/errors";
import type { RequestKind } from "$lib/types/common";
import type { HistoryEntry } from "$lib/types/history";

class HistoryStore {
  entries = $state<HistoryEntry[]>([]);
  search = $state<string>("");
  kindFilter = $state<RequestKind | null>(null);
  loading = $state<boolean>(false);
  error = $state<string | null>(null);

  async refresh(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      this.entries = await listHistory({
        search: this.search.trim() || null,
        kind: this.kindFilter,
        limit: 200,
      });
    } catch (err) {
      this.error = formatKiteError(err);
    } finally {
      this.loading = false;
    }
  }

  async remove(id: string): Promise<void> {
    await deleteHistoryEntry(id);
    this.entries = this.entries.filter((e) => e.id !== id);
  }

  async clear(): Promise<void> {
    await apiClearHistory();
    this.entries = [];
  }
}

export const historyStore = new HistoryStore();
