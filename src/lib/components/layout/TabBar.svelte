<script lang="ts">
  import { ChevronDown, Copy, Pin, Plus, Save, X } from "lucide-svelte";
  import { tabsStore, type RequestTab } from "$lib/stores/tabs.svelte";
  import { deriveTabDisplayTitle, methodBadgeColor } from "$lib/utils/format";

  let showNewMenu = $state<boolean>(false);
  let contextMenu = $state<{ tabId: string; x: number; y: number } | null>(null);

  function tabBadge(tab: RequestTab): string {
    if (tab.kind === "http") return tab.method || "HTTP";
    if (tab.kind === "sse") return "SSE";
    return "WS";
  }

  function isTabLive(tab: RequestTab): boolean {
    if (tab.kind === "http") return tab.sending;
    return (
      tab.status === "connected" ||
      tab.status === "connecting" ||
      tab.status === "reconnecting"
    );
  }

  function openContextMenu(e: MouseEvent, tabId: string) {
    e.preventDefault();
    showNewMenu = false;
    contextMenu = {
      tabId,
      x: Math.min(e.clientX, window.innerWidth - 190),
      y: Math.min(e.clientY, window.innerHeight - 170),
    };
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      if (showNewMenu) showNewMenu = false;
      if (contextMenu) contextMenu = null;
    }
  }
  function runMenuAction(action: (tabId: string) => void) {
    if (!contextMenu) return;
    const tabId = contextMenu.tabId;
    contextMenu = null;
    action(tabId);
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="flex h-9 shrink-0 items-end justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-app)] px-2">
  <div class="no-scrollbar flex min-w-0 flex-1 items-end gap-1 overflow-x-auto pt-1">
    {#each tabsStore.tabs as tab (tab.id)}
      {@const active = tab.id === tabsStore.activeTabId}
      {@const displayTitle = deriveTabDisplayTitle(tab.title, tab.relPath, tab.url)}
      <div
        role="tab"
        tabindex="0"
        aria-selected={active}
        title={tab.isPreview
          ? `${tab.relPath ?? (tab.url || tab.title)} (Preview — double-click to keep open)`
          : (tab.relPath ?? (tab.url || tab.title))}
        onclick={() => tabsStore.selectTab(tab.id)}
        ondblclick={() => tabsStore.pinTab(tab.id)}
        onauxclick={(e) => {
          if (e.button === 1) {
            e.preventDefault();
            void tabsStore.requestCloseTab(tab.id);
          }
        }}
        oncontextmenu={(e) => openContextMenu(e, tab.id)}
        onkeydown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            tabsStore.selectTab(tab.id);
          }
        }}
        class="group relative flex max-w-[220px] shrink-0 cursor-pointer items-center gap-1.5 px-2.5 text-xs transition-colors {active
          ? 'z-10 -mb-px h-[31px] rounded-t-md border border-b-0 border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-primary)] font-medium'
          : 'mb-1 h-[26px] rounded-md border border-transparent text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
      >
        <span class="font-mono-code text-[10px] font-bold uppercase {methodBadgeColor(tabBadge(tab))}">
          {tabBadge(tab)}
        </span>
        {#if isTabLive(tab)}
          <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--success)] animate-pulse"></span>
        {/if}
        <span class="truncate {tab.isPreview ? 'italic' : ''}">{displayTitle}</span>
        {#if tab.dirty}
          <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--warning)]" title="Unsaved changes"></span>
        {/if}
        <button
          type="button"
          title="Close tab (Ctrl+W)"
          onclick={(e) => {
            e.stopPropagation();
            void tabsStore.requestCloseTab(tab.id);
          }}
          class="ml-0.5 rounded p-0.5 text-[var(--text-muted)] opacity-50 transition-opacity hover:bg-[var(--bg-surface-3)] hover:text-[var(--text-primary)] group-hover:opacity-100"
        >
          <X size={12} />
        </button>
      </div>
    {/each}
  </div>

  <div class="relative my-auto ml-1.5 shrink-0">
    <div class="flex items-center">
      <button
        type="button"
        onclick={() => tabsStore.createTab("http")}
        title="New HTTP Tab (Ctrl+T)"
        class="inline-flex h-7 items-center gap-1 rounded-l-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Plus size={13} />
        New
      </button>
      <button
        type="button"
        onclick={() => (showNewMenu = !showNewMenu)}
        aria-label="Choose new tab protocol"
        class="inline-flex h-7 items-center rounded-r-md border border-l-0 border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
      >
        <ChevronDown size={12} />
      </button>
    </div>

    {#if showNewMenu}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="fixed inset-0 z-30"
        onclick={() => (showNewMenu = false)}
        onkeydown={() => {}}
      ></div>
      <div class="absolute right-0 top-8 z-40 w-44 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-modal)]">
        <button
          type="button"
          onclick={() => {
            tabsStore.createTab("http");
            showNewMenu = false;
          }}
          class="flex w-full items-center justify-between rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
        >
          <span>HTTP Request</span>
          <span class="font-mono-code text-[10px] font-bold {methodBadgeColor('GET')}">HTTP</span>
        </button>
        <button
          type="button"
          onclick={() => {
            tabsStore.createTab("sse");
            showNewMenu = false;
          }}
          class="flex w-full items-center justify-between rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
        >
          <span>SSE Stream</span>
          <span class="font-mono-code text-[10px] font-bold {methodBadgeColor('SSE')}">SSE</span>
        </button>
        <button
          type="button"
          onclick={() => {
            tabsStore.createTab("ws");
            showNewMenu = false;
          }}
          class="flex w-full items-center justify-between rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
        >
          <span>WebSocket</span>
          <span class="font-mono-code text-[10px] font-bold {methodBadgeColor('WS')}">WS</span>
        </button>
      </div>
    {/if}
  </div>
</div>

{#if contextMenu}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-40"
    onclick={() => (contextMenu = null)}
    oncontextmenu={(e) => {
      e.preventDefault();
      contextMenu = null;
    }}
    onkeydown={() => {}}
  ></div>
  <div
    style="left: {contextMenu.x}px; top: {contextMenu.y}px;"
    class="fixed z-50 w-44 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 text-xs shadow-[var(--shadow-modal)]"
  >
    {#if tabsStore.tabs.find((t) => t.id === contextMenu?.tabId)?.isPreview}
      <button
        type="button"
        onclick={() => runMenuAction((tabId) => tabsStore.pinTab(tabId))}
        class="flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <Pin size={12} />
        Keep Open
      </button>
    {/if}
    <button
      type="button"
      onclick={() => runMenuAction((tabId) => void tabsStore.saveTabWithFeedback(tabId))}
      class="flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
    >
      <Save size={12} />
      Save Request
    </button>
    <button
      type="button"
      onclick={() => runMenuAction((tabId) => tabsStore.duplicateTab(tabId))}
      class="flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
    >
      <Copy size={12} />
      Duplicate Tab
    </button>
    <div class="my-1 border-t border-[var(--border-subtle)]"></div>
    <button
      type="button"
      onclick={() => runMenuAction((tabId) => void tabsStore.requestCloseTab(tabId))}
      class="flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
    >
      Close
    </button>
    <button
      type="button"
      onclick={() => runMenuAction((tabId) => void tabsStore.closeOtherTabs(tabId))}
      class="flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
    >
      Close Others
    </button>
    <button
      type="button"
      onclick={() => {
        contextMenu = null;
        void tabsStore.closeSavedTabs();
      }}
      class="flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
    >
      Close Saved Tabs
    </button>
  </div>
{/if}
