import { invoke } from "@tauri-apps/api/core";
import type { EnvironmentData, EnvironmentSummary } from "$lib/types/environment";

export async function listEnvironments(workspaceRoot: string): Promise<EnvironmentSummary[]> {
  return invoke<EnvironmentSummary[]>("list_environments", { workspaceRoot });
}

export async function loadEnvironment(
  workspaceRoot: string,
  slug: string,
): Promise<EnvironmentData> {
  return invoke<EnvironmentData>("load_environment", { workspaceRoot, slug });
}

export async function saveEnvironment(
  workspaceRoot: string,
  env: EnvironmentData,
): Promise<EnvironmentData> {
  return invoke<EnvironmentData>("save_environment", { workspaceRoot, env });
}

export async function deleteEnvironment(workspaceRoot: string, slug: string): Promise<void> {
  return invoke<void>("delete_environment", { workspaceRoot, slug });
}
