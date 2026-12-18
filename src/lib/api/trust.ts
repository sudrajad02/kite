import { invoke } from "@tauri-apps/api/core";
import type { WorkspaceTrustStatus } from "$lib/types/script";

export async function getWorkspaceTrustStatus(
  workspaceRoot: string,
): Promise<WorkspaceTrustStatus> {
  return invoke<WorkspaceTrustStatus>("get_workspace_trust_status", { workspaceRoot });
}

export async function setWorkspaceTrust(
  workspaceRoot: string,
  trusted: boolean,
): Promise<WorkspaceTrustStatus> {
  return invoke<WorkspaceTrustStatus>("set_workspace_trust", { workspaceRoot, trusted });
}
