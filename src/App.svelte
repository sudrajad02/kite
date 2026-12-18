<script lang="ts">
  import { onMount } from "svelte";
  import { AlertCircle, CheckCircle2, FolderOpen, Info, Plus, ShieldAlert, Upload, X } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import HttpWorkspace from "$lib/components/http/HttpWorkspace.svelte";
  import Sidebar from "$lib/components/layout/Sidebar.svelte";
  import StatusBar from "$lib/components/layout/StatusBar.svelte";
  import TabBar from "$lib/components/layout/TabBar.svelte";
  import TopBar from "$lib/components/layout/TopBar.svelte";
  import CommandPaletteModal from "$lib/components/modals/CommandPaletteModal.svelte";
  import ConfirmModal from "$lib/components/modals/ConfirmModal.svelte";
  import ImportExportModal from "$lib/components/modals/ImportExportModal.svelte";
  import SaveExampleModal from "$lib/components/modals/SaveExampleModal.svelte";
  import SaveRequestModal from "$lib/components/modals/SaveRequestModal.svelte";
  import SettingsModal from "$lib/components/modals/SettingsModal.svelte";
  import SseWorkspace from "$lib/components/sse/SseWorkspace.svelte";
  import CookieJarModal from "$lib/components/workspace/CookieJarModal.svelte";
  import EnvironmentModal from "$lib/components/workspace/EnvironmentModal.svelte";
  import TrustWorkspaceModal from "$lib/components/workspace/TrustWorkspaceModal.svelte";
  import WsWorkspace from "$lib/components/ws/WsWorkspace.svelte";
  import { confirmStore } from "$lib/stores/confirm.svelte";
  import { cookiesStore } from "$lib/stores/cookies.svelte";
  import { historyStore } from "$lib/stores/history.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { trustStore } from "$lib/stores/trust.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";

  const SIDEBAR_COLLAPSED_KEY = "kite:sidebar-collapsed";

  function loadSidebarCollapsed(): boolean {
    if (typeof localStorage === "undefined") return false;
    try {
      return localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === "1";
    } catch {
      return false;
    }
  }

  let settingsOpen = $state<boolean>(false);
  let environmentsOpen = $state<boolean>(false);
  let cookiesOpen = $state<boolean>(false);
  let importOpen = $state<boolean>(false);
  let paletteOpen = $state<boolean>(false);
  let renameWorkspaceOpen = $state<boolean>(false);
  let sidebarCollapsed = $state<boolean>(loadSidebarCollapsed());

  let hasModalOpen = $derived(
    settingsOpen ||
      environmentsOpen ||
      cookiesOpen ||
      importOpen ||
      paletteOpen ||
      renameWorkspaceOpen ||
      trustStore.modalOpen ||
      tabsStore.saveModalTabId !== null ||
      tabsStore.saveExampleModalTabId !== null ||
      confirmStore.open,
  );

  function notify(msg: string) {
    toastStore.info(msg);
  }

  function toggleSidebar() {
    sidebarCollapsed = !sidebarCollapsed;
    try {
      localStorage.setItem(SIDEBAR_COLLAPSED_KEY, sidebarCollapsed ? "1" : "0");
    } catch {
      // ignore
    }
  }

  function folderBasename(dirPath: string): string {
    return dirPath.split(/[/\\]/).filter(Boolean).pop() ?? dirPath;
  }

  async function openRecentWorkspace(dir: string) {
    try {
      await workspaceStore.openFolder(dir);
      await tabsStore.onWorkspaceSwitched(dir);
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  onMount(async () => {
    settingsStore.initThemeWatcher();
    await settingsStore.load();
    await workspaceStore.bootstrap(settingsStore.value.lastWorkspace);
    await Promise.all([historyStore.refresh(), cookiesStore.refresh()]);
    const restored = await tabsStore.restoreWorkspaceSession(workspaceStore.rootPath);
    if (restored === 0 && tabsStore.tabs.length === 0) {
      tabsStore.createTab("http");
    }
  });

  function handleKeydown(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (!mod) return;

    const key = e.key.toLowerCase();
    const domDialogOpen =
      hasModalOpen ||
      (typeof document !== "undefined" &&
        Boolean(document.querySelector('[role="dialog"][aria-modal="true"]')));

    if (key === "k" && !e.shiftKey) {
      if (paletteOpen || !domDialogOpen) {
        e.preventDefault();
        paletteOpen = !paletteOpen;
      }
      return;
    }

    if (domDialogOpen) return;

    if (key === "b" && !e.shiftKey) {
      e.preventDefault();
      toggleSidebar();
    } else if (e.key === "=" || e.key === "+") {
      e.preventDefault();
      settingsStore.stepFontSize(1);
    } else if (e.key === "-") {
      e.preventDefault();
      settingsStore.stepFontSize(-1);
    } else if (e.key === "0") {
      e.preventDefault();
      settingsStore.resetFontSize();
    } else if (key === "i" && e.shiftKey) {
      e.preventDefault();
      importOpen = true;
    } else if (e.key === ",") {
      e.preventDefault();
      settingsOpen = true;
    } else if (e.key === "Tab") {
      e.preventDefault();
      tabsStore.cycleTab(e.shiftKey ? -1 : 1);
    } else if (key === "t") {
      e.preventDefault();
      tabsStore.createTab("http");
    } else if (key === "w") {
      if (tabsStore.activeTabId) {
        e.preventDefault();
        void tabsStore.requestCloseTab(tabsStore.activeTabId);
      }
    } else if (key === "s") {
      if (tabsStore.activeTabId) {
        e.preventDefault();
        void tabsStore.saveTabWithFeedback(tabsStore.activeTabId);
      }
    } else if (e.key === "Enter") {
      const tab = tabsStore.activeTab;
      if (!tab) return;
      e.preventDefault();
      if (tab.kind === "http") {
        void tabsStore.sendHttp(tab.id);
      } else if (tab.kind === "sse") {
        void tabsStore.toggleSseConnection(tab.id);
      } else if (tab.kind === "ws") {
        if (tab.status === "connected") {
          void tabsStore.sendWsMessage(tab.id);
        } else {
          void tabsStore.toggleWsConnection(tab.id);
        }
      }
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
  <TopBar
    sidebarOpen={!sidebarCollapsed}
    {renameWorkspaceOpen}
    onToggleSidebar={toggleSidebar}
    onOpenSettings={() => (settingsOpen = true)}
    onOpenEnvironments={() => (environmentsOpen = true)}
    onOpenCookies={() => (cookiesOpen = true)}
    onOpenImport={() => (importOpen = true)}
    onOpenPalette={() => (paletteOpen = true)}
    onOpenRenameWorkspace={() => (renameWorkspaceOpen = true)}
    onCloseRenameWorkspace={() => (renameWorkspaceOpen = false)}
  />

  {#if trustStore.status?.hasScripts && !trustStore.status.trusted && !trustStore.bannerDismissed}
    <div class="flex shrink-0 items-center justify-between gap-2 border-b border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-1.5 text-xs text-[var(--warning)]">
      <div class="flex items-center gap-2">
        <ShieldAlert size={14} class="shrink-0" />
        <span>
          This workspace contains QuickJS scripts. Scripts are blocked until you trust this workspace.
        </span>
      </div>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          onclick={() =>
            trustStore.openReviewModal(
              "Review sandbox limits and trust this workspace to execute scripts.",
            )}
          class="rounded bg-[var(--bg-surface)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--text-primary)] shadow-xs hover:bg-[var(--bg-hover)]"
        >
          Trust Workspace?
        </button>
        <button
          type="button"
          onclick={() => (trustStore.bannerDismissed = true)}
          title="Dismiss"
          class="rounded p-0.5 hover:bg-black/10"
        >
          <X size={13} />
        </button>
      </div>
    </div>
  {/if}

  <div class="flex min-h-0 flex-1 overflow-hidden">
    <Sidebar collapsed={sidebarCollapsed} />

    <main class="flex min-w-0 flex-1 flex-col overflow-hidden">
      <TabBar />

      <div class="min-h-0 flex-1 overflow-hidden">
        {#if !tabsStore.activeTab}
          <div class="flex h-full flex-col items-center justify-center gap-5 p-6 text-xs text-[var(--text-muted)]">
            <div class="text-center">
              <div class="text-sm font-semibold text-[var(--text-primary)]">No open request tabs</div>
              <p class="mt-1 text-[11.5px] text-[var(--text-muted)]">
                Create a request, import cURL / Postman / OpenAPI, or press <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 py-0.5 font-mono-code text-[10px]">Ctrl+K</kbd>
              </p>
            </div>

            <div class="flex flex-wrap items-center justify-center gap-2">
              <button
                type="button"
                onclick={() => tabsStore.createTab("http")}
                class="inline-flex items-center gap-1.5 rounded bg-[var(--accent)] px-3 py-1.5 font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
              >
                <Plus size={13} />
                New HTTP
              </button>
              <button
                type="button"
                onclick={() => tabsStore.createTab("sse")}
                class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              >
                New SSE
              </button>
              <button
                type="button"
                onclick={() => tabsStore.createTab("ws")}
                class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              >
                New WebSocket
              </button>
              <button
                type="button"
                onclick={() => (importOpen = true)}
                class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              >
                <Upload size={12} />
                Import
              </button>
            </div>

            {#if settingsStore.value.recentWorkspaces.length > 0}
              <div class="w-full max-w-md rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3">
                <div class="mb-2 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  Recent Workspaces
                </div>
                <div class="flex flex-col gap-1">
                  {#each settingsStore.value.recentWorkspaces.slice(0, 4) as recentPath (recentPath)}
                    <button
                      type="button"
                      onclick={() => void openRecentWorkspace(recentPath)}
                      class="flex items-center justify-between gap-2 rounded px-2 py-1.5 text-left hover:bg-[var(--bg-hover)]"
                    >
                      <span class="inline-flex min-w-0 items-center gap-2 font-medium text-[var(--text-primary)]">
                        <FolderOpen size={13} class="shrink-0 text-[var(--accent)]" />
                        <span class="truncate">{folderBasename(recentPath)}</span>
                      </span>
                      <span class="truncate font-mono-code text-[10px] text-[var(--text-muted)]" title={recentPath}>
                        {recentPath}
                      </span>
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
        {:else}
          {#key tabsStore.activeTab.id}
            {#if tabsStore.activeTab.kind === "http"}
              <HttpWorkspace tab={tabsStore.activeTab} onNotify={notify} />
            {:else if tabsStore.activeTab.kind === "sse"}
              <SseWorkspace tab={tabsStore.activeTab} onNotify={notify} />
            {:else}
              <WsWorkspace tab={tabsStore.activeTab} onNotify={notify} />
            {/if}
          {/key}
        {/if}
      </div>
    </main>
  </div>

  <StatusBar
    onOpenSettings={() => (settingsOpen = true)}
    onOpenPalette={() => (paletteOpen = true)}
  />
</div>

<SettingsModal open={settingsOpen} onClose={() => (settingsOpen = false)} />
<EnvironmentModal
  open={environmentsOpen}
  onClose={() => (environmentsOpen = false)}
  onNotify={(msg) => toastStore.success(msg)}
/>
<CookieJarModal open={cookiesOpen} onClose={() => (cookiesOpen = false)} />
<ImportExportModal
  open={importOpen}
  onClose={() => (importOpen = false)}
  onNotify={(msg) => toastStore.success(msg)}
/>
<CommandPaletteModal
  open={paletteOpen}
  onClose={() => (paletteOpen = false)}
  onOpenImport={() => (importOpen = true)}
  onOpenEnvironments={() => (environmentsOpen = true)}
  onOpenCookies={() => (cookiesOpen = true)}
  onOpenSettings={() => (settingsOpen = true)}
  onOpenRenameWorkspace={() => (renameWorkspaceOpen = true)}
  onToggleSidebar={toggleSidebar}
  onNotify={notify}
/>
<TrustWorkspaceModal />
<SaveRequestModal />
<SaveExampleModal />
<ConfirmModal />

{#if toastStore.message}
  <div
    role="status"
    class="fixed bottom-8 right-4 z-50 flex max-w-md items-center gap-2 rounded-md border px-3 py-2 text-xs shadow-[var(--shadow-modal)] {toastStore.variant === 'error'
      ? 'border-[var(--danger)]/50 bg-[var(--bg-surface)] text-[var(--danger)]'
      : toastStore.variant === 'success'
        ? 'border-[var(--success)]/50 bg-[var(--bg-surface)] text-[var(--success)]'
        : 'border-[var(--border-strong)] bg-[var(--bg-surface)] text-[var(--text-primary)]'}"
  >
    {#if toastStore.variant === "error"}
      <AlertCircle size={14} class="shrink-0" />
    {:else if toastStore.variant === "success"}
      <CheckCircle2 size={14} class="shrink-0" />
    {:else}
      <Info size={14} class="shrink-0 text-[var(--accent)]" />
    {/if}
    <span class="min-w-0 flex-1 text-[var(--text-primary)]">{toastStore.message}</span>
    <button
      type="button"
      onclick={() => toastStore.dismiss()}
      aria-label="Dismiss notification"
      class="shrink-0 rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <X size={12} />
    </button>
  </div>
{/if}
