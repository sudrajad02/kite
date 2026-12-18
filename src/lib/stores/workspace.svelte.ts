import {
  createWorkspaceFolder,
  deleteWorkspaceEntry,
  getDefaultWorkspace,
  initWorkspace,
  listWorkspaceTree,
  moveWorkspaceEntry,
  openWorkspace,
  renameWorkspace,
  renameWorkspaceEntry,
} from "$lib/api/workspace";
import { formatKiteError } from "$lib/api/errors";
import type { WorkspaceInfo, WorkspaceTreeNode } from "$lib/types/workspace";
import { environmentStore } from "./environment.svelte";
import { settingsStore } from "./settings.svelte";
import { trustStore } from "./trust.svelte";

class WorkspaceStore {
  info = $state<WorkspaceInfo | null>(null);
  loading = $state<boolean>(false);
  error = $state<string | null>(null);

  tree = $derived<WorkspaceTreeNode[]>(this.info?.tree ?? []);
  rootPath = $derived<string | null>(this.info?.rootPath ?? null);

  async bootstrap(lastWorkspacePath: string | null): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      if (lastWorkspacePath) {
        try {
          const opened = await openWorkspace(lastWorkspacePath);
          this.info = opened;
          await Promise.all([
            environmentStore.loadForWorkspace(opened.rootPath),
            trustStore.loadForWorkspace(opened.rootPath),
          ]);
          return;
        } catch {
          // Fallback to default seeded workspace if last path is no longer valid.
        }
      }
      const def = await getDefaultWorkspace();
      this.info = def;
      await settingsStore.recordWorkspace(def.rootPath);
      await Promise.all([
        environmentStore.loadForWorkspace(def.rootPath),
        trustStore.loadForWorkspace(def.rootPath),
      ]);
    } catch (err) {
      this.error = formatKiteError(err);
    } finally {
      this.loading = false;
    }
  }

  async openFolder(dir: string): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const opened = await openWorkspace(dir);
      this.info = opened;
      await settingsStore.recordWorkspace(opened.rootPath);
      await Promise.all([
        environmentStore.loadForWorkspace(opened.rootPath),
        trustStore.loadForWorkspace(opened.rootPath),
      ]);
    } catch (err) {
      this.error = formatKiteError(err);
      throw err;
    } finally {
      this.loading = false;
    }
  }

  async createNew(dir: string, name: string): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const created = await initWorkspace(dir, name);
      this.info = created;
      await settingsStore.recordWorkspace(created.rootPath);
      await Promise.all([
        environmentStore.loadForWorkspace(created.rootPath),
        trustStore.loadForWorkspace(created.rootPath),
      ]);
    } catch (err) {
      this.error = formatKiteError(err);
      throw err;
    } finally {
      this.loading = false;
    }
  }

  async refreshTree(): Promise<void> {
    if (!this.info) return;
    try {
      const tree = await listWorkspaceTree(this.info.rootPath);
      this.info = { ...this.info, tree };
      await trustStore.loadForWorkspace(this.info.rootPath);
    } catch (err) {
      this.error = formatKiteError(err);
    }
  }

  async createFolder(relPath: string): Promise<void> {
    if (!this.info) return;
    await createWorkspaceFolder(this.info.rootPath, relPath);
    await this.refreshTree();
  }

  async deleteEntry(relPath: string): Promise<void> {
    if (!this.info) return;
    await deleteWorkspaceEntry(this.info.rootPath, relPath);
    await this.refreshTree();
  }

  async renameEntry(oldRelPath: string, newRelPath: string): Promise<void> {
    if (!this.info) return;
    await renameWorkspaceEntry(this.info.rootPath, oldRelPath, newRelPath);
    await this.refreshTree();
  }

  async moveEntry(
    sourceRelPath: string,
    targetFolderRelPath: string,
    targetIndex: number | null,
  ): Promise<string> {
    if (!this.info) return sourceRelPath;
    const newRelPath = await moveWorkspaceEntry(
      this.info.rootPath,
      sourceRelPath,
      targetFolderRelPath,
      targetIndex,
    );
    await this.refreshTree();
    return newRelPath;
  }

  async renameCurrent(newName: string): Promise<void> {
    if (!this.info) return;
    const updated = await renameWorkspace(this.info.rootPath, newName);
    this.info = updated;
  }

  collectFolderPaths(nodes: WorkspaceTreeNode[] = this.tree): string[] {
    const out: string[] = [];
    for (const node of nodes) {
      if (node.nodeType === "folder") {
        out.push(node.relPath);
        out.push(...this.collectFolderPaths(node.children));
      }
    }
    return out;
  }

  collectAllRelPaths(nodes: WorkspaceTreeNode[] = this.tree): Set<string> {
    const out = new Set<string>();
    for (const node of nodes) {
      out.add(node.relPath.toLowerCase());
      if (node.children.length > 0) {
        for (const child of this.collectAllRelPaths(node.children)) {
          out.add(child);
        }
      }
    }
    return out;
  }
}

export const workspaceStore = new WorkspaceStore();
