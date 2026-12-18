<script lang="ts">
  import {
    ArrowRight,
    BookmarkPlus,
    Code2,
    Columns2,
    Cookie,
    FileCode2,
    FolderOpen,
    Layers,
    Monitor,
    Moon,
    PanelLeft,
    Pencil,
    Plus,
    Save,
    Search,
    Settings,
    ShieldCheck,
    Sun,
    Terminal,
    Type,
    Upload,
    X,
  } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import { exportAsCurl, exportAsFetch } from "$lib/api/importer";
  import { environmentStore } from "$lib/stores/environment.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { trustStore } from "$lib/stores/trust.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";
  import type { WorkspaceTreeNode } from "$lib/types/workspace";

  interface Props {
    open: boolean;
    onClose: () => void;
    onOpenImport: () => void;
    onOpenEnvironments: () => void;
    onOpenCookies: () => void;
    onOpenSettings: () => void;
    onOpenRenameWorkspace: () => void;
    onToggleSidebar: () => void;
    onNotify: (msg: string) => void;
  }

  let {
    open,
    onClose,
    onOpenImport,
    onOpenEnvironments,
    onOpenCookies,
    onOpenSettings,
    onOpenRenameWorkspace,
    onToggleSidebar,
    onNotify,
  }: Props = $props();

  type PaletteCategory = "Action" | "Request" | "Tab" | "Environment" | "Workspace";

  interface PaletteItem {
    id: string;
    category: PaletteCategory;
    title: string;
    subtitle: string;
    shortcut?: string;
    badge?: string;
    keywords: string;
    run: () => unknown;
  }

  let query = $state<string>("");
  let selectedIndex = $state<number>(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);

  function flattenRequests(
    nodes: WorkspaceTreeNode[],
    acc: WorkspaceTreeNode[] = [],
  ): WorkspaceTreeNode[] {
    for (const node of nodes) {
      if (node.nodeType === "request") {
        acc.push(node);
      }
      if (node.children.length > 0) {
        flattenRequests(node.children, acc);
      }
    }
    return acc;
  }

  function folderBasename(dirPath: string): string {
    return dirPath.split(/[/\\]/).filter(Boolean).pop() ?? dirPath;
  }

  let allItems = $derived.by<PaletteItem[]>(() => {
    const items: PaletteItem[] = [];
    const activeTab = tabsStore.activeTab;

    items.push({
      id: "action:new-http",
      category: "Action",
      title: "New HTTP Request Tab",
      subtitle: "Open a blank HTTP request tab",
      shortcut: "Ctrl+T",
      keywords: "new http request tab create",
      run: () => tabsStore.createTab("http"),
    });

    items.push({
      id: "action:new-sse",
      category: "Action",
      title: "New SSE Stream Tab",
      subtitle: "Open a Server-Sent Events stream tab",
      keywords: "new sse server sent events stream tab",
      run: () => tabsStore.createTab("sse"),
    });

    items.push({
      id: "action:new-ws",
      category: "Action",
      title: "New WebSocket Tab",
      subtitle: "Open a WebSocket client tab",
      keywords: "new ws websocket socket tab",
      run: () => tabsStore.createTab("ws"),
    });

    if (activeTab) {
      items.push({
        id: "action:save",
        category: "Action",
        title: `Save Active Request (${activeTab.title})`,
        subtitle: activeTab.relPath ?? "Save request to workspace collections",
        shortcut: "Ctrl+S",
        keywords: "save request collection file",
        run: () => tabsStore.saveTabWithFeedback(activeTab.id),
      });
    }

    if (activeTab?.kind === "http") {
      if (activeTab.response && !activeTab.response.isBinary) {
        items.push({
          id: "action:save-example",
          category: "Action",
          title: "Save Active Response as Example",
          subtitle: `Save HTTP ${activeTab.response.status} response into "${activeTab.title}"`,
          keywords: "save example response snapshot mock yaml",
          run: () => {
            tabsStore.saveExampleModalTabId = activeTab.id;
          },
        });
      }

      items.push({
        id: "action:copy-curl",
        category: "Action",
        title: "Copy Active Request as cURL",
        subtitle: "Copies cURL command with secret redaction",
        keywords: "copy export curl cli shell",
        run: async () => {
          try {
            const res = await exportAsCurl(tabsStore.buildHttpRequestSpec(activeTab));
            await navigator.clipboard.writeText(res.code);
            onNotify(
              res.redactedSecrets
                ? "Copied cURL to clipboard (secrets redacted)"
                : "Copied cURL to clipboard",
            );
          } catch (err) {
            onNotify(`cURL export failed: ${formatKiteError(err)}`);
          }
        },
      });

      items.push({
        id: "action:copy-fetch",
        category: "Action",
        title: "Copy Active Request as JS fetch",
        subtitle: "Copies browser/Node fetch snippet with secret redaction",
        keywords: "copy export javascript js fetch",
        run: async () => {
          try {
            const res = await exportAsFetch(tabsStore.buildHttpRequestSpec(activeTab));
            await navigator.clipboard.writeText(res.code);
            onNotify(
              res.redactedSecrets
                ? "Copied JS fetch to clipboard (secrets redacted)"
                : "Copied JS fetch to clipboard",
            );
          } catch (err) {
            onNotify(`JS fetch export failed: ${formatKiteError(err)}`);
          }
        },
      });
    }

    if (workspaceStore.info) {
      items.push({
        id: "action:rename-workspace",
        category: "Workspace",
        title: `Rename Workspace (${workspaceStore.info.name})`,
        subtitle: "Change workspace display name in kite.yaml",
        keywords: "rename workspace name title kite.yaml",
        run: onOpenRenameWorkspace,
      });
    }

    items.push({
      id: "action:import",
      category: "Action",
      title: "Import cURL / Postman v2.1 / OpenAPI 3.x",
      subtitle: "Open import wizard for cURL, Postman collections, or OpenAPI specs",
      shortcut: "Ctrl+Shift+I",
      keywords: "import curl postman openapi swagger yaml json",
      run: onOpenImport,
    });

    items.push({
      id: "action:environments",
      category: "Action",
      title: "Manage Environments & Secrets",
      subtitle: "Edit {{variables}} and Git-safe secrets",
      keywords: "environment env variables secrets",
      run: onOpenEnvironments,
    });

    items.push({
      id: "action:cookies",
      category: "Action",
      title: "Open Cookie Jar",
      subtitle: "Inspect or clear stored workspace cookies",
      keywords: "cookies jar session",
      run: onOpenCookies,
    });

    if (trustStore.status) {
      items.push({
        id: "action:trust",
        category: "Action",
        title: trustStore.status.trusted
          ? "Workspace Trust Settings (Trusted)"
          : "Review & Trust Workspace for Scripts",
        subtitle: "Inspect QuickJS script sandbox rules",
        keywords: "trust security quickjs script sandbox",
        run: () => trustStore.openReviewModal(),
      });
    }

    items.push({
      id: "action:sidebar",
      category: "Action",
      title: "Toggle Sidebar",
      subtitle: "Show or hide the Collections & History sidebar",
      shortcut: "Ctrl+B",
      keywords: "sidebar toggle collapse panel collections history",
      run: onToggleSidebar,
    });

    items.push({
      id: "action:split",
      category: "Action",
      title: `Toggle Split Orientation (Current: ${settingsStore.value.splitDirection})`,
      subtitle: "Switch between horizontal and vertical request/response panes",
      keywords: "split layout horizontal vertical orientation pane",
      run: () =>
        settingsStore.setSplitDirection(
          settingsStore.value.splitDirection === "horizontal" ? "vertical" : "horizontal",
        ),
    });

    items.push({
      id: "action:theme-dark",
      category: "Action",
      title: "Theme: Dark",
      subtitle: "Switch UI theme to dark mode",
      keywords: "theme dark appearance color",
      run: () => settingsStore.setTheme("dark"),
    });

    items.push({
      id: "action:theme-light",
      category: "Action",
      title: "Theme: Light",
      subtitle: "Switch UI theme to light mode",
      keywords: "theme light appearance color",
      run: () => settingsStore.setTheme("light"),
    });

    items.push({
      id: "action:theme-system",
      category: "Action",
      title: "Theme: System",
      subtitle: "Follow OS dark/light preference",
      keywords: "theme system auto appearance",
      run: () => settingsStore.setTheme("system"),
    });

    items.push({
      id: "action:font-increase",
      category: "Action",
      title: `Increase Font Size (${settingsStore.fontSize}px)`,
      subtitle: "Make UI and code editor text larger",
      shortcut: "Ctrl+=",
      keywords: "font size text larger zoom increase",
      run: () => settingsStore.stepFontSize(1),
    });

    items.push({
      id: "action:font-decrease",
      category: "Action",
      title: `Decrease Font Size (${settingsStore.fontSize}px)`,
      subtitle: "Make UI and code editor text smaller",
      shortcut: "Ctrl+-",
      keywords: "font size text smaller zoom decrease",
      run: () => settingsStore.stepFontSize(-1),
    });

    items.push({
      id: "action:font-reset",
      category: "Action",
      title: "Reset Font Size",
      subtitle: "Restore default 13px font size",
      shortcut: "Ctrl+0",
      keywords: "font size text default reset",
      run: () => settingsStore.resetFontSize(),
    });

    items.push({
      id: "action:settings",
      category: "Action",
      title: "Application Settings",
      subtitle: "Configure timeout, TLS verification, and proxy",
      shortcut: "Ctrl+,",
      keywords: "settings preferences proxy tls timeout",
      run: onOpenSettings,
    });

    for (const tab of tabsStore.tabs) {
      items.push({
        id: `tab:${tab.id}`,
        category: "Tab",
        title: tab.title,
        subtitle: tab.url || tab.relPath || `Open ${tab.kind.toUpperCase()} tab`,
        badge: tab.kind === "http" ? tab.method : tab.kind.toUpperCase(),
        keywords: `tab ${tab.title} ${tab.url} ${tab.relPath ?? ""} ${tab.kind}`,
        run: () => tabsStore.selectTab(tab.id),
      });
    }

    if (environmentStore.activeSlug) {
      items.push({
        id: "env:none",
        category: "Environment",
        title: "Deactivate Environment (No Environment)",
        subtitle: `Currently active: ${environmentStore.activeSlug}`,
        keywords: "environment none clear deactivate",
        run: () => environmentStore.selectEnvironment(null),
      });
    }

    for (const env of environmentStore.summaries) {
      items.push({
        id: `env:${env.slug}`,
        category: "Environment",
        title: `Switch Environment: ${env.name}`,
        subtitle: `${env.variableCount} vars · ${env.secretCount} secrets (${env.slug})`,
        badge: environmentStore.activeSlug === env.slug ? "ACTIVE" : "ENV",
        keywords: `env environment ${env.name} ${env.slug}`,
        run: () => environmentStore.selectEnvironment(env.slug),
      });
    }

    for (const recentPath of settingsStore.value.recentWorkspaces) {
      if (recentPath === workspaceStore.rootPath) continue;
      items.push({
        id: `ws:${recentPath}`,
        category: "Workspace",
        title: `Switch Workspace: ${folderBasename(recentPath)}`,
        subtitle: recentPath,
        badge: "RECENT",
        keywords: `workspace recent switch ${folderBasename(recentPath)} ${recentPath}`,
        run: async () => {
          await workspaceStore.openFolder(recentPath);
          await tabsStore.onWorkspaceSwitched(recentPath);
        },
      });
    }

    for (const req of flattenRequests(workspaceStore.tree)) {
      items.push({
        id: `req:${req.relPath}`,
        category: "Request",
        title: req.name,
        subtitle: req.relPath,
        badge: (req.method ?? req.kind ?? "REQ").toUpperCase(),
        keywords: `request ${req.name} ${req.relPath} ${req.method ?? ""} ${req.kind ?? ""}`,
        run: () => tabsStore.openWorkspaceRequest(req.relPath),
      });
    }

    return items;
  });

  let filteredItems = $derived.by<PaletteItem[]>(() => {
    const terms = query
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean);
    if (terms.length === 0) return allItems.slice(0, 40);

    return allItems
      .filter((item) => {
        const haystack =
          `${item.category} ${item.title} ${item.subtitle} ${item.badge ?? ""} ${item.keywords}`.toLowerCase();
        return terms.every((t) => haystack.includes(t));
      })
      .slice(0, 50);
  });

  $effect(() => {
    if (open) {
      query = "";
      selectedIndex = 0;
      queueMicrotask(() => inputEl?.focus());
    }
  });

  $effect(() => {
    if (selectedIndex >= filteredItems.length) {
      selectedIndex = Math.max(0, filteredItems.length - 1);
    }
  });

  function scrollSelectedIntoView() {
    const el = listEl?.querySelector<HTMLElement>(`[data-palette-idx="${selectedIndex}"]`);
    el?.scrollIntoView({ block: "nearest" });
  }

  async function executeItem(item: PaletteItem) {
    onClose();
    await item.run();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!open) return;

    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
      return;
    }

    if (filteredItems.length === 0) return;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      selectedIndex = (selectedIndex + 1) % filteredItems.length;
      queueMicrotask(scrollSelectedIntoView);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      selectedIndex = (selectedIndex - 1 + filteredItems.length) % filteredItems.length;
      queueMicrotask(scrollSelectedIntoView);
    } else if (e.key === "Enter") {
      e.preventDefault();
      const item = filteredItems[selectedIndex];
      if (item) {
        void executeItem(item);
      }
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
    class="fixed inset-0 z-50 flex items-start justify-center bg-black/50 px-4 pt-[12vh]"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Command Palette"
      class="w-full max-w-2xl overflow-hidden rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[var(--shadow-modal)]"
    >
      <div class="flex items-center gap-2 border-b border-[var(--border-subtle)] px-3.5 py-2.5">
        <Search size={15} class="shrink-0 text-[var(--text-muted)]" />
        <input
          bind:this={inputEl}
          type="text"
          bind:value={query}
          oninput={() => (selectedIndex = 0)}
          placeholder="Search workspace requests, open tabs, environments, or commands..."
          class="w-full border-none bg-transparent text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-none focus:outline-none"
        />
        {#if query}
          <button
            type="button"
            onclick={() => {
              query = "";
              selectedIndex = 0;
              inputEl?.focus();
            }}
            class="rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
            title="Clear filter"
          >
            <X size={13} />
          </button>
        {/if}
        <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-1.5 py-0.5 font-mono-code text-[10px] text-[var(--text-muted)]">
          Esc
        </kbd>
      </div>

      <div bind:this={listEl} class="max-h-[55vh] overflow-y-auto p-1.5">
        {#if filteredItems.length === 0}
          <div class="px-3 py-8 text-center text-xs text-[var(--text-muted)]">
            No matching commands, requests, tabs, or environments.
          </div>
        {:else}
          {#each filteredItems as item, idx (item.id)}
            {@const active = idx === selectedIndex}
            <button
              type="button"
              data-palette-idx={idx}
              onmouseenter={() => (selectedIndex = idx)}
              onclick={() => void executeItem(item)}
              class="flex w-full items-center justify-between gap-3 rounded-md px-2.5 py-2 text-left transition-colors {active
                ? 'bg-[var(--accent-soft)] text-[var(--text-primary)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
            >
              <div class="flex min-w-0 items-center gap-2.5">
                <span class="shrink-0 text-[var(--text-muted)]">
                  {#if item.id.startsWith("action:new-")}
                    <Plus size={14} />
                  {:else if item.id === "action:save"}
                    <Save size={14} />
                  {:else if item.id === "action:save-example"}
                    <BookmarkPlus size={14} />
                  {:else if item.id === "action:rename-workspace"}
                    <Pencil size={14} />
                  {:else if item.id === "action:copy-curl"}
                    <Terminal size={14} />
                  {:else if item.id === "action:copy-fetch"}
                    <Code2 size={14} />
                  {:else if item.id === "action:import"}
                    <Upload size={14} />
                  {:else if item.id === "action:environments" || item.category === "Environment"}
                    <Layers size={14} />
                  {:else if item.id === "action:cookies"}
                    <Cookie size={14} />
                  {:else if item.id === "action:trust"}
                    <ShieldCheck size={14} />
                  {:else if item.id === "action:sidebar"}
                    <PanelLeft size={14} />
                  {:else if item.id === "action:split"}
                    <Columns2 size={14} />
                  {:else if item.id === "action:theme-dark"}
                    <Moon size={14} />
                  {:else if item.id === "action:theme-light"}
                    <Sun size={14} />
                  {:else if item.id === "action:theme-system"}
                    <Monitor size={14} />
                  {:else if item.id.startsWith("action:font-")}
                    <Type size={14} />
                  {:else if item.id === "action:settings"}
                    <Settings size={14} />
                  {:else if item.category === "Workspace"}
                    <FolderOpen size={14} />
                  {:else if item.category === "Tab"}
                    <ArrowRight size={14} />
                  {:else}
                    <FileCode2 size={14} />
                  {/if}
                </span>

                <div class="min-w-0">
                  <div class="flex items-center gap-2">
                    {#if item.badge}
                      <span class="rounded bg-[var(--bg-surface-2)] px-1.5 py-0.5 font-mono-code text-[10px] font-semibold text-[var(--text-primary)]">
                        {item.badge}
                      </span>
                    {/if}
                    <span class="truncate text-xs font-medium text-[var(--text-primary)]">
                      {item.title}
                    </span>
                  </div>
                  <div class="truncate text-[11px] text-[var(--text-muted)]">
                    {item.subtitle}
                  </div>
                </div>
              </div>

              <div class="flex shrink-0 items-center gap-2">
                <span class="rounded px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]">
                  {item.category}
                </span>
                {#if item.shortcut}
                  <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-1.5 py-0.5 font-mono-code text-[10px] text-[var(--text-muted)]">
                    {item.shortcut}
                  </kbd>
                {/if}
              </div>
            </button>
          {/each}
        {/if}
      </div>

      <div class="flex items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 py-1.5 text-[10px] text-[var(--text-muted)]">
        <span>↑↓ Navigate · Enter Run · Esc Close</span>
        <span>{filteredItems.length} shown</span>
      </div>
    </div>
  </div>
{/if}
