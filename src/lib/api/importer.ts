import { invoke } from "@tauri-apps/api/core";
import type { HttpRequestSpec } from "$lib/types/http";
import type { CodeExportResult, ImportSummary } from "$lib/types/importer";
import type { RequestDocument } from "$lib/types/workspace";

export async function parseCurlCommand(curl: string): Promise<RequestDocument> {
  return invoke<RequestDocument>("parse_curl_command", { curl });
}

export async function exportAsCurl(spec: HttpRequestSpec): Promise<CodeExportResult> {
  return invoke<CodeExportResult>("export_as_curl", { spec });
}

export async function exportAsFetch(spec: HttpRequestSpec): Promise<CodeExportResult> {
  return invoke<CodeExportResult>("export_as_fetch", { spec });
}

export async function importPostmanFile(
  workspaceRoot: string,
  filePath: string,
  targetFolder?: string | null,
): Promise<ImportSummary> {
  return invoke<ImportSummary>("import_postman_file", {
    workspaceRoot,
    filePath,
    targetFolder: targetFolder?.trim() ? targetFolder.trim() : null,
  });
}

export async function importOpenapiFile(
  workspaceRoot: string,
  filePath: string,
  targetFolder?: string | null,
): Promise<ImportSummary> {
  return invoke<ImportSummary>("import_openapi_file", {
    workspaceRoot,
    filePath,
    targetFolder: targetFolder?.trim() ? targetFolder.trim() : null,
  });
}
