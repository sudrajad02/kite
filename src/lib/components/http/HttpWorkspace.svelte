<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import {
    AlertTriangle,
    BookmarkPlus,
    BookOpen,
    CheckCircle2,
    ChevronDown,
    Code2,
    Copy,
    Download,
    FileText,
    Loader2,
    Pencil,
    Play,
    Save,
    Square,
    Terminal,
    Trash2,
    XCircle,
  } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import { saveResponseFile } from "$lib/api/http";
  import { exportAsCurl, exportAsFetch, parseCurlCommand } from "$lib/api/importer";
  import { exportTextFile } from "$lib/api/workspace";
  import CodeEditor from "$lib/components/editor/CodeEditor.svelte";
  import KeyValueEditor from "$lib/components/editor/KeyValueEditor.svelte";
  import SplitPane from "$lib/components/layout/SplitPane.svelte";
  import AuthEditor from "$lib/components/shared/AuthEditor.svelte";
  import BodyEditor from "$lib/components/shared/BodyEditor.svelte";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import EnvVarInput from "$lib/components/shared/EnvVarInput.svelte";
  import ScriptEditorPane from "$lib/components/shared/ScriptEditorPane.svelte";
  import VariablePreviewBar from "$lib/components/shared/VariablePreviewBar.svelte";
  import { confirmStore } from "$lib/stores/confirm.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore, type HttpTabState } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import {
    detectCodeLanguage,
    formatBytes,
    formatDuration,
    formatTime,
    methodBadgeColor,
    statusColorClass,
    tryPrettyJson,
  } from "$lib/utils/format";

  interface Props {
    tab: HttpTabState;
    onNotify: (msg: string) => void;
  }

  let { tab, onNotify }: Props = $props();

  const STANDARD_METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
  let methodMenuOpen = $state<boolean>(false);
  let exampleDetailTab = $state<"body" | "headers">("body");
  let examplePrettyMode = $state<boolean>(true);
  let renamingExampleId = $state<string | null>(null);
  let renameExampleDraft = $state<string>("");
  let renameExampleInputEl = $state<HTMLInputElement | null>(null);

  let selectedExample = $derived(
    tab.examples.find((ex) => ex.id === tab.selectedExampleId) ?? tab.examples[0] ?? null,
  );
  let selectedExampleLang = $derived(
    selectedExample
      ? detectCodeLanguage(selectedExample.contentType, selectedExample.body)
      : "text",
  );
  let formattedExampleBody = $derived.by(() => {
    if (!selectedExample) return "";
    if (!examplePrettyMode) return selectedExample.body;
    if (selectedExampleLang === "json") {
      return tryPrettyJson(selectedExample.body).formatted;
    }
    return selectedExample.body;
  });

  let scriptTests = $derived(tab.response?.scriptReport?.tests ?? []);
  let scriptPassedCount = $derived(scriptTests.filter((t) => t.passed).length);
  let scriptConsole = $derived(tab.response?.scriptReport?.console ?? []);
  let scriptError = $derived(tab.response?.scriptReport?.error ?? null);
  let scriptHasWarnOrErr = $derived(
    scriptConsole.some((c) => c.level === "error" || c.level === "warn"),
  );
  let hasScriptsConfigured = $derived(
    Boolean(tab.scripts.preRequest?.trim()) || Boolean(tab.scripts.postResponse?.trim()),
  );

  let isCustomMethod = $derived(
    tab.customMethodMode || !STANDARD_METHODS.includes(tab.method.toUpperCase()),
  );

  let responseLang = $derived(
    tab.response
      ? detectCodeLanguage(tab.response.contentType, tab.response.bodyText)
      : "text",
  );

  let formattedResponseBody = $derived.by(() => {
    if (!tab.response) return "";
    if (!tab.prettyMode || tab.response.isBinary) return tab.response.bodyText;
    if (responseLang === "json") {
      return tryPrettyJson(tab.response.bodyText).formatted;
    }
    return tab.response.bodyText;
  });

  function markDirty() {
    tabsStore.markDirty(tab.id);
  }

  function handleMethodSelect(val: string) {
    if (val === "CUSTOM") {
      tab.customMethodMode = true;
      if (STANDARD_METHODS.includes(tab.method.toUpperCase())) {
        tab.method = "PURGE";
      }
    } else {
      tab.customMethodMode = false;
      tab.method = val;
    }
    markDirty();
  }

  async function copyResponseBody() {
    if (!tab.response) return;
    await navigator.clipboard.writeText(formattedResponseBody);
    onNotify("Response body copied to clipboard");
  }

  async function copyResponseHeaders() {
    if (!tab.response) return;
    const text = tab.response.headers.map((h) => `${h.key}: ${h.value}`).join("\n");
    await navigator.clipboard.writeText(text);
    onNotify("Response headers copied to clipboard");
  }

  async function handleSaveResponseToFile() {
    if (!tab.response) return;
    try {
      if (tab.response.tempFilePath) {
        const dest = await save({
          defaultPath: tab.response.isBinary ? "response.bin" : "response.txt",
        });
        if (typeof dest === "string") {
          const written = await saveResponseFile(tab.response.tempFilePath, dest);
          toastStore.success(`Saved ${formatBytes(written)} to ${dest}`);
        }
      } else if (!tab.response.isBinary) {
        const ext =
          responseLang === "json"
            ? "json"
            : responseLang === "html"
              ? "html"
              : responseLang === "xml"
                ? "xml"
                : "txt";
        const dest = await save({ defaultPath: `response.${ext}` });
        if (typeof dest === "string") {
          const written = await exportTextFile(dest, formattedResponseBody);
          toastStore.success(`Saved ${formatBytes(written)} to ${dest}`);
        }
      }
    } catch (err) {
      toastStore.error(`Save failed: ${formatKiteError(err)}`);
    }
  }

  async function handleUrlPaste(e: ClipboardEvent) {
    const pasted = e.clipboardData?.getData("text") ?? "";
    const trimmed = pasted.trim();
    if (!/^curl(?:\s|$)/i.test(trimmed)) return;

    e.preventDefault();
    try {
      const doc = await parseCurlCommand(trimmed);
      tabsStore.populateHttpTabFromDocument(tab.id, doc);
      toastStore.success("Populated HTTP request from pasted cURL");
    } catch (err) {
      toastStore.error(`cURL parse failed: ${formatKiteError(err)}`);
    }
  }

  async function copyRequestAs(target: "curl" | "fetch") {
    try {
      const spec = tabsStore.buildHttpRequestSpec(tab);
      const res = target === "curl" ? await exportAsCurl(spec) : await exportAsFetch(spec);
      await navigator.clipboard.writeText(res.code);
      const label = target === "curl" ? "cURL" : "JS fetch";
      toastStore.success(
        res.redactedSecrets
          ? `Copied ${label} to clipboard (secrets redacted)`
          : `Copied ${label} to clipboard`,
      );
    } catch (err) {
      toastStore.error(`Export failed: ${formatKiteError(err)}`);
    }
  }

  function openSaveExampleModal() {
    if (!tab.response) return;
    if (tab.response.isBinary) {
      toastStore.error("Binary responses cannot be saved as YAML examples. Use Save File instead.");
      return;
    }
    tabsStore.saveExampleModalTabId = tab.id;
  }

  function startRenameExample(exampleId: string, currentName: string) {
    renamingExampleId = exampleId;
    renameExampleDraft = currentName;
    queueMicrotask(() => {
      renameExampleInputEl?.focus();
      renameExampleInputEl?.select();
    });
  }

  async function commitRenameExample() {
    if (!renamingExampleId) return;
    const id = renamingExampleId;
    const trimmed = renameExampleDraft.trim();
    renamingExampleId = null;
    renameExampleDraft = "";
    if (!trimmed) return;
    try {
      await tabsStore.renameResponseExample(tab.id, id, trimmed);
      toastStore.success(`Renamed example to "${trimmed}"`);
    } catch (err) {
      toastStore.error(`Rename failed: ${formatKiteError(err)}`);
    }
  }

  async function handleDeleteExample(exampleId: string, exampleName: string) {
    const ok = await confirmStore.ask({
      title: "Delete example response?",
      message: `Remove saved example "${exampleName}" from this request?`,
      confirmLabel: "Delete",
      danger: true,
    });
    if (!ok) return;
    try {
      await tabsStore.deleteResponseExample(tab.id, exampleId);
      toastStore.info(`Deleted example "${exampleName}"`);
    } catch (err) {
      toastStore.error(`Delete failed: ${formatKiteError(err)}`);
    }
  }

  async function copyExampleBody() {
    if (!selectedExample) return;
    await navigator.clipboard.writeText(formattedExampleBody);
    onNotify("Example body copied to clipboard");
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
  <!-- Unified Request Omnibar -->
  <div class="flex items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2">
    <div class="flex min-w-0 flex-1 items-center rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface-2)]/60 transition-all focus-within:border-[var(--accent)] focus-within:bg-[var(--bg-surface)] focus-within:ring-2 focus-within:ring-[var(--accent)]/15">
      <div class="relative flex shrink-0 items-center">
        <button
          type="button"
          aria-label="HTTP Method"
          aria-expanded={methodMenuOpen}
          onclick={() => (methodMenuOpen = !methodMenuOpen)}
          class="inline-flex h-8 items-center gap-1.5 rounded-l-lg px-3 font-mono-code text-xs font-bold transition-colors hover:bg-[var(--bg-hover)]/60 focus:outline-none focus-visible:bg-[var(--bg-hover)] {methodBadgeColor(tab.method)}"
        >
          <span>{isCustomMethod ? "CUSTOM" : tab.method.toUpperCase()}</span>
          <ChevronDown size={12} class="text-[var(--text-muted)]" />
        </button>

        {#if methodMenuOpen}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="fixed inset-0 z-30"
            onclick={() => (methodMenuOpen = false)}
            onkeydown={() => {}}
          ></div>
          <div class="absolute left-0 top-9 z-40 w-32 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-modal)]">
            {#each STANDARD_METHODS as m (m)}
              <button
                type="button"
                onclick={() => {
                  handleMethodSelect(m);
                  methodMenuOpen = false;
                }}
                class="flex w-full items-center justify-between rounded px-2.5 py-1.5 text-left font-mono-code text-xs font-bold hover:bg-[var(--bg-hover)] {methodBadgeColor(m)} {!isCustomMethod && tab.method.toUpperCase() === m
                  ? 'bg-[var(--accent-soft)]'
                  : ''}"
              >
                <span>{m}</span>
              </button>
            {/each}
            <div class="my-1 border-t border-[var(--border-subtle)]"></div>
            <button
              type="button"
              onclick={() => {
                handleMethodSelect("CUSTOM");
                methodMenuOpen = false;
              }}
              class="flex w-full items-center rounded px-2.5 py-1.5 text-left font-mono-code text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] {isCustomMethod
                ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                : ''}"
            >
              CUSTOM...
            </button>
          </div>
        {/if}
      </div>

      {#if isCustomMethod}
        <div class="h-4 w-px shrink-0 bg-[var(--border-subtle)]"></div>
        <input
          type="text"
          bind:value={tab.method}
          oninput={markDirty}
          placeholder="METHOD"
          class="h-8 w-20 shrink-0 rounded-none border-0 bg-transparent px-2 font-mono-code text-xs font-bold uppercase focus:border-0"
        />
      {/if}

      <div class="h-4 w-px shrink-0 bg-[var(--border-subtle)]"></div>

      <EnvVarInput
        bind:value={tab.url}
        oninput={markDirty}
        onpaste={(e) => void handleUrlPaste(e)}
        onkeydown={(e) => {
          if (e.key === "Enter" && !e.ctrlKey && !e.metaKey && !tab.sending) {
            void tabsStore.sendHttp(tab.id);
          }
        }}
        placeholder="https://api.example.com/v1/resource (or paste cURL)"
        class="h-8 flex-1"
      />
    </div>

    <button
      type="button"
      onclick={() => void tabsStore.sendHttp(tab.id)}
      class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-4 text-xs font-semibold shadow-xs transition-colors {tab.sending
        ? 'bg-[var(--danger)] text-white hover:opacity-90'
        : 'bg-[var(--accent)] text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]'}"
    >
      {#if tab.sending}
        <Square size={12} />
        Cancel
      {:else}
        <Play size={13} />
        Send
      {/if}
    </button>

    <button
      type="button"
      onclick={() => void tabsStore.saveTabWithFeedback(tab.id)}
      title="Save Request (Ctrl+S)"
      class="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <Save size={13} />
      <span class="hidden sm:inline">Save</span>
      {#if tab.dirty}
        <span class="h-1.5 w-1.5 rounded-full bg-[var(--warning)]"></span>
      {/if}
    </button>

    <div class="flex shrink-0 items-center overflow-hidden rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
      <button
        type="button"
        onclick={() => void copyRequestAs("curl")}
        title="Copy request as cURL (with secret redaction)"
        class="inline-flex h-8 items-center gap-1 px-2.5 text-[11px] font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Terminal size={12} />
        <span class="hidden lg:inline">cURL</span>
      </button>
      <div class="h-4 w-px bg-[var(--border-subtle)]"></div>
      <button
        type="button"
        onclick={() => void copyRequestAs("fetch")}
        title="Copy request as JS fetch (with secret redaction)"
        class="inline-flex h-8 items-center gap-1 px-2.5 text-[11px] font-medium text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Code2 size={12} />
        <span class="hidden lg:inline">fetch</span>
      </button>
    </div>
  </div>

  <VariablePreviewBar text={tab.url} />

  <!-- Split Request / Response -->
  <div class="flex min-h-0 flex-1 flex-col">
    <SplitPane direction={settingsStore.value.splitDirection} storageKey="http">
      {#snippet first()}
        <div class="flex h-full flex-col bg-[var(--bg-surface)]">
          <div class="no-scrollbar flex h-9 shrink-0 items-center gap-0.5 overflow-x-auto border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2">
            {#each [
              { id: "params", label: "Params", count: tab.params.filter((p) => p.enabled && p.key).length },
              { id: "headers", label: "Headers", count: tab.headers.filter((h) => h.enabled && h.key).length },
              { id: "auth", label: "Auth", count: tab.auth.type === "none" ? 0 : 1 },
              { id: "body", label: "Body", count: tab.body.type === "none" ? 0 : 1 },
              { id: "scripts", label: "Scripts", count: hasScriptsConfigured ? 1 : 0 },
              { id: "options", label: "Options", count: 0 },
            ] as st (st.id)}
              <button
                type="button"
                onclick={() => (tab.reqSubTab = st.id as typeof tab.reqSubTab)}
                class="relative flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.reqSubTab === st.id
                  ? 'border-[var(--accent)] text-[var(--text-primary)]'
                  : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
              >
                {st.label}
                {#if st.count > 0}
                  <span class="rounded-full px-1.5 py-0.2 text-[9.5px] tabular-nums {tab.reqSubTab === st.id
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                    : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'}">
                    {st.count}
                  </span>
                {/if}
              </button>
            {/each}
          </div>

          <div class="flex min-h-0 flex-1 flex-col overflow-auto">
            {#if tab.reqSubTab === "params"}
              <KeyValueEditor
                bind:items={tab.params}
                keyPlaceholder="Param"
                valuePlaceholder="Value"
                onchange={markDirty}
              />
            {:else if tab.reqSubTab === "headers"}
              <KeyValueEditor
                bind:items={tab.headers}
                keyPlaceholder="Header"
                valuePlaceholder="Value"
                onchange={markDirty}
              />
            {:else if tab.reqSubTab === "auth"}
              <AuthEditor bind:auth={tab.auth} onchange={markDirty} />
            {:else if tab.reqSubTab === "body"}
              <BodyEditor bind:body={tab.body} onchange={markDirty} />
            {:else if tab.reqSubTab === "scripts"}
              <ScriptEditorPane bind:scripts={tab.scripts} showPostResponse={true} onchange={markDirty} />
            {:else}
              <div class="flex max-w-md shrink-0 flex-col gap-3.5 p-4">
                <label class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Request Timeout (ms)</span>
                  <input
                    type="number"
                    min="0"
                    step="500"
                    bind:value={tab.timeoutMs}
                    oninput={markDirty}
                    class="h-8 w-32 px-2.5 font-mono-code text-xs"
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
                <div class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Follow Redirects</span>
                  <Checkbox
                    bind:checked={tab.followRedirects}
                    ariaLabel="Follow Redirects"
                    onchange={markDirty}
                  />
                </div>
                <div class="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                  <span>Use Cookie Jar (Auto Send & Store Set-Cookie)</span>
                  <Checkbox
                    bind:checked={tab.useCookieJar}
                    ariaLabel="Use Cookie Jar"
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
          {#if !tab.response}
            <div class="flex h-9 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2">
              <div class="flex h-full items-center gap-0.5">
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "body")}
                  class="h-full shrink-0 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab !== 'examples'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Response
                </button>
                {#if tab.examples.length > 0}
                  <button
                    type="button"
                    onclick={() => (tab.resSubTab = "examples")}
                    class="flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'examples'
                      ? 'border-[var(--accent)] text-[var(--text-primary)]'
                      : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                  >
                    <BookOpen size={12} />
                    Examples
                    <span class="rounded-full bg-[var(--accent-soft)] px-1.5 text-[9.5px] font-semibold text-[var(--accent)] tabular-nums">
                      {tab.examples.length}
                    </span>
                  </button>
                {/if}
              </div>
              <span class="pr-1 font-mono-code text-[10.5px] text-[var(--text-muted)]">Ctrl+Enter to send</span>
            </div>

            {#if tab.resSubTab === "examples" && tab.examples.length > 0}
              {@render examplesPanel()}
            {:else if tab.sending}
              <div class="flex flex-1 flex-col items-center justify-center gap-2 text-xs text-[var(--text-muted)]">
                <Loader2 size={22} class="animate-spin text-[var(--accent)]" />
                <span>Executing {tab.method} request...</span>
              </div>
            {:else if tab.error}
              <div class="m-4 rounded-lg border border-[var(--danger)]/40 bg-[var(--danger-soft)] p-3.5 text-xs text-[var(--danger)]">
                <div class="font-semibold">Request Failed</div>
                <div class="mt-1 break-all font-mono-code">{tab.error}</div>
              </div>
            {:else}
              <div class="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-center text-xs text-[var(--text-muted)]">
                <div class="flex h-10 w-10 items-center justify-center rounded-full bg-[var(--bg-surface-2)] text-[var(--text-muted)]">
                  <Play size={16} />
                </div>
                <p>
                  Enter a URL above and click <span class="font-medium text-[var(--text-secondary)]">Send</span> or press
                  <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-1.5 py-0.5 font-mono-code text-[10px]">Ctrl+Enter</kbd>
                </p>
              </div>
            {/if}
          {:else}
            <!-- Aligned h-9 Response Header Bar -->
            <div class="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2">
              <div class="no-scrollbar flex h-full min-w-0 items-center gap-0.5 overflow-x-auto">
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "body")}
                  class="h-full shrink-0 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'body'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Body
                </button>
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "headers")}
                  class="flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'headers'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Headers
                  <span class="rounded-full bg-[var(--bg-surface-2)] px-1.5 text-[9.5px] tabular-nums">
                    {tab.response.headers.length}
                  </span>
                </button>
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "cookies")}
                  class="flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'cookies'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Cookies
                  {#if tab.response.receivedCookies.length + tab.response.sentCookies.length > 0}
                    <span class="rounded-full bg-[var(--bg-surface-2)] px-1.5 text-[9.5px] tabular-nums">
                      {tab.response.receivedCookies.length + tab.response.sentCookies.length}
                    </span>
                  {/if}
                </button>
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "tests")}
                  class="flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'tests'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Tests
                  {#if scriptTests.length > 0}
                    <span
                      class="rounded-full px-1.5 text-[9.5px] font-semibold tabular-nums {scriptPassedCount === scriptTests.length
                        ? 'bg-[var(--success-soft)] text-[var(--success)]'
                        : 'bg-[var(--danger-soft)] text-[var(--danger)]'}"
                    >
                      {scriptPassedCount}/{scriptTests.length}
                    </span>
                  {:else if scriptError}
                    <span class="h-1.5 w-1.5 rounded-full bg-[var(--danger)]"></span>
                  {/if}
                </button>
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "console")}
                  class="flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'console'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Console
                  {#if scriptConsole.length > 0 || scriptError}
                    <span
                      class="rounded-full px-1.5 text-[9.5px] font-semibold tabular-nums {scriptError || scriptConsole.some((c) => c.level === 'error')
                        ? 'bg-[var(--danger-soft)] text-[var(--danger)]'
                        : scriptHasWarnOrErr
                          ? 'bg-[var(--warning-soft)] text-[var(--warning)]'
                          : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'}"
                    >
                      {scriptConsole.length + (scriptError ? 1 : 0)}
                    </span>
                  {/if}
                </button>
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "examples")}
                  class="flex h-full shrink-0 items-center gap-1 border-b-2 px-2 text-xs font-medium transition-colors {tab.resSubTab === 'examples'
                    ? 'border-[var(--accent)] text-[var(--text-primary)]'
                    : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                >
                  Examples
                  {#if tab.examples.length > 0}
                    <span class="rounded-full bg-[var(--accent-soft)] px-1.5 text-[9.5px] font-semibold text-[var(--accent)] tabular-nums">
                      {tab.examples.length}
                    </span>
                  {/if}
                </button>
              </div>

              <!-- Status & Metrics Pill -->
              <div
                class="flex shrink-0 items-center gap-2 text-[11px] tabular-nums"
                title="{tab.response.httpVersion} · TTFB: {tab.response.timing.ttfbMs} ms · Download: {tab.response.timing.downloadMs} ms"
              >
                {#if tab.sending}
                  <Loader2 size={13} class="animate-spin text-[var(--accent)]" />
                {/if}
                <span class="rounded px-1.5 py-0.5 font-mono-code font-bold {statusColorClass(tab.response.status)}">
                  {tab.response.status} {tab.response.statusText}
                </span>
                <span class="hidden xl:inline font-mono-code text-[10.5px] text-[var(--text-muted)]">
                  {tab.response.httpVersion}
                </span>
                <span class="text-[var(--text-secondary)]">
                  {formatDuration(tab.response.timing.totalMs)}
                </span>
                <span class="text-[var(--text-muted)]">·</span>
                <span class="text-[var(--text-secondary)]">
                  {formatBytes(tab.response.sizeBytes)}
                </span>
              </div>
            </div>

            {#if scriptError && tab.resSubTab !== "console" && tab.resSubTab !== "tests"}
              <div class="flex items-center justify-between gap-2 border-b border-[var(--danger)]/30 bg-[var(--danger-soft)] px-3 py-1.5 text-xs text-[var(--danger)]">
                <div class="flex min-w-0 items-center gap-1.5">
                  <AlertTriangle size={13} class="shrink-0" />
                  <span class="truncate font-mono-code text-[11px]">Script Error: {scriptError}</span>
                </div>
                <button
                  type="button"
                  onclick={() => (tab.resSubTab = "console")}
                  class="shrink-0 rounded bg-[var(--bg-surface)] px-2 py-0.5 text-[10.5px] font-semibold text-[var(--danger)] hover:opacity-90"
                >
                  View Console
                </button>
              </div>
            {/if}

            {#if tab.error}
              <div class="border-b border-[var(--danger)]/30 bg-[var(--danger-soft)] px-3 py-1.5 text-xs text-[var(--danger)]">
                Latest attempt failed: <span class="font-mono-code">{tab.error}</span>
              </div>
            {/if}

            <!-- Large Response Guard Banner -->
            {#if tab.response.isTruncated}
              <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-1.5 text-xs text-[var(--warning)]">
                <div class="flex items-center gap-2">
                  <AlertTriangle size={14} class="shrink-0" />
                  <span>
                    Large response ({formatBytes(tab.response.sizeBytes)}). Showing first {formatBytes(tab.response.previewBytes)}.
                  </span>
                </div>
                <div class="flex items-center gap-1.5">
                  <button
                    type="button"
                    onclick={handleSaveResponseToFile}
                    class="inline-flex items-center gap-1 rounded bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-primary)] shadow-xs hover:bg-[var(--bg-hover)]"
                  >
                    <Download size={12} />
                    Save to File
                  </button>
                  {#if !tab.response.isBinary}
                    <button
                      type="button"
                      disabled={tab.loadingFull}
                      onclick={() => void tabsStore.loadFullHttpBody(tab.id)}
                      class="inline-flex items-center gap-1 rounded bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-primary)] shadow-xs hover:bg-[var(--bg-hover)] disabled:opacity-50"
                    >
                      <FileText size={12} />
                      {tab.loadingFull ? "Loading..." : "Load Full"}
                    </button>
                  {/if}
                </div>
              </div>
            {/if}

            <!-- Response Sub-tab Content -->
            {#if tab.resSubTab === "body"}
              {#if tab.response.isBinary}
                <div class="flex flex-1 flex-col items-center justify-center gap-3 p-8 text-center text-xs">
                  <div class="font-mono-code text-[var(--text-primary)]">{tab.response.bodyText}</div>
                  {#if tab.response.tempFilePath}
                    <button
                      type="button"
                      onclick={handleSaveResponseToFile}
                      class="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
                    >
                      <Download size={13} />
                      Save Binary to File
                    </button>
                  {/if}
                </div>
              {:else}
                <div class="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1">
                  <div class="flex items-center gap-2 text-[11px] text-[var(--text-muted)]">
                    <span class="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 font-mono-code text-[10.5px] uppercase text-[var(--text-secondary)]">
                      {responseLang}
                    </span>
                    {#if tab.response.contentType}
                      <span class="max-w-[240px] truncate font-mono-code text-[10.5px]">
                        {tab.response.contentType}
                      </span>
                    {/if}
                  </div>
                  <div class="flex items-center gap-1.5">
                    <div class="flex items-center rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5 text-[11px]">
                      <button
                        type="button"
                        onclick={() => (tab.prettyMode = true)}
                        class="rounded px-2 py-0.2 {tab.prettyMode
                          ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent)]'
                          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                      >
                        Pretty
                      </button>
                      <button
                        type="button"
                        onclick={() => (tab.prettyMode = false)}
                        class="rounded px-2 py-0.2 {!tab.prettyMode
                          ? 'bg-[var(--accent-soft)] font-medium text-[var(--accent)]'
                          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                      >
                        Raw
                      </button>
                    </div>
                    <button
                      type="button"
                      onclick={openSaveExampleModal}
                      title="Save this response as a reusable example in this request"
                      class="inline-flex items-center gap-1 rounded border border-[var(--accent)]/40 bg-[var(--accent-soft)] px-2 py-0.5 text-[11px] font-medium text-[var(--accent)] hover:bg-[var(--accent)]/20"
                    >
                      <BookmarkPlus size={11} />
                      Save Example
                    </button>
                    <button
                      type="button"
                      onclick={copyResponseBody}
                      title="Copy response body"
                      class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                    >
                      <Copy size={11} />
                      Copy
                    </button>
                    <button
                      type="button"
                      onclick={handleSaveResponseToFile}
                      title="Export response body to a local file"
                      class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                    >
                      <Download size={11} />
                      Save File
                    </button>
                  </div>
                </div>
                <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
                  <CodeEditor
                    value={formattedResponseBody}
                    language={tab.prettyMode ? responseLang : "text"}
                    readOnly={true}
                    bare={true}
                  />
                </div>
              {/if}
            {:else if tab.resSubTab === "headers"}
              <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1 text-[11px] text-[var(--text-muted)]">
                <span>{tab.response.headers.length} headers</span>
                {#if tab.response.headers.length > 0}
                  <button
                    type="button"
                    onclick={copyResponseHeaders}
                    class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                  >
                    <Copy size={11} />
                    Copy All
                  </button>
                {/if}
              </div>
              <div class="min-h-0 flex-1 overflow-auto">
                {#each tab.response.headers as h, idx (idx)}
                  <div class="grid grid-cols-[minmax(130px,1fr)_2fr] border-b border-[var(--border-subtle)] font-mono-code text-xs hover:bg-[var(--bg-hover)]/40">
                    <span class="break-all border-r border-[var(--border-subtle)] px-3 py-1.5 font-medium text-[var(--text-secondary)]">
                      {h.key}
                    </span>
                    <span class="break-all px-3 py-1.5 text-[var(--text-primary)]">{h.value}</span>
                  </div>
                {/each}
              </div>
            {:else if tab.resSubTab === "cookies"}
              <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-auto p-3 text-xs">
                <div>
                  <h4 class="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                    Received (Set-Cookie) — {tab.response.receivedCookies.length}
                  </h4>
                  {#if tab.response.receivedCookies.length === 0}
                    <p class="text-[var(--text-muted)]">No Set-Cookie headers in this response.</p>
                  {:else}
                    <div class="overflow-hidden rounded border border-[var(--border-subtle)]">
                      <div class="grid grid-cols-[1fr_1.4fr_1fr_64px_95px] bg-[var(--bg-surface-2)]/65 px-2.5 py-1 text-[11px] font-medium text-[var(--text-muted)]">
                        <span>Name</span>
                        <span>Value</span>
                        <span>Domain</span>
                        <span>Path</span>
                        <span>Flags</span>
                      </div>
                      {#each tab.response.receivedCookies as c (c.id)}
                        <div class="grid grid-cols-[1fr_1.4fr_1fr_64px_95px] gap-1.5 border-t border-[var(--border-subtle)] px-2.5 py-1.5 font-mono-code text-[11px]">
                          <span class="truncate font-semibold text-[var(--accent)]">{c.name}</span>
                          <span class="truncate text-[var(--text-primary)]" title={c.value}>{c.value}</span>
                          <span class="truncate text-[var(--text-secondary)]">{c.domain}</span>
                          <span class="truncate text-[var(--text-muted)]">{c.path}</span>
                          <span class="text-[10px] text-[var(--text-muted)]">
                            {[c.secure ? "Secure" : "", c.httpOnly ? "HttpOnly" : ""].filter(Boolean).join(" ") || "—"}
                          </span>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>

                <div>
                  <h4 class="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                    Sent from Cookie Jar — {tab.response.sentCookies.length}
                  </h4>
                  {#if tab.response.sentCookies.length === 0}
                    <p class="text-[var(--text-muted)]">No cookies sent from Cookie Jar.</p>
                  {:else}
                    <div class="overflow-hidden rounded border border-[var(--border-subtle)]">
                      <div class="grid grid-cols-[1fr_1.4fr_1fr_64px] bg-[var(--bg-surface-2)]/65 px-2.5 py-1 text-[11px] font-medium text-[var(--text-muted)]">
                        <span>Name</span>
                        <span>Value</span>
                        <span>Domain</span>
                        <span>Path</span>
                      </div>
                      {#each tab.response.sentCookies as c (c.id)}
                        <div class="grid grid-cols-[1fr_1.4fr_1fr_64px] gap-1.5 border-t border-[var(--border-subtle)] px-2.5 py-1.5 font-mono-code text-[11px]">
                          <span class="truncate font-semibold text-[var(--accent)]">{c.name}</span>
                          <span class="truncate text-[var(--text-primary)]" title={c.value}>{c.value}</span>
                          <span class="truncate text-[var(--text-secondary)]">{c.domain}</span>
                          <span class="truncate text-[var(--text-muted)]">{c.path}</span>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              </div>
            {:else if tab.resSubTab === "tests"}
              <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-auto p-3 text-xs">
                {#if scriptError}
                  <div class="rounded border border-[var(--danger)]/40 bg-[var(--danger-soft)] p-2.5 font-mono-code text-[var(--danger)]">
                    Script Error: {scriptError}
                  </div>
                {/if}
                {#if scriptTests.length === 0}
                  <div class="rounded border border-dashed border-[var(--border-subtle)] p-6 text-center text-[var(--text-muted)]">
                    No assertions recorded. Use <code class="font-mono-code">test("name", () =&gt; expect(res).toHaveStatus(200))</code> in Post-response script.
                  </div>
                {:else}
                  {#each scriptTests as t, idx (idx)}
                    <div class="rounded border px-3 py-2 {t.passed
                      ? 'border-[var(--success)]/30 bg-[var(--success-soft)]'
                      : 'border-[var(--danger)]/40 bg-[var(--danger-soft)]'}">
                      <div class="flex items-center justify-between gap-2">
                        <div class="flex items-center gap-2 font-medium {t.passed
                          ? 'text-[var(--success)]'
                          : 'text-[var(--danger)]'}">
                          {#if t.passed}
                            <CheckCircle2 size={14} />
                          {:else}
                            <XCircle size={14} />
                          {/if}
                          <span>{t.name}</span>
                        </div>
                        <span class="font-mono-code text-[10.5px] text-[var(--text-muted)] tabular-nums">
                          {t.durationMs} ms
                        </span>
                      </div>
                      {#if t.error}
                        <div class="mt-1 break-all font-mono-code text-[11px] text-[var(--danger)]">
                          {t.error}
                        </div>
                      {/if}
                    </div>
                  {/each}
                {/if}
              </div>
            {:else if tab.resSubTab === "examples"}
              {@render examplesPanel()}
            {:else}
              <div class="flex min-h-0 flex-1 flex-col gap-1.5 overflow-auto p-3 text-xs">
                {#if scriptError}
                  <div class="rounded border border-[var(--danger)]/40 bg-[var(--danger-soft)] p-2.5 font-mono-code text-[var(--danger)]">
                    Script Error: {scriptError}
                  </div>
                {/if}
                {#if scriptConsole.length === 0 && !scriptError}
                  <div class="flex flex-col items-center justify-center gap-1 rounded border border-dashed border-[var(--border-subtle)] p-6 text-[var(--text-muted)]">
                    <Terminal size={18} />
                    <span>No console output from Pre-request or Post-response scripts.</span>
                  </div>
                {:else}
                  {#each scriptConsole as entry, idx (idx)}
                    <div class="flex items-start gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-2.5 py-1.5 font-mono-code text-[11.5px]">
                      <span class="shrink-0 text-[10px] text-[var(--text-muted)] tabular-nums">
                        {formatTime(entry.timestampMs)}
                      </span>
                      <span class="shrink-0 rounded bg-[var(--bg-surface)] px-1.5 py-0.2 text-[10px] uppercase text-[var(--text-secondary)]">
                        {entry.phase === "preRequest" ? "PRE" : "POST"}
                      </span>
                      <span class="shrink-0 text-[10px] font-bold uppercase {entry.level === 'error'
                        ? 'text-[var(--danger)]'
                        : entry.level === 'warn'
                          ? 'text-[var(--warning)]'
                          : entry.level === 'info'
                            ? 'text-[var(--accent)]'
                            : 'text-[var(--text-muted)]'}">
                        {entry.level}
                      </span>
                      <span class="min-w-0 flex-1 whitespace-pre-wrap break-all text-[var(--text-primary)]">
                        {entry.message}
                      </span>
                    </div>
                  {/each}
                {/if}
              </div>
            {/if}
          {/if}
        </div>
      {/snippet}
    </SplitPane>
  </div>
</div>

{#snippet examplesPanel()}
  {#if tab.examples.length === 0}
    <div class="flex flex-1 flex-col items-center justify-center gap-2.5 p-6 text-center text-xs text-[var(--text-muted)]">
      <div class="flex h-10 w-10 items-center justify-center rounded-full bg-[var(--bg-surface-2)] text-[var(--text-muted)]">
        <BookOpen size={16} />
      </div>
      <p>No saved example responses for this request yet.</p>
      {#if tab.response && !tab.response.isBinary}
        <button
          type="button"
          onclick={openSaveExampleModal}
          class="inline-flex items-center gap-1.5 rounded-md bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
        >
          <BookmarkPlus size={13} />
          Save Current Response as Example
        </button>
      {/if}
    </div>
  {:else}
    <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
      <!-- Saved Examples Strip -->
      <div class="no-scrollbar flex shrink-0 items-center gap-1 overflow-x-auto border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-2 py-1.5">
        {#each tab.examples as ex (ex.id)}
          {@const active = selectedExample?.id === ex.id}
          <button
            type="button"
            onclick={() => (tab.selectedExampleId = ex.id)}
            class="inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2 py-1 text-[11px] transition-colors {active
              ? 'border-[var(--accent)]/50 bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-2xs'
              : 'border-transparent text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
          >
            <span class="rounded px-1 py-0.2 font-mono-code text-[10px] font-bold {statusColorClass(ex.status)}">
              {ex.status}
            </span>
            <span class="max-w-[160px] truncate font-medium">{ex.name}</span>
          </button>
        {/each}
        {#if tab.response && !tab.response.isBinary}
          <button
            type="button"
            onclick={openSaveExampleModal}
            title="Save current live response as a new example"
            class="ml-auto inline-flex shrink-0 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <BookmarkPlus size={11} />
            New
          </button>
        {/if}
      </div>

      {#if selectedExample}
        <!-- Example Detail Header -->
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5">
          <div class="flex min-w-0 items-center gap-2">
            <span class="shrink-0 rounded px-1.5 py-0.5 font-mono-code text-[11px] font-bold {statusColorClass(selectedExample.status)}">
              {selectedExample.status} {selectedExample.statusText}
            </span>
            {#if renamingExampleId === selectedExample.id}
              <form
                onsubmit={(e) => {
                  e.preventDefault();
                  void commitRenameExample();
                }}
                class="flex items-center gap-1"
              >
                <input
                  bind:this={renameExampleInputEl}
                  type="text"
                  bind:value={renameExampleDraft}
                  onkeydown={(e) => {
                    if (e.key === "Escape") {
                      e.preventDefault();
                      renamingExampleId = null;
                      renameExampleDraft = "";
                    }
                  }}
                  onblur={() => void commitRenameExample()}
                  class="h-6 w-44 px-1.5 text-xs"
                />
              </form>
            {:else}
              <span class="truncate text-xs font-semibold text-[var(--text-primary)]">
                {selectedExample.name}
              </span>
            {/if}
            {#if selectedExample.contentType}
              <span class="hidden md:inline max-w-[200px] truncate font-mono-code text-[10.5px] text-[var(--text-muted)]">
                {selectedExample.contentType}
              </span>
            {/if}
          </div>

          <div class="flex shrink-0 items-center gap-1.5">
            <div class="flex items-center rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/60 p-0.5 text-[11px]">
              <button
                type="button"
                onclick={() => (exampleDetailTab = "body")}
                class="rounded px-2 py-0.2 {exampleDetailTab === 'body'
                  ? 'bg-[var(--bg-surface)] font-medium text-[var(--text-primary)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
              >
                Body
              </button>
              <button
                type="button"
                onclick={() => (exampleDetailTab = "headers")}
                class="rounded px-2 py-0.2 {exampleDetailTab === 'headers'
                  ? 'bg-[var(--bg-surface)] font-medium text-[var(--text-primary)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
              >
                Headers ({selectedExample.headers.length})
              </button>
            </div>

            {#if exampleDetailTab === "body"}
              <button
                type="button"
                onclick={() => (examplePrettyMode = !examplePrettyMode)}
                class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              >
                {examplePrettyMode ? "Pretty" : "Raw"}
              </button>
              <button
                type="button"
                onclick={copyExampleBody}
                title="Copy example body"
                class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              >
                <Copy size={11} />
                Copy
              </button>
            {/if}

            <button
              type="button"
              onclick={() => startRenameExample(selectedExample.id, selectedExample.name)}
              title="Rename example"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
            >
              <Pencil size={12} />
            </button>
            <button
              type="button"
              onclick={() => void handleDeleteExample(selectedExample.id, selectedExample.name)}
              title="Delete example"
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
            >
              <Trash2 size={12} />
            </button>
          </div>
        </div>

        {#if exampleDetailTab === "body"}
          <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
            <CodeEditor
              value={formattedExampleBody}
              language={examplePrettyMode ? selectedExampleLang : "text"}
              readOnly={true}
              bare={true}
            />
          </div>
        {:else}
          <div class="min-h-0 flex-1 overflow-auto">
            {#if selectedExample.headers.length === 0}
              <div class="p-4 text-center text-xs text-[var(--text-muted)]">
                No headers stored in this example.
              </div>
            {:else}
              {#each selectedExample.headers as h, idx (idx)}
                <div class="grid grid-cols-[minmax(130px,1fr)_2fr] border-b border-[var(--border-subtle)] font-mono-code text-xs hover:bg-[var(--bg-hover)]/40">
                  <span class="break-all border-r border-[var(--border-subtle)] px-3 py-1.5 font-medium text-[var(--text-secondary)]">
                    {h.key}
                  </span>
                  <span class="break-all px-3 py-1.5 text-[var(--text-primary)]">{h.value}</span>
                </div>
              {/each}
            {/if}
          </div>
        {/if}
      {/if}
    </div>
  {/if}
{/snippet}
