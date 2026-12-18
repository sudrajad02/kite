<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { ChevronDown, Copy, Download, Pause, Play, Radio, Save, Search, Square, Trash2, X } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import { parseCurlCommand } from "$lib/api/importer";
  import { exportTextFile } from "$lib/api/workspace";
  import CodeEditor from "$lib/components/editor/CodeEditor.svelte";
  import KeyValueEditor from "$lib/components/editor/KeyValueEditor.svelte";
  import VirtualList from "$lib/components/editor/VirtualList.svelte";
  import SplitPane from "$lib/components/layout/SplitPane.svelte";
  import AuthEditor from "$lib/components/shared/AuthEditor.svelte";
  import BodyEditor from "$lib/components/shared/BodyEditor.svelte";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import EnvVarInput from "$lib/components/shared/EnvVarInput.svelte";
  import ScriptEditorPane from "$lib/components/shared/ScriptEditorPane.svelte";
  import VariablePreviewBar from "$lib/components/shared/VariablePreviewBar.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore, type SseLogItem, type SseTabState } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { formatBytes, formatTime, methodBadgeColor, tryPrettyJson } from "$lib/utils/format";

  interface Props {
    tab: SseTabState;
    onNotify: (msg: string) => void;
  }

  let { tab, onNotify }: Props = $props();

  const SSE_METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE"];
  let methodMenuOpen = $state<boolean>(false);

  let isActive = $derived(
    tab.status === "connecting" ||
      tab.status === "connected" ||
      tab.status === "reconnecting",
  );

  let distinctEventTypes = $derived.by(() => {
    const seen = new Set<string>();
    for (const ev of tab.events) {
      if (ev.kind === "event" && ev.event) {
        seen.add(ev.event);
      }
    }
    return Array.from(seen).slice(0, 8);
  });

  let compiledRegex = $derived.by<{ re: RegExp | null; invalid: boolean }>(() => {
    const q = tab.searchQuery.trim();
    if (!tab.regexMode || !q) return { re: null, invalid: false };
    try {
      return { re: new RegExp(q, tab.caseSensitive ? "" : "i"), invalid: false };
    } catch {
      return { re: null, invalid: true };
    }
  });

  let filteredEvents = $derived.by(() => {
    const q = tab.searchQuery.trim();
    const qCmp = tab.caseSensitive ? q : q.toLowerCase();
    const typeFilter = tab.eventTypeFilter.trim().toLowerCase();

    return tab.events.filter((ev) => {
      if (typeFilter && !ev.event.toLowerCase().includes(typeFilter)) return false;
      if (!q) return true;
      const hay = `${ev.event}\n${ev.id ?? ""}\n${ev.data}`;
      if (tab.regexMode) {
        if (compiledRegex.invalid) return false;
        return compiledRegex.re ? compiledRegex.re.test(hay) : true;
      }
      const target = tab.caseSensitive ? hay : hay.toLowerCase();
      return target.includes(qCmp);
    });
  });

  async function handleExportLog() {
    if (filteredEvents.length === 0) return;
    const dest = await save({ defaultPath: "sse-stream-log.json" });
    if (typeof dest === "string") {
      const json = JSON.stringify(filteredEvents, null, 2);
      const bytes = await exportTextFile(dest, json);
      onNotify(`Exported ${filteredEvents.length} events (${formatBytes(bytes)})`);
    }
  }

  async function handleUrlPaste(e: ClipboardEvent) {
    const pasted = e.clipboardData?.getData("text") ?? "";
    const trimmed = pasted.trim();
    if (!/^curl(?:\s|$)/i.test(trimmed)) return;

    e.preventDefault();
    try {
      const doc = await parseCurlCommand(trimmed);
      if (doc.http) {
        tab.method = doc.http.method;
        tab.url = doc.http.url;
        tab.params = doc.http.params ?? [];
        tab.headers = doc.http.headers ?? [];
        tab.auth = doc.http.auth ?? { type: "none" };
        tab.body = doc.http.body ?? { type: "none" };
        tab.verifyTls = doc.http.verifyTls;
        markDirty();
        toastStore.success("Populated SSE request from pasted cURL");
      }
    } catch (err) {
      toastStore.error(`cURL parse failed: ${formatKiteError(err)}`);
    }
  }

  let selectedEvent = $derived<SseLogItem | null>(
    tab.detailOpen
      ? (tab.events.find((e) => e.localId === tab.selectedEventId) ?? null)
      : null,
  );

  let selectedDetailFormatted = $derived.by(() => {
    if (!selectedEvent) return { text: "", lang: "text" as const };
    const pretty = tryPrettyJson(selectedEvent.data);
    return {
      text: pretty.formatted,
      lang: pretty.valid ? ("json" as const) : ("text" as const),
    };
  });

  async function copySelectedDetail() {
    if (!selectedEvent) return;
    await navigator.clipboard.writeText(selectedDetailFormatted.text);
    onNotify("Copied event payload to clipboard");
  }

  function markDirty() {
    tabsStore.markDirty(tab.id);
  }

  function statusBadgeClass(status: SseTabState["status"]): string {
    switch (status) {
      case "connected":
        return "bg-[var(--success-soft)] text-[var(--success)]";
      case "connecting":
      case "reconnecting":
        return "bg-[var(--warning-soft)] text-[var(--warning)]";
      case "error":
        return "bg-[var(--danger-soft)] text-[var(--danger)]";
      default:
        return "bg-[var(--bg-surface-2)] text-[var(--text-muted)]";
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (methodMenuOpen && e.key === "Escape") {
      e.preventDefault();
      methodMenuOpen = false;
    }
  }}
