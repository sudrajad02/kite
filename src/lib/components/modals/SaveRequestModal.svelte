<script lang="ts">
  import { FolderPlus, X } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";
  import { slugifyFilename } from "$lib/utils/format";

  let name = $state<string>("");
  let folder = $state<string>("");
  let customFolder = $state<boolean>(false);
  let errorMsg = $state<string | null>(null);
  let nameInputEl = $state<HTMLInputElement | null>(null);

  let targetTab = $derived(
    tabsStore.tabs.find((t) => t.id === tabsStore.saveModalTabId) ?? null,
  );
  let folders = $derived(workspaceStore.collectFolderPaths());

  $effect(() => {
    if (targetTab) {
      name = targetTab.title;
      folder = "";
      customFolder = false;
      errorMsg = null;
      queueMicrotask(() => {
        nameInputEl?.focus();
        nameInputEl?.select();
      });
    }
  });

  function closeModal() {
    tabsStore.saveModalTabId = null;
  }

  async function handleSave(e: SubmitEvent) {
    e.preventDefault();
    if (!targetTab || !name.trim()) return;
    errorMsg = null;
    const slug = slugifyFilename(name);
    const cleanedFolder = folder.trim().replace(/^\/+|\/+$/g, "");
    const relPath = cleanedFolder ? `${cleanedFolder}/${slug}.yaml` : `${slug}.yaml`;
    try {
      const savedPath = await tabsStore.saveTab(targetTab.id, relPath, name.trim());
      tabsStore.saveModalTabId = null;
      if (savedPath) {
        toastStore.success(`Saved "${name.trim()}"`);
      }
    } catch (err) {
      errorMsg = formatKiteError(err);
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

{#if targetTab}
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
      aria-labelledby="save-request-modal-title"
      class="w-full max-w-md rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-modal)]"
    >
      <form onsubmit={handleSave}>
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
          <h2 id="save-request-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Save Request to Workspace
          </h2>
          <button
            type="button"
            onclick={closeModal}
            aria-label="Close save dialog"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
          >
            <X size={15} />
          </button>
        </div>

        <div class="mt-4 flex flex-col gap-3 text-xs">
          <label class="flex flex-col gap-1">
            <span class="font-medium text-[var(--text-secondary)]">Request Name</span>
            <input
              bind:this={nameInputEl}
              type="text"
              bind:value={name}
              required
              class="px-2.5 py-1.5"
            />
          </label>

          <div class="flex flex-col gap-1">
            <div class="flex items-center justify-between">
              <span class="font-medium text-[var(--text-secondary)]">Collection Folder (optional)</span>
              <button
                type="button"
                onclick={() => {
                  customFolder = !customFolder;
                  if (!customFolder && !folders.includes(folder)) {
                    folder = "";
                  }
                }}
                class="inline-flex items-center gap-1 text-[11px] text-[var(--accent)] hover:underline"
              >
                <FolderPlus size={11} />
                {customFolder ? "Choose existing" : "New folder path"}
              </button>
            </div>
            {#if customFolder}
              <input
                type="text"
                bind:value={folder}
                placeholder="e.g. auth or billing/v2"
                class="px-2.5 py-1.5 font-mono-code"
              />
            {:else}
              <select bind:value={folder} class="px-2.5 py-1.5">
                <option value="">/ (root collections)</option>
                {#each folders as f (f)}
                  <option value={f}>{f}</option>
                {/each}
              </select>
            {/if}
          </div>

          <div class="rounded bg-[var(--bg-surface-2)] px-2.5 py-1.5 text-[11px] text-[var(--text-muted)]">
            Location:
            <span class="font-mono-code text-[var(--text-secondary)]">
              {folder.trim().replace(/^\/+|\/+$/g, "")
                ? `${folder.trim().replace(/^\/+|\/+$/g, "")} / `
                : "Root / "}{name.trim() || "Untitled"}
            </span>
          </div>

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
            class="rounded bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
          >
            Save Request
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
