import {
  deleteEnvironment as apiDeleteEnv,
  listEnvironments,
  loadEnvironment,
  saveEnvironment as apiSaveEnv,
} from "$lib/api/environment";
import { formatKiteError } from "$lib/api/errors";
import type { EnvironmentData, EnvironmentSummary } from "$lib/types/environment";
import { slugifyFilename } from "$lib/utils/format";
import { settingsStore } from "./settings.svelte";

export interface ResolvedVarEntry {
  value: string;
  isSecret: boolean;
}

class EnvironmentStore {
  summaries = $state<EnvironmentSummary[]>([]);
  activeSlug = $state<string | null>(null);
  activeEnv = $state<EnvironmentData | null>(null);
  workspaceRoot = $state<string | null>(null);
  loading = $state<boolean>(false);
  error = $state<string | null>(null);

  variableMap = $derived.by<Record<string, ResolvedVarEntry>>(() => {
    const map: Record<string, ResolvedVarEntry> = {};
    if (!this.activeEnv) return map;
    for (const v of this.activeEnv.variables) {
      const k = v.key.trim();
      if (k) {
        map[k] = { value: v.value, isSecret: v.isSecret };
      }
    }
    return map;
  });

  async loadForWorkspace(rootPath: string | null): Promise<void> {
    this.workspaceRoot = rootPath;
    if (!rootPath) {
      this.summaries = [];
      this.activeSlug = null;
      this.activeEnv = null;
      return;
    }

    this.loading = true;
    this.error = null;
    try {
      const list = await listEnvironments(rootPath);
      this.summaries = list;
      const savedSlug = settingsStore.value.activeEnvironments[rootPath] ?? null;
      if (savedSlug && list.some((e) => e.slug === savedSlug)) {
        await this.selectEnvironment(savedSlug, false);
      } else if (list.length > 0 && savedSlug === null) {
        // Leave null if user explicitly selected "No Environment" or pick first on fresh workspace
        const hasEntry = Object.prototype.hasOwnProperty.call(
          settingsStore.value.activeEnvironments,
          rootPath,
        );
        if (!hasEntry) {
          await this.selectEnvironment(list[0].slug, true);
        } else {
          this.activeSlug = null;
          this.activeEnv = null;
        }
      } else {
        this.activeSlug = null;
        this.activeEnv = null;
      }
    } catch (err) {
      this.error = formatKiteError(err);
    } finally {
      this.loading = false;
    }
  }

  async selectEnvironment(slug: string | null, persist = true): Promise<void> {
    const root = this.workspaceRoot;
    if (!root) return;

    if (!slug) {
      this.activeSlug = null;
      this.activeEnv = null;
      if (persist) {
        await settingsStore.setWorkspaceEnvironment(root, "");
      }
      return;
    }

    this.loading = true;
    this.error = null;
    try {
      const loaded = await loadEnvironment(root, slug);
      this.activeSlug = loaded.slug;
      this.activeEnv = loaded;
      if (persist) {
        await settingsStore.setWorkspaceEnvironment(root, loaded.slug);
      }
    } catch (err) {
      this.error = formatKiteError(err);
    } finally {
      this.loading = false;
    }
  }

  async loadEnvironmentBySlug(slug: string): Promise<EnvironmentData | null> {
    const root = this.workspaceRoot;
    if (!root) return null;
    return loadEnvironment(root, slug);
  }

  async saveEnvironment(env: EnvironmentData): Promise<EnvironmentData | null> {
    const root = this.workspaceRoot;
    if (!root) return null;
    const saved = await apiSaveEnv(root, env);
    this.summaries = await listEnvironments(root);
    if (this.activeSlug === saved.slug) {
      this.activeEnv = saved;
    }
    return saved;
  }

  async createEnvironment(name: string, customSlug?: string): Promise<EnvironmentData | null> {
    const root = this.workspaceRoot;
    if (!root) return null;
    const slug = slugifyFilename(customSlug?.trim() || name);
    const saved = await apiSaveEnv(root, {
      slug,
      name: name.trim() || slug,
      variables: [],
    });
    this.summaries = await listEnvironments(root);
    await this.selectEnvironment(saved.slug, true);
    return saved;
  }

  async deleteEnvironment(slug: string): Promise<void> {
    const root = this.workspaceRoot;
    if (!root) return;
    await apiDeleteEnv(root, slug);
    this.summaries = await listEnvironments(root);
    if (this.activeSlug === slug) {
      const nextSlug = this.summaries[0]?.slug ?? null;
      await this.selectEnvironment(nextSlug, true);
    }
  }
}

export const environmentStore = new EnvironmentStore();
