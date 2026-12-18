<script lang="ts">
  import { AlertTriangle, BookmarkPlus, X } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import { MAX_EXAMPLE_BODY_BYTES, tabsStore } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { formatBytes, statusColorClass } from "$lib/utils/format";

  let name = $state<string>("");
  let includeHeaders = $state<boolean>(true);
  let stripSetCookie = $state<boolean>(true);
  let saving = $state<boolean>(false);
  let errorMsg = $state<string | null>(null);
  let nameInputEl = $state<HTMLInputElement | null>(null);

  let targetTab = $derived.by(() => {
    const t = tabsStore.tabs.find((item) => item.id === tabsStore.saveExampleModalTabId);
    return t && t.kind === "http" && t.response ? t : null;
  });

  let willTruncate = $derived(
    Boolean(
      targetTab?.response &&
        (targetTab.response.isTruncated ||
          targetTab.response.bodyText.length > MAX_EXAMPLE_BODY_BYTES),
    ),
  );

  $effect(() => {
    if (targetTab?.response) {
      const resp = targetTab.response;
      const defaultName = resp.statusText
        ? `${resp.status} ${resp.statusText}`
        : `HTTP ${resp.status}`;
      name = defaultName;
      includeHeaders = true;
      stripSetCookie = true;
      errorMsg = null;
      queueMicrotask(() => {
        nameInputEl?.focus();
        nameInputEl?.select();
      });
    }
  });

  function closeModal() {
    tabsStore.saveExampleModalTabId = null;
  }

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!targetTab || !name.trim() || saving) return;
    saving = true;
    errorMsg = null;
    try {
      const res = await tabsStore.saveResponseExample(targetTab.id, {
        name: name.trim(),
        includeHeaders,
        stripSetCookie,
      });
      if (res) {
        tabsStore.saveExampleModalTabId = null;
        if (res.savedToDisk) {
          toastStore.success(
            res.truncated
              ? `Saved example "${name.trim()}" (body capped at ${formatBytes(MAX_EXAMPLE_BODY_BYTES)})`
              : `Saved example "${name.trim()}"`,
          );
        } else {
          toastStore.info(
            `Saved example "${name.trim()}" in tab — press Ctrl+S to save request to workspace`,
          );
        }
      }
    } catch (err) {
      errorMsg = formatKiteError(err);
    } finally {
      saving = false;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (targetTab && e.key === "Escape") {
      e.preventDefault();
      closeModal();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if targetTab?.response}
  {@const resp = targetTab.response}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget) closeModal();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="save-example-modal-title"
      class="w-full max-w-md rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-modal)]"
    >
      <form onsubmit={handleSubmit}>
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
          <div class="flex items-center gap-2">
            <BookmarkPlus size={15} class="text-[var(--accent)]" />
            <h2 id="save-example-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
              Save Example Response
            </h2>
          </div>
          <button
            type="button"
            onclick={closeModal}
            aria-label="Close save example dialog"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
          >
            <X size={15} />
          </button>
        </div>

        <div class="mt-4 flex flex-col gap-3 text-xs">
          <div class="flex items-center justify-between rounded bg-[var(--bg-surface-2)] px-2.5 py-1.5">
            <div class="flex items-center gap-2">
              <span class="rounded px-1.5 py-0.5 font-mono-code font-bold {statusColorClass(resp.status)}">
                {resp.status} {resp.statusText}
              </span>
              {#if resp.contentType}
                <span class="max-w-[180px] truncate font-mono-code text-[10.5px] text-[var(--text-muted)]">
                  {resp.contentType}
                </span>
              {/if}
            </div>
            <span class="font-mono-code text-[10.5px] text-[var(--text-muted)] tabular-nums">
              {formatBytes(resp.sizeBytes)}
            </span>
          </div>

          <label class="flex flex-col gap-1">
            <span class="font-medium text-[var(--text-secondary)]">Example Name</span>
            <input
              bind:this={nameInputEl}
              type="text"
              bind:value={name}
              required
              placeholder="e.g. 200 OK - Success"
              class="px-2.5 py-1.5"
            />
          </label>

          <div class="flex flex-col gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 p-2.5">
            <div class="flex items-center justify-between text-[var(--text-secondary)]">
              <span>Include response headers ({resp.headers.length})</span>
              <Checkbox bind:checked={includeHeaders} ariaLabel="Include response headers" />
            </div>
            {#if includeHeaders}
              <div class="flex items-center justify-between text-[var(--text-secondary)]">
                <span>Strip <code class="font-mono-code">Set-Cookie</code> headers (Git-safe)</span>
                <Checkbox bind:checked={stripSetCookie} ariaLabel="Strip Set-Cookie headers" />
              </div>
            {/if}
          </div>

          {#if willTruncate}
            <div class="flex items-start gap-2 rounded border border-[var(--warning)]/40 bg-[var(--warning-soft)] p-2 text-[11px] text-[var(--warning)]">
              <AlertTriangle size={14} class="mt-0.5 shrink-0" />
              <span>
                Large response detected. Only the first {formatBytes(MAX_EXAMPLE_BODY_BYTES)} will be saved to keep YAML files Git-friendly.
              </span>
            </div>
          {/if}

          {#if !targetTab.relPath}
            <div class="text-[11px] text-[var(--text-muted)]">
              This request isn't saved to the workspace yet. The example will be kept in this tab until you save with <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-1 py-0.2 font-mono-code text-[10px]">Ctrl+S</kbd>.
            </div>
          {/if}

          {#if errorMsg}
            <div class="rounded bg-[var(--danger-soft)] p-2 text-xs text-[var(--danger)]">
              {errorMsg}
            </div>
          {/if}
        </div>

        <div class="mt-5 flex justify-end gap-2">
          <button
            type="button"
            onclick={closeModal}
            class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={saving || !name.trim()}
            class="rounded bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            {saving ? "Saving..." : "Save Example"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
