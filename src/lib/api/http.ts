import { invoke } from "@tauri-apps/api/core";
import type { HttpRequestSpec, HttpResponse } from "$lib/types/http";

export async function sendHttpRequest(spec: HttpRequestSpec): Promise<HttpResponse> {
  return invoke<HttpResponse>("send_http_request", { spec });
}

export async function cancelHttpRequest(requestId: string): Promise<boolean> {
  return invoke<boolean>("cancel_http_request", { requestId });
}

export async function loadFullResponseFile(tempFilePath: string): Promise<string> {
  return invoke<string>("load_full_response_file", { tempFilePath });
}

export async function saveResponseFile(tempFilePath: string, destPath: string): Promise<number> {
  return invoke<number>("save_response_file", { tempFilePath, destPath });
}
