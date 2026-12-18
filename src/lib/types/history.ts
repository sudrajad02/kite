import type { RequestKind } from "./common";

export interface HistoryEntry {
  id: string;
  timestampMs: number;
  kind: RequestKind;
  method: string | null;
  url: string;
  status: number | null;
  durationMs: number | null;
  sizeBytes: number | null;
  requestSnapshotJson: string;
  responseMetaJson: string | null;
}

export interface HistoryQuery {
  search: string | null;
  kind: RequestKind | null;
  limit: number | null;
}
