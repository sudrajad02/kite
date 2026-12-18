import { invoke } from "@tauri-apps/api/core";
import type { RequestDocument, WorkspaceInfo, WorkspaceTreeNode } from "$lib/types/workspace";

export async function getDefaultWorkspace(): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("get_default_workspace");
}

export async function initWorkspace(dir: string, name: string): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("init_workspace", { dir, name });
}

export async function openWorkspace(dir: string): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("open_workspace", { dir });
}

export async function renameWorkspace(dir: string, newName: string): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("rename_workspace", { dir, newName });
}

export async function listWorkspaceTree(dir: string): Promise<WorkspaceTreeNode[]> {
  return invoke<WorkspaceTreeNode[]>("list_workspace_tree", { dir });
}

export async function loadRequestFile(
  workspaceRoot: string,
  relPath: string,
): Promise<RequestDocument> {
  return invoke<RequestDocument>("load_request_file", { workspaceRoot, relPath });
}

export async function saveRequestFile(
  workspaceRoot: string,
  relPath: string,
  doc: RequestDocument,
): Promise<void> {
  return invoke<void>("save_request_file", { workspaceRoot, relPath, doc });
}

export async function createWorkspaceFolder(
  workspaceRoot: string,
  relPath: string,
): Promise<void> {
  return invoke<void>("create_workspace_folder", { workspaceRoot, relPath });
}

export async function deleteWorkspaceEntry(
  workspaceRoot: string,
  relPath: string,
): Promise<void> {
  return invoke<void>("delete_workspace_entry", { workspaceRoot, relPath });
}

export async function renameWorkspaceEntry(
  workspaceRoot: string,
  oldRelPath: string,
  newRelPath: string,
): Promise<void> {
  return invoke<void>("rename_workspace_entry", { workspaceRoot, oldRelPath, newRelPath });
}

export async function moveWorkspaceEntry(
  workspaceRoot: string,
  sourceRelPath: string,
  targetFolderRelPath: string,
  targetIndex: number | null,
): Promise<string> {
  return invoke<string>("move_workspace_entry", {
    workspaceRoot,
    sourceRelPath,
    targetFolderRelPath,
    targetIndex,
  });
}

export async function exportTextFile(destPath: string, content: string): Promise<number> {
  return invoke<number>("export_text_file", { destPath, content });
}
