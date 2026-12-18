<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import {
    Activity,
    ArrowDownLeft,
    ArrowUpRight,
    BookmarkPlus,
    Copy,
    Download,
    Pause,
    Play,
    Plus,
    Save,
    Search,
    Send,
    Square,
    Trash2,
    Unplug,
    X,
    Zap,
  } from "lucide-svelte";
  import { exportTextFile } from "$lib/api/workspace";
  import CodeEditor from "$lib/components/editor/CodeEditor.svelte";
  import KeyValueEditor from "$lib/components/editor/KeyValueEditor.svelte";
  import VirtualList from "$lib/components/editor/VirtualList.svelte";
  import SplitPane from "$lib/components/layout/SplitPane.svelte";
  import AuthEditor from "$lib/components/shared/AuthEditor.svelte";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import EnvVarInput from "$lib/components/shared/EnvVarInput.svelte";
  import ScriptEditorPane from "$lib/components/shared/ScriptEditorPane.svelte";
  import VariablePreviewBar from "$lib/components/shared/VariablePreviewBar.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore, type WsLogItem, type WsTabState } from "$lib/stores/tabs.svelte";
  import type { WsPayloadFormat } from "$lib/types/ws";
  import { formatBytes, formatTime, tryPrettyJson } from "$lib/utils/format";

  interface Props {
    tab: WsTabState;
    onNotify: (msg: string) => void;
  }

  let { tab, onNotify }: Props = $props();

  let newSubprotocol = $state<string>("");
  let newPresetName = $state<string>("");

  let isConnected = $derived(tab.status === "connected");
  let isActive = $derived(
    tab.status === "connecting" ||
      tab.status === "connected" ||
      tab.status === "reconnecting",
  );

  let compiledRegex = $derived.by<{ re: RegExp | null; invalid: boolean }>(() => {
    const q = tab.searchQuery.trim();
    if (!tab.regexMode || !q) return { re: null, invalid: false };
    try {
      return { re: new RegExp(q, tab.caseSensitive ? "" : "i"), invalid: false };
    } catch {
      return { re: null, invalid: true };
    }
  });

  let filteredMessages = $derived.by(() => {
    const q = tab.searchQuery.trim();
    const qCmp = tab.caseSensitive ? q : q.toLowerCase();

    return tab.messages.filter((m) => {
      if (tab.directionFilter !== "all" && m.direction !== tab.directionFilter) return false;
      if (tab.frameKindFilter !== "all" && m.frameKind !== tab.frameKindFilter) return false;
      if (!q) return true;
      const hay = `${m.text ?? ""} ${m.binaryHex ?? ""} ${m.binaryBase64 ?? ""}`;
      if (tab.regexMode) {
        if (compiledRegex.invalid) return false;
        return compiledRegex.re ? compiledRegex.re.test(hay) : true;
      }
      const target = tab.caseSensitive ? hay : hay.toLowerCase();
      return target.includes(qCmp);
    });
  });

  function handleSavePreset(e: SubmitEvent) {
    e.preventDefault();
    const trimmed = newPresetName.trim();
    if (!trimmed) return;
    tabsStore.saveWsPreset(tab.id, trimmed);
    newPresetName = "";
    onNotify(`Saved preset "${trimmed}" (press Ctrl+S to save request)`);
  }

  async function handleExportLog() {
    if (filteredMessages.length === 0) return;
    const dest = await save({ defaultPath: "websocket-log.json" });
    if (typeof dest === "string") {
      const json = JSON.stringify(filteredMessages, null, 2);
      const bytes = await exportTextFile(dest, json);
      onNotify(`Exported ${filteredMessages.length} frames (${formatBytes(bytes)})`);
    }
  }

  let selectedMessage = $derived<WsLogItem | null>(
    tab.detailOpen
      ? (tab.messages.find((m) => m.localId === tab.selectedMessageId) ?? null)
      : null,
  );

  let selectedDetail = $derived.by(() => {
    if (!selectedMessage) return { text: "", lang: "text" as const };
    if (selectedMessage.frameKind === "binary") {
      return {
        text: `Hex:\n${selectedMessage.binaryHex ?? ""}\n\nBase64:\n${selectedMessage.binaryBase64 ?? ""}`,
        lang: "text" as const,
      };
    }
    const raw = selectedMessage.text ?? "";
    const pretty = tryPrettyJson(raw);
    return {
      text: pretty.formatted,
      lang: pretty.valid ? ("json" as const) : ("text" as const),
    };
  });

  async function copySelectedDetail() {
    if (!selectedMessage) return;
    await navigator.clipboard.writeText(selectedDetail.text);
    onNotify("Copied frame payload to clipboard");
  }

  function markDirty() {
    tabsStore.markDirty(tab.id);
  }

  function addSubprotocol(e: SubmitEvent) {
    e.preventDefault();
    const trimmed = newSubprotocol.trim();
    if (!trimmed || tab.subprotocols.includes(trimmed)) return;
    tab.subprotocols = [...tab.subprotocols, trimmed];
    newSubprotocol = "";
    markDirty();
  }

  function removeSubprotocol(proto: string) {
    tab.subprotocols = tab.subprotocols.filter((p) => p !== proto);
    markDirty();
  }

  function statusBadgeClass(status: WsTabState["status"]): string {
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

<div class="flex h-full min-h-0 flex-col bg-[var(--bg-surface)]">
  <!-- Unified WebSocket Omnibar -->
  <div class="flex items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2">
    <div class="flex min-w-0 flex-1 items-center rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface-2)]/60 transition-all focus-within:border-[var(--accent)] focus-within:bg-[var(--bg-surface)] focus-within:ring-2 focus-within:ring-[var(--accent)]/15">
      <span class="flex h-8 shrink-0 items-center px-3 font-mono-code text-xs font-bold text-[var(--purple)]">
        WS
      </span>
      <div class="h-4 w-px shrink-0 bg-[var(--border-subtle)]"></div>
      <EnvVarInput
        bind:value={tab.url}
        oninput={markDirty}
        onkeydown={(e) => {
          if (e.key === "Enter" && !e.ctrlKey && !e.metaKey && !isActive) {
            void tabsStore.toggleWsConnection(tab.id);
          }
        }}
        placeholder="wss://echo.websocket.events"
        class="h-8 flex-1"
      />
    </div>

    {#if isConnected}
      <button
        type="button"
        onclick={() => void tabsStore.pingWs(tab.id)}
        title="Send WebSocket Ping"
        class="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
      >
        <Activity size={13} />
        Ping
        {#if tab.lastLatencyMs !== null}
          <span class="font-mono-code text-[10px] text-[var(--success)]">
            {tab.lastLatencyMs}ms
          </span>
        {/if}
      </button>
    {/if}

    <button
      type="button"
      onclick={() => void tabsStore.toggleWsConnection(tab.id)}
      class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-4 text-xs font-semibold shadow-xs transition-colors {isActive
        ? 'bg-[var(--danger)] text-white hover:opacity-90'
        : 'bg-violet-600 text-white hover:bg-violet-700'}"
    >
      {#if isActive}
        <Square size={12} />
        Disconnect
      {:else}
        <Zap size={13} />
        Connect
      {/if}
    </button>

    <button
      type="button"
      onclick={() => void tabsStore.saveTabWithFeedback(tab.id)}
      title="Save WebSocket Request (Ctrl+S)"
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

  <!-- Split Composer / Stream -->
  <div class="flex min-h-0 flex-1 flex-col">
    <SplitPane direction={settingsStore.value.splitDirection} initialRatio={0.42} storageKey="ws">
      {#snippet first()}
        <div class="flex h-full flex-col bg-[var(--bg-surface)]">
          <div class="no-scrollbar flex h-9 shrink-0 items-center gap-0.5 overflow-x-auto border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2">
            {#each [
              { id: "message", label: "Message", count: 0 },
              { id: "presets", label: "Presets", count: tab.presets.length },
              { id: "headers", label: "Handshake Headers", count: tab.headers.filter((h) => h.enabled && h.key).length },
              { id: "subprotocols", label: "Subprotocols", count: tab.subprotocols.length },
              { id: "scripts", label: "Scripts", count: tab.scripts.preRequest?.trim() ? 1 : 0 },
              { id: "options", label: "Auth & Options", count: tab.auth.type === "none" ? 0 : 1 },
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
                    ? 'bg-[var(--purple-soft)] text-[var(--purple)]'
                    : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'}">
                    {st.count}
                  </span>
                {/if}
              </button>
            {/each}
          </div>

          <div class="flex min-h-0 flex-1 flex-col overflow-auto">
            {#if tab.cfgSubTab === "message"}
              <div class="flex h-full min-h-0 flex-col">
                {#if tab.presets.length > 0}
                  <div class="flex flex-wrap items-center gap-1 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/40 px-3 py-1.5">
                    <span class="mr-1 text-[11px] text-[var(--text-muted)]">Presets:</span>
                    {#each tab.presets as preset (preset.name)}
                      <button
                        type="button"
                        onclick={() => tabsStore.loadWsPreset(tab.id, preset)}
                        title="Load preset into composer ({preset.format})"
                        class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                      >
                        {preset.name}
                      </button>
                    {/each}
                  </div>
                {/if}

                <div class="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1.5">
                  <select
                    bind:value={tab.composerFormat}
                    class="h-7 bg-[var(--bg-surface)] px-2 text-xs"
                  >
                    <option value={"json" as WsPayloadFormat}>JSON</option>
                    <option value={"text" as WsPayloadFormat}>Text</option>
                    <option value={"binaryHex" as WsPayloadFormat}>Binary (Hex)</option>
                    <option value={"binaryBase64" as WsPayloadFormat}>Binary (Base64)</option>
                  </select>

                  <div class="flex items-center gap-1.5">
                    <button
                      type="button"
                      onclick={() => (tab.cfgSubTab = "presets")}
                      title="Save or manage message presets"
                      class="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    >
                      <BookmarkPlus size={12} />
                      Save Preset
                    </button>
                    <button
                      type="button"
                      disabled={!isConnected}
                      onclick={() => void tabsStore.sendWsMessage(tab.id)}
                      class="inline-flex h-7 items-center gap-1.5 rounded-md bg-[var(--accent)] px-3 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-40"
                    >
                      <Send size={12} />
                      Send Message
                    </button>
                  </div>
                </div>

                <div class="min-h-0 flex-1 overflow-hidden">
                  <CodeEditor
                    bind:value={tab.composerPayload}
                    language={tab.composerFormat === "json" ? "json" : "text"}
                    bare={true}
                    placeholder={tab.composerFormat === "binaryHex"
                      ? "de ad be ef"
                      : tab.composerFormat === "binaryBase64"
                        ? "SGVsbG8="
                        : "Message payload..."}
                  />
                </div>
              </div>
            {:else if tab.cfgSubTab === "presets"}
              <div class="flex flex-col gap-3 p-3">
                <form onsubmit={handleSavePreset} class="flex items-center gap-1.5">
                  <input
                    type="text"
                    bind:value={newPresetName}
                    required
                    placeholder="Preset name (e.g. Join Room)"
                    class="h-8 min-w-0 flex-1 px-2.5 text-xs"
                  />
                  <button
                    type="submit"
                    class="inline-flex h-8 items-center gap-1 rounded-md bg-[var(--accent)] px-3 text-xs font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
                  >
                    <BookmarkPlus size={12} />
                    Save Current Composer
                  </button>
                </form>

                {#if tab.presets.length === 0}
                  <div class="rounded border border-dashed border-[var(--border-subtle)] p-6 text-center text-xs text-[var(--text-muted)]">
                    No saved message presets yet. Compose a message and save it here (press Ctrl+S to save with this request).
                  </div>
                {:else}
                  <div class="flex flex-col gap-2">
                    {#each tab.presets as preset (preset.name)}
                      <div class="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/40 p-2.5 text-xs">
                        <div class="flex items-center justify-between gap-2">
                          <div class="flex min-w-0 items-center gap-2">
                            <span class="truncate font-semibold text-[var(--text-primary)]">{preset.name}</span>
                            <span class="rounded bg-[var(--purple-soft)] px-1.5 py-0.5 font-mono-code text-[10px] text-[var(--purple)]">
                              {preset.format}
                            </span>
                          </div>
                          <div class="flex shrink-0 items-center gap-1">
                            <button
                              type="button"
                              onclick={() => {
                                tabsStore.loadWsPreset(tab.id, preset);
                                tab.cfgSubTab = "message";
                              }}
                              class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                            >
                              Load
                            </button>
                            <button
                              type="button"
                              disabled={!isConnected}
                              onclick={() => void tabsStore.sendWsPreset(tab.id, preset)}
                              class="inline-flex items-center gap-1 rounded bg-[var(--accent)] px-2 py-0.5 text-[11px] font-medium text-[var(--accent-contrast)] disabled:opacity-40"
                            >
                              <Send size={10} />
                              Send
                            </button>
                            <button
                              type="button"
                              onclick={() => tabsStore.deleteWsPreset(tab.id, preset.name)}
                              title="Delete preset"
                              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                            >
                              <Trash2 size={12} />
                            </button>
                          </div>
                        </div>
                        <pre class="mt-1.5 max-h-20 overflow-hidden truncate rounded bg-[var(--bg-surface)] p-1.5 font-mono-code text-[11px] text-[var(--text-secondary)]">{preset.payload}</pre>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {:else if tab.cfgSubTab === "headers"}
              <KeyValueEditor
                bind:items={tab.headers}
                keyPlaceholder="Header"
                valuePlaceholder="Value"
                onchange={markDirty}
              />
            {:else if tab.cfgSubTab === "subprotocols"}
              <div class="flex max-w-md flex-col gap-2 p-4">
                <form onsubmit={addSubprotocol} class="flex gap-1.5">
                  <input
                    type="text"
                    bind:value={newSubprotocol}
                    placeholder="e.g. chat.v1"
                    class="h-8 flex-1 px-2.5 font-mono-code text-xs"
                  />
                  <button
                    type="submit"
                    class="inline-flex h-8 items-center gap-1 rounded-md bg-[var(--accent)] px-3 text-xs font-medium text-[var(--accent-contrast)]"
                  >
                    <Plus size={12} />
                    Add
                  </button>
                </form>
                {#if tab.subprotocols.length === 0}
                  <p class="text-xs text-[var(--text-muted)]">No Sec-WebSocket-Protocol entries.</p>
                {:else}
                  <div class="flex flex-wrap gap-1.5">
                    {#each tab.subprotocols as proto (proto)}
                      <span class="inline-flex items-center gap-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2 py-1 font-mono-code text-xs">
                        {proto}
                        <button
                          type="button"
                          onclick={() => removeSubprotocol(proto)}
                          class="text-[var(--text-muted)] hover:text-[var(--danger)]"
                        >
                          ×
                        </button>
                      </span>
                    {/each}
                  </div>
                {/if}
              </div>
            {:else if tab.cfgSubTab === "scripts"}
              <ScriptEditorPane bind:scripts={tab.scripts} showPostResponse={false} onchange={markDirty} />
            {:else}
              <div class="flex flex-col">
                <AuthEditor bind:auth={tab.auth} onchange={markDirty} />
                <div class="flex max-w-lg flex-col gap-2.5 border-t border-[var(--border-subtle)] px-4 py-3">
                  <div class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                    <span>Auto-Reconnect</span>
                    <Checkbox
                      bind:checked={tab.autoReconnect}
                      ariaLabel="Auto-Reconnect"
                      onchange={markDirty}
                    />
                  </div>
                  <label class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                    <span>Reconnect Delay (ms)</span>
                    <input
                      type="number"
                      min="250"
                      step="250"
                      bind:value={tab.reconnectDelayMs}
                      oninput={markDirty}
                      class="h-8 w-28 px-2.5 font-mono-code text-xs"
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
              {#if tab.negotiatedProtocol}
                <span class="rounded bg-[var(--purple-soft)] px-1.5 py-0.5 font-mono-code text-[10px] text-[var(--purple)]">
                  {tab.negotiatedProtocol}
                </span>
              {/if}
              <span class="rounded bg-[var(--bg-surface-2)] px-1.5 py-0.5 font-mono-code text-[10.5px] text-[var(--text-secondary)] tabular-nums">
                {filteredMessages.length} frames
              </span>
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
                disabled={filteredMessages.length === 0}
                onclick={handleExportLog}
                title="Export filtered frames as JSON"
                class="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-40"
              >
                <Download size={11} />
              </button>
              <button
                type="button"
                onclick={() => {
                  tab.messages = [];
                  tab.droppedCount = 0;
                  tab.selectedMessageId = null;
                  tab.detailOpen = false;
                }}
                title="Clear messages"
                class="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] px-2 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
              >
                <Trash2 size={11} />
              </button>
            </div>
          </div>

          <!-- Filter Sub-bar -->
          <div class="flex flex-wrap items-center justify-between gap-1.5 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1">
            <div class="flex items-center rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5 text-[11px]">
              {#each ["all", "sent", "received", "system"] as dir (dir)}
                <button
                  type="button"
                  onclick={() => (tab.directionFilter = dir as typeof tab.directionFilter)}
                  class="rounded px-1.5 py-0.2 capitalize {tab.directionFilter === dir
                    ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  {dir}
                </button>
              {/each}
            </div>

            <div class="flex items-center gap-1">
              <select
                aria-label="Frame type filter"
                bind:value={tab.frameKindFilter}
                class="h-6 bg-[var(--bg-surface)] px-1.5 text-[11px]"
              >
                <option value="all">All Types</option>
                <option value="text">Text</option>
                <option value="binary">Binary</option>
              </select>
              <div class="relative flex items-center">
                <Search size={11} class="pointer-events-none absolute left-2 text-[var(--text-muted)]" />
                <input
                  type="text"
                  bind:value={tab.searchQuery}
                  placeholder={tab.regexMode ? "Regex..." : "Filter..."}
                  class="h-6 w-28 bg-[var(--bg-surface)] py-0.5 pl-6 pr-2 text-[11px] {compiledRegex.invalid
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
            </div>
          </div>

          <div class="flex min-h-0 flex-1 flex-col">
            <div class="min-h-0 flex-1">
              {#if filteredMessages.length === 0}
                <div class="flex h-full items-center justify-center p-6 text-xs text-[var(--text-muted)]">
                  No WebSocket frames yet. Connect and send a message.
                </div>
              {:else}
                <VirtualList items={filteredMessages} itemHeight={34} bind:autoScroll={tab.autoScroll}>
                  {#snippet children(msg)}
                    <button
                      type="button"
                      onclick={() => {
                        tab.selectedMessageId = msg.localId;
                        tab.detailOpen = true;
                      }}
                      class="flex h-full w-full items-center gap-2 border-b border-[var(--border-subtle)] px-3 text-left text-xs transition-colors {selectedMessage?.localId === msg.localId
                        ? 'bg-[var(--bg-active)]'
                        : 'hover:bg-[var(--bg-hover)]/60'}"
                    >
                      <span class="w-16 shrink-0 font-mono-code text-[10px] text-[var(--text-muted)] tabular-nums">
                        {formatTime(msg.timestampMs)}
                      </span>
                      <span class="flex w-16 shrink-0 items-center gap-1 font-mono-code text-[10px] font-semibold uppercase {msg.direction === 'sent'
                        ? 'text-[var(--accent)]'
                        : msg.direction === 'received'
                          ? 'text-[var(--success)]'
                          : msg.kind === 'error'
                            ? 'text-[var(--danger)]'
                            : 'text-[var(--text-muted)]'}">
                        {#if msg.direction === "sent"}
                          <ArrowUpRight size={11} /> SENT
                        {:else if msg.direction === "received"}
                          <ArrowDownLeft size={11} /> RECV
                        {:else}
                          <Unplug size={11} /> SYS
                        {/if}
                      </span>
                      <span class="min-w-0 flex-1 truncate font-mono-code text-[11px] text-[var(--text-primary)]">
                        {msg.frameKind === "binary"
                          ? `[Binary ${formatBytes(msg.sizeBytes)}] ${msg.binaryHex ?? ""}`
                          : (msg.text ?? "")}
                      </span>
                      {#if msg.sizeBytes > 0}
                        <span class="shrink-0 font-mono-code text-[10px] text-[var(--text-muted)] tabular-nums">
                          {formatBytes(msg.sizeBytes)}
                        </span>
                      {/if}
                    </button>
                  {/snippet}
                </VirtualList>
              {/if}
            </div>

            {#if selectedMessage}
              <div class="flex h-48 shrink-0 flex-col border-t border-[var(--border-subtle)] bg-[var(--bg-surface)]">
                <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1 text-[11px] text-[var(--text-muted)] font-mono-code">
                  <div class="flex items-center gap-3">
                    <span>
                      {selectedMessage.direction.toUpperCase()} · {selectedMessage.frameKind.toUpperCase()}
                      {#if selectedMessage.sizeBytes > 0}
                        · {formatBytes(selectedMessage.sizeBytes)}
                      {/if}
                    </span>
                    <span>{formatTime(selectedMessage.timestampMs)}</span>
                  </div>
                  <div class="flex items-center gap-1 font-sans">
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
                        tab.selectedMessageId = null;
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
                    value={selectedDetail.text}
                    language={selectedDetail.lang}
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
