export interface ImportSummary {
  sourceName: string;
  importedRequests: number;
  createdFolders: number;
  skipped: string[];
  targetFolder: string;
}

export interface CodeExportResult {
  code: string;
  redactedSecrets: boolean;
}