/>

<div class="flex h-full min-h-0 flex-col bg-[var(--bg-surface)]">
  <!-- Unified SSE Omnibar -->
  <div class="flex items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2">
    <div class="flex min-w-0 flex-1 items-center rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface-2)]/60 transition-all focus-within:border-[var(--accent)] focus-within:bg-[var(--bg-surface)] focus-within:ring-2 focus-within:ring-[var(--accent)]/15">
      <div class="relative flex shrink-0 items-center">
        <button
          type="button"
          aria-label="SSE HTTP Method"
          aria-expanded={methodMenuOpen}
          onclick={() => (methodMenuOpen = !methodMenuOpen)}
          class="inline-flex h-8 items-center gap-1.5 rounded-l-lg px-3 font-mono-code text-xs font-bold transition-colors hover:bg-[var(--bg-hover)]/60 focus:outline-none focus-visible:bg-[var(--bg-hover)] {methodBadgeColor(tab.method)}"
        >
          <span>{tab.method}</span>
          <ChevronDown size={12} class="text-[var(--text-muted)]" />
        </button>

        {#if methodMenuOpen}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="fixed inset-0 z-30"
            onclick={() => (methodMenuOpen = false)}
            onkeydown={() => {}}
          ></div>
          <div class="absolute left-0 top-9 z-40 w-28 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-modal)]">
            {#each SSE_METHODS as m (m)}
              <button
                type="button"
                onclick={() => {
                  tab.method = m;
                  markDirty();
                  methodMenuOpen = false;
                }}
                class="flex w-full items-center rounded px-2.5 py-1.5 text-left font-mono-code text-xs font-bold hover:bg-[var(--bg-hover)] {methodBadgeColor(m)} {tab.method === m
                  ? 'bg-[var(--accent-soft)]'
                  : ''}"
              >
                {m}
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="h-4 w-px shrink-0 bg-[var(--border-subtle)]"></div>

      <EnvVarInput
        bind:value={tab.url}
        oninput={markDirty}
        onpaste={(e) => void handleUrlPaste(e)}
        onkeydown={(e) => {
          if (e.key === "Enter" && !e.ctrlKey && !e.metaKey && !isActive) {
            void tabsStore.toggleSseConnection(tab.id);
          }
        }}
        placeholder="https://api.example.com/v1/stream (or paste cURL)"
        class="h-8 flex-1"
      />
    </div>

    <button
      type="button"
      onclick={() => void tabsStore.toggleSseConnection(tab.id)}
      class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-4 text-xs font-semibold shadow-xs transition-colors {isActive
        ? 'bg-[var(--danger)] text-white hover:opacity-90'
        : 'bg-cyan-600 text-white hover:bg-cyan-700'}"
    >
      {#if isActive}
        <Square size={12} />
        Disconnect
      {:else}
        <Radio size={13} />
        Connect
      {/if}
    </button>

    <button
      type="button"
      onclick={() => void tabsStore.saveTabWithFeedback(tab.id)}
      title="Save SSE Request (Ctrl+S)"
      class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <Save size={13} />
      <span class="hidden sm:inline">Save</span>
      {#if tab.dirty}
        <span class="h-1.5 w-1.5 rounded-full bg-[var(--warning)]"></span>
      {/if}
    </button>
  </div>

  <VariablePreviewBar text={tab.url} />

  <!-- Split Config / Stream -->
  <div class="flex min-h-0 flex-1 flex-col">
    <SplitPane direction={settingsStore.value.splitDirection} initialRatio={0.4} storageKey="sse">
      {#snippet first()}
        <div class="flex h-full flex-col bg-[var(--bg-surface)]">
          <div class="no-scrollbar flex h-9 shrink-0 items-center gap-0.5 overflow-x-auto border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2">
            {#each [
              { id: "headers", label: "Headers", count: tab.headers.filter((h) => h.enabled && h.key).length },
              { id: "params", label: "Params", count: tab.params.filter((p) => p.enabled && p.key).length },
              { id: "auth", label: "Auth", count: tab.auth.type === "none" ? 0 : 1 },
              { id: "body", label: "Body", count: tab.body.type === "none" ? 0 : 1 },
              { id: "scripts", label: "Scripts", count: tab.scripts.preRequest?.trim() ? 1 : 0 },
              { id: "options", label: "SSE Options", count: 0 },
            ] as st (st.id)}
              <button
                type="button"
                onclick={() => (tab.cfgSubTab = st.id as typeof tab.cfgSubTab)}
                class="flex h-full shrink-0 items-center gap-1.5 border-b-2 px-2.5 text-xs font-medium transition-colors {tab.cfgSubTab === st.id
                  ? 'border-[var(--accent)] text-[var(--text-primary)]'
                  : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
              >
                {st.label}
                {#if st.count > 0}
                  <span class="rounded-full px-1.5 py-0.2 text-[10px] tabular-nums {tab.cfgSubTab === st.id
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                    : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'}">
                    {st.count}
                  </span>
                {/if}
              </button>
            {/each}
          </div>

          <div class="flex min-h-0 flex-1 flex-col overflow-auto">
            {#if tab.cfgSubTab === "headers"}
              <KeyValueEditor
                bind:items={tab.headers}
                keyPlaceholder="Header"
                valuePlaceholder="Value"
                onchange={markDirty}
              />
            {:else if tab.cfgSubTab === "params"}
              <KeyValueEditor
                bind:items={tab.params}
                keyPlaceholder="Param"
                valuePlaceholder="Value"
                onchange={markDirty}
              />
            {:else if tab.cfgSubTab === "auth"}
              <AuthEditor bind:auth={tab.auth} onchange={markDirty} />
            {:else if tab.cfgSubTab === "body"}
              <BodyEditor bind:body={tab.body} onchange={markDirty} />
            {:else if tab.cfgSubTab === "scripts"}
              <ScriptEditorPane bind:scripts={tab.scripts} showPostResponse={false} onchange={markDirty} />
            {:else}
              <div class="flex max-w-md flex-col gap-3.5 p-4">
                <div class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Auto-Reconnect (Last-Event-ID)</span>
                  <Checkbox
                    bind:checked={tab.autoReconnect}
                    ariaLabel="Auto-Reconnect"
                    onchange={markDirty}
                  />
                </div>
                <label class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Default Retry Delay (ms)</span>
                  <input
                    type="number"
                    min="250"
                    step="250"
                    bind:value={tab.retryMs}
                    oninput={markDirty}
                    class="h-8 w-28 px-2.5 font-mono-code text-xs"
                  />
                </label>
                <label class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Initial Last-Event-ID</span>
                  <input
                    type="text"
                    bind:value={tab.lastEventId}
                    oninput={markDirty}
                    placeholder="optional"
                    class="h-8 w-40 px-2.5 font-mono-code text-xs"
                  />
                </label>
                <div class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Verify SSL/TLS Certificates</span>
                  <Checkbox
                    bind:checked={tab.verifyTls}
                    ariaLabel="Verify SSL/TLS Certificates"
                    onchange={markDirty}
                  />
                </div>
              </div>
            {/if}
          </div>
        </div>
      {/snippet}

      {#snippet second()}
        <div class="flex h-full flex-col bg-[var(--bg-surface)]">
          <!-- Aligned h-9 Stream Status Bar -->
          <div class="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3">
            <div class="flex min-w-0 items-center gap-2">
              <span class="rounded px-2 py-0.5 text-[10.5px] font-semibold uppercase {statusBadgeClass(tab.status)}">
                {tab.status}
              </span>
              {#if tab.statusDetail}
                <span class="max-w-[200px] truncate text-[11px] text-[var(--text-muted)]" title={tab.statusDetail}>
                  {tab.statusDetail}
                </span>
              {/if}
              <span class="rounded bg-[var(--bg-surface-2)] px-1.5 py-0.5 font-mono-code text-[10.5px] text-[var(--text-secondary)] tabular-nums">
                {filteredEvents.length} events
              </span>
              {#if tab.droppedCount > 0}
                <span class="text-[10px] text-[var(--text-muted)]">
                  ({tab.droppedCount} trimmed)
                </span>
              {/if}
            </div>

            <div class="flex shrink-0 items-center gap-1">
              <button
                type="button"
                onclick={() => (tab.autoScroll = !tab.autoScroll)}
                title={tab.autoScroll ? "Pause auto-scroll" : "Resume auto-scroll"}
                class="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] px-2 text-[11px] {tab.autoScroll
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
              >
                {#if tab.autoScroll}
                  <Pause size={11} />
                {:else}
                  <Play size={11} />
                {/if}
                Follow
              </button>
              <button
                type="button"
                disabled={filteredEvents.length === 0}
                onclick={handleExportLog}
                title="Export filtered events as JSON"
                class="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-40"
              >
                <Download size={11} />
              </button>
              <button
                type="button"
                onclick={() => {
                  tab.events = [];
                  tab.droppedCount = 0;
                  tab.selectedEventId = null;
                  tab.detailOpen = false;
                }}
                title="Clear stream log"
                class="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
              >
                <Trash2 size={11} />
                Clear
              </button>
            </div>
          </div>

          <!-- Filter Sub-bar -->
          <div class="flex flex-wrap items-center justify-between gap-1.5 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1">
            <div class="flex flex-wrap items-center gap-1 text-[11px]">
              {#if distinctEventTypes.length > 0}
                <span class="mr-0.5 text-[var(--text-muted)]">Events:</span>
                <button
                  type="button"
                  onclick={() => (tab.eventTypeFilter = "")}
                  class="rounded px-1.5 py-0.5 {tab.eventTypeFilter === ''
                    ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent)]'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
                >
                  All
                </button>
                {#each distinctEventTypes as etype (etype)}
                  <button
                    type="button"
                    onclick={() =>
                      (tab.eventTypeFilter = tab.eventTypeFilter === etype ? "" : etype)}
                    class="rounded px-1.5 py-0.5 font-mono-code {tab.eventTypeFilter === etype
                      ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent)]'
                      : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
                  >
                    {etype}
                  </button>
                {/each}
              {:else}
                <span class="text-[var(--text-muted)]">Stream Log</span>
              {/if}
            </div>

            <div class="flex items-center gap-1">
              <div class="relative flex items-center">
                <Search size={11} class="pointer-events-none absolute left-2 text-[var(--text-muted)]" />
                <input
                  type="text"
                  bind:value={tab.searchQuery}
                  placeholder={tab.regexMode ? "Regex..." : "Search data..."}
                  class="h-6 w-36 bg-[var(--bg-surface)] py-0.5 pl-6 pr-2 text-[11px] {compiledRegex.invalid
                    ? 'border-[var(--danger)]!'
                    : ''}"
                />
              </div>
              <button
                type="button"
                onclick={() => (tab.caseSensitive = !tab.caseSensitive)}
                title="Match Case"
                class="h-6 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 font-mono-code text-[10.5px] {tab.caseSensitive
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-muted)] hover:bg-[var(--bg-hover)]'}"
              >
                Aa
              </button>
              <button
                type="button"
                onclick={() => (tab.regexMode = !tab.regexMode)}
                title="Use Regular Expression"
                class="h-6 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 font-mono-code text-[10.5px] {tab.regexMode
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-muted)] hover:bg-[var(--bg-hover)]'}"
              >
                .*
              </button>
              <input
                type="text"
                bind:value={tab.eventTypeFilter}
                placeholder="event type"
                class="h-6 w-24 bg-[var(--bg-surface)] px-2 text-[11px]"
              />
            </div>
          </div>

          <!-- Virtualized Event List + Detail Drawer -->
          <div class="flex min-h-0 flex-1 flex-col">
            <div class="min-h-0 flex-1">
              {#if filteredEvents.length === 0}
                <div class="flex h-full items-center justify-center p-6 text-xs text-[var(--text-muted)]">
                  No SSE events recorded yet. Click Connect to start streaming.
                </div>
              {:else}
                <VirtualList items={filteredEvents} itemHeight={34} bind:autoScroll={tab.autoScroll}>
                  {#snippet children(ev)}
                    <button
                      type="button"
                      onclick={() => {
                        tab.selectedEventId = ev.localId;
                        tab.detailOpen = true;
                      }}
                      class="flex h-full w-full items-center gap-2 border-b border-[var(--border-subtle)] px-3 text-left text-xs transition-colors {selectedEvent?.localId === ev.localId
                        ? 'bg-[var(--bg-active)]'
                        : 'hover:bg-[var(--bg-hover)]/60'}"
                    >
                      <span class="w-16 shrink-0 font-mono-code text-[10px] text-[var(--text-muted)] tabular-nums">
                        {formatTime(ev.timestampMs)}
                      </span>
                      <span class="w-20 shrink-0 truncate rounded px-1.5 py-0.5 font-mono-code text-[10px] font-semibold {ev.kind === 'error'
                        ? 'bg-[var(--danger-soft)] text-[var(--danger)]'
                        : ev.kind === 'connected'
                          ? 'bg-[var(--success-soft)] text-[var(--success)]'
                          : ev.kind === 'reconnecting'
                            ? 'bg-[var(--warning-soft)] text-[var(--warning)]'
                            : 'bg-[var(--accent-soft)] text-[var(--accent)]'}">
                        {ev.event}
                      </span>
                      {#if ev.id}
                        <span class="shrink-0 font-mono-code text-[10px] text-[var(--text-muted)]">
                          #{ev.id}
                        </span>
                      {/if}
                      <span class="min-w-0 flex-1 truncate font-mono-code text-[11px] text-[var(--text-primary)]">
                        {ev.data}
                      </span>
                    </button>
                  {/snippet}
                </VirtualList>
              {/if}
            </div>

            {#if selectedEvent}
              <div class="flex h-48 shrink-0 flex-col border-t border-[var(--border-subtle)] bg-[var(--bg-surface)]">
                <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1 text-[11px] text-[var(--text-muted)]">
                  <div class="flex items-center gap-3 font-mono-code">
                    <span>event: <strong class="text-[var(--text-primary)]">{selectedEvent.event}</strong></span>
                    {#if selectedEvent.id}
                      <span>id: <strong class="text-[var(--text-primary)]">{selectedEvent.id}</strong></span>
                    {/if}
                    {#if selectedEvent.seq !== null}
                      <span>seq: #{selectedEvent.seq}</span>
                    {/if}
                    <span>{formatTime(selectedEvent.timestampMs)}</span>
                  </div>
                  <div class="flex items-center gap-1">
                    <button
                      type="button"
                      onclick={() => void copySelectedDetail()}
                      title="Copy payload"
                      class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    >
                      <Copy size={11} />
                      Copy
                    </button>
                    <button
                      type="button"
                      onclick={() => {
                        tab.detailOpen = false;
                        tab.selectedEventId = null;
                      }}
                      title="Close detail inspector"
                      class="rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                    >
                      <X size={13} />
                    </button>
                  </div>
                </div>
                <div class="min-h-0 flex-1 overflow-hidden">
                  <CodeEditor
                    value={selectedDetailFormatted.text}
                    language={selectedDetailFormatted.lang}
                    readOnly={true}
                    bare={true}
                  />
                </div>
              </div>
            {/if}
          </div>
        </div>
      {/snippet}
    </SplitPane>
  </div>
</div>
