<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import {
    AlertTriangle,
    CheckCircle2,
    FileCode2,
    FolderInput,
    Terminal,
    Upload,
    X,
  } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import {
    importOpenapiFile,
    importPostmanFile,
    parseCurlCommand,
  } from "$lib/api/importer";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";
  import type { ImportSummary } from "$lib/types/importer";

  interface Props {
    open: boolean;
    onClose: () => void;
    onNotify: (msg: string) => void;
  }

  let { open, onClose, onNotify }: Props = $props();

  let activeTab = $state<"curl" | "postman" | "openapi">("curl");
  let curlText = $state<string>("");
  let postmanFilePath = $state<string>("");
  let postmanFolder = $state<string>("");
  let openapiFilePath = $state<string>("");
  let openapiFolder = $state<string>("");

  let busy = $state<boolean>(false);
  let errorMsg = $state<string | null>(null);
  let summary = $state<ImportSummary | null>(null);

  let activeIsHttp = $derived(tabsStore.activeTab?.kind === "http");

  $effect(() => {
    if (open) {
      errorMsg = null;
      summary = null;
    }
  });

  function switchTab(next: "curl" | "postman" | "openapi") {
    activeTab = next;
    errorMsg = null;
    summary = null;
  }

  async function handleImportCurl(target: "new" | "active") {
    const trimmed = curlText.trim();
    if (!trimmed) {
      errorMsg = "Paste a cURL command first.";
      return;
    }

    busy = true;
    errorMsg = null;
    try {
      const doc = await parseCurlCommand(trimmed);
      if (target === "active" && tabsStore.activeTab?.kind === "http") {
        tabsStore.populateHttpTabFromDocument(tabsStore.activeTab.id, doc);
        onNotify("Populated active HTTP tab from cURL");
      } else {
        tabsStore.openFromDocument(doc);
        onNotify("Opened new HTTP tab from cURL");
      }
      onClose();
    } catch (err) {
      errorMsg = formatKiteError(err);
    } finally {
      busy = false;
    }
  }

  async function pickFile(kind: "postman" | "openapi") {
    errorMsg = null;
    const filters =
      kind === "postman"
        ? [{ name: "Postman Collection JSON", extensions: ["json"] }]
        : [{ name: "OpenAPI 3.x Spec", extensions: ["yaml", "yml", "json"] }];

    const selected = await openDialog({
      multiple: false,
      directory: false,
      filters,
      title:
        kind === "postman"
          ? "Select Postman Collection v2.1 JSON"
          : "Select OpenAPI 3.x Specification (YAML/JSON)",
    });

    if (typeof selected === "string") {
      if (kind === "postman") {
        postmanFilePath = selected;
      } else {
        openapiFilePath = selected;
      }
    }
  }

  async function handleCollectionImport(kind: "postman" | "openapi") {
    const root = workspaceStore.rootPath;
    if (!root) {
      errorMsg = "Open or initialize a Kite workspace before importing.";
      return;
    }

    const filePath = (kind === "postman" ? postmanFilePath : openapiFilePath).trim();
    if (!filePath) {
      errorMsg = `Choose a ${kind === "postman" ? "Postman v2.1 JSON" : "OpenAPI 3.x"} file first.`;
      return;
    }

    const targetFolder =
      (kind === "postman" ? postmanFolder : openapiFolder).trim() || null;

    busy = true;
    errorMsg = null;
    summary = null;
    try {
      const res =
        kind === "postman"
          ? await importPostmanFile(root, filePath, targetFolder)
          : await importOpenapiFile(root, filePath, targetFolder);
      summary = res;
      await workspaceStore.refreshTree();
      onNotify(
        `Imported ${res.importedRequests} request${res.importedRequests === 1 ? "" : "s"} from "${res.sourceName}"`,
      );
    } catch (err) {
      errorMsg = formatKiteError(err);
    } finally {
      busy = false;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape" && !busy) {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget && !busy) onClose();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="import-modal-title"
      class="flex w-full max-w-2xl flex-col overflow-hidden rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-[var(--shadow-modal)]"
    >
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
        <div>
          <h3 id="import-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Import Request or Collection
          </h3>
          <p class="mt-0.5 text-[11px] text-[var(--text-muted)]">
            Convert cURL commands or import Postman v2.1 &amp; OpenAPI 3.x specs directly into your workspace collections.
          </p>
        </div>
        <button
          type="button"
          onclick={onClose}
          disabled={busy}
          class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
        >
          <X size={16} />
        </button>
      </div>

      <div class="flex items-center gap-1 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-4 pt-2">
        <button
          type="button"
          onclick={() => switchTab("curl")}
          class="inline-flex items-center gap-1.5 border-b-2 px-3 py-1.5 text-xs font-medium transition-colors {activeTab === 'curl'
            ? 'border-[var(--accent)] text-[var(--text-primary)]'
            : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-secondary)]'}"
        >
          <Terminal size={13} />
          Paste cURL
        </button>
        <button
          type="button"
          onclick={() => switchTab("postman")}
          class="inline-flex items-center gap-1.5 border-b-2 px-3 py-1.5 text-xs font-medium transition-colors {activeTab === 'postman'
            ? 'border-[var(--accent)] text-[var(--text-primary)]'
            : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-secondary)]'}"
        >
          <FolderInput size={13} />
          Postman v2.1
        </button>
        <button
          type="button"
          onclick={() => switchTab("openapi")}
          class="inline-flex items-center gap-1.5 border-b-2 px-3 py-1.5 text-xs font-medium transition-colors {activeTab === 'openapi'
            ? 'border-[var(--accent)] text-[var(--text-primary)]'
            : 'border-transparent text-[var(--text-muted)] hover:text-[var(--text-secondary)]'}"
        >
          <FileCode2 size={13} />
          OpenAPI 3.x
        </button>
      </div>

      <div class="space-y-4 p-4 text-xs">
        {#if activeTab === "curl"}
          <div>
            <label class="mb-1.5 block font-medium text-[var(--text-secondary)]" for="curl-import-textarea">
              cURL Command
            </label>
            <textarea
              id="curl-import-textarea"
              rows={7}
              bind:value={curlText}
              placeholder={`curl -X POST https://api.example.com/v1/users \\\n  -H "Authorization: Bearer {{token}}" \\\n  -H "Content-Type: application/json" \\\n  -d '{"name":"Kite"}'`}
              class="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] p-2.5 font-mono-code text-xs text-[var(--text-primary)] focus:border-[var(--accent)] focus:outline-none"
            ></textarea>
            <p class="mt-1.5 text-[11px] text-[var(--text-muted)]">
              Tip: You can also paste any <code class="font-mono-code">curl ...</code> command directly into an HTTP request's URL bar.
            </p>
          </div>
        {:else if activeTab === "postman"}
          {#if !workspaceStore.rootPath}
            <div class="flex items-center gap-2 rounded border border-[var(--warning)]/40 bg-[var(--warning-soft)] p-3 text-[var(--warning)]">
              <AlertTriangle size={15} class="shrink-0" />
              <span>Open or initialize a workspace first so imported collections have a destination.</span>
            </div>
          {/if}

          <div>
            <span class="mb-1.5 block font-medium text-[var(--text-secondary)]">
              Postman Collection v2.1 File (.json)
            </span>
            <div class="flex items-center gap-2">
              <input
                type="text"
                bind:value={postmanFilePath}
                placeholder="/path/to/collection.postman_collection.json"
                class="h-8 min-w-0 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 font-mono-code text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onclick={() => void pickFile("postman")}
                class="inline-flex h-8 items-center gap-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              >
                <Upload size={13} />
                Browse
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1.5 block font-medium text-[var(--text-secondary)]" for="postman-folder-input">
              Target Folder under <code class="font-mono-code">collections/</code> (optional)
            </label>
            <input
              id="postman-folder-input"
              type="text"
              bind:value={postmanFolder}
              placeholder="Defaults to slugified collection name"
              class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 font-mono-code text-xs text-[var(--text-primary)]"
            />
          </div>
        {:else}
          {#if !workspaceStore.rootPath}
            <div class="flex items-center gap-2 rounded border border-[var(--warning)]/40 bg-[var(--warning-soft)] p-3 text-[var(--warning)]">
              <AlertTriangle size={15} class="shrink-0" />
              <span>Open or initialize a workspace first so imported collections have a destination.</span>
            </div>
          {/if}

          <div>
            <span class="mb-1.5 block font-medium text-[var(--text-secondary)]">
              OpenAPI 3.0 / 3.1 Specification (.yaml, .yml, .json)
            </span>
            <div class="flex items-center gap-2">
              <input
                type="text"
                bind:value={openapiFilePath}
                placeholder="/path/to/openapi.yaml"
                class="h-8 min-w-0 flex-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 font-mono-code text-xs text-[var(--text-primary)]"
              />
              <button
                type="button"
                onclick={() => void pickFile("openapi")}
                class="inline-flex h-8 items-center gap-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              >
                <Upload size={13} />
                Browse
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1.5 block font-medium text-[var(--text-secondary)]" for="openapi-folder-input">
              Target Folder under <code class="font-mono-code">collections/</code> (optional)
            </label>
            <input
              id="openapi-folder-input"
              type="text"
              bind:value={openapiFolder}
              placeholder="Defaults to slugified spec title"
              class="h-8 w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 font-mono-code text-xs text-[var(--text-primary)]"
            />
          </div>
        {/if}

        {#if errorMsg}
          <div class="rounded border border-[var(--danger)]/40 bg-[var(--danger-soft)] p-2.5 text-xs text-[var(--danger)]">
            {errorMsg}
          </div>
        {/if}

        {#if summary}
          <div class="space-y-1.5 rounded border border-[var(--success)]/40 bg-[var(--success-soft)] p-3 text-xs">
            <div class="flex items-center gap-1.5 font-semibold text-[var(--success)]">
              <CheckCircle2 size={14} />
              Imported "{summary.sourceName}"
            </div>
            <div class="text-[var(--text-secondary)]">
              Created <span class="font-semibold text-[var(--text-primary)]">{summary.importedRequests}</span> request(s)
              and <span class="font-semibold text-[var(--text-primary)]">{summary.createdFolders}</span> folder(s)
              under <code class="font-mono-code">collections/{summary.targetFolder}</code>.
            </div>
            {#if summary.skipped.length > 0}
              <div class="pt-1 text-[11px] text-[var(--text-muted)]">
                <div class="font-medium text-[var(--warning)]">Skipped ({summary.skipped.length}):</div>
                <ul class="mt-0.5 max-h-24 list-disc space-y-0.5 overflow-y-auto pl-4">
                  {#each summary.skipped as item, idx (idx)}
                    <li>{item}</li>
                  {/each}
                </ul>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <div class="flex items-center justify-end gap-2 border-t border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-4 py-3">
        <button
          type="button"
          onclick={onClose}
          disabled={busy}
          class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
        >
          {summary ? "Done" : "Cancel"}
        </button>

        {#if activeTab === "curl"}
          {#if activeIsHttp}
            <button
              type="button"
              onclick={() => void handleImportCurl("active")}
              disabled={busy}
              class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
            >
              Replace Active Tab
            </button>
          {/if}
          <button
            type="button"
            onclick={() => void handleImportCurl("new")}
            disabled={busy}
            class="rounded bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            {busy ? "Parsing..." : "Open in New Tab"}
          </button>
        {:else if activeTab === "postman"}
          <button
            type="button"
            onclick={() => void handleCollectionImport("postman")}
            disabled={busy || !workspaceStore.rootPath}
            class="rounded bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            {busy ? "Importing..." : "Import Postman Collection"}
          </button>
        {:else}
          <button
            type="button"
            onclick={() => void handleCollectionImport("openapi")}
            disabled={busy || !workspaceStore.rootPath}
            class="rounded bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            {busy ? "Importing..." : "Import OpenAPI Spec"}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}
