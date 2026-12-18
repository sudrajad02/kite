<script lang="ts">
  import { AlertTriangle, X } from "lucide-svelte";
  import { confirmStore } from "$lib/stores/confirm.svelte";

  let cancelBtn = $state<HTMLButtonElement | null>(null);
  let confirmBtn = $state<HTMLButtonElement | null>(null);

  $effect(() => {
    if (confirmStore.open) {
      queueMicrotask(() => {
        if (confirmStore.danger) {
          cancelBtn?.focus();
        } else {
          confirmBtn?.focus();
        }
      });
    }
  });

  function handleWindowKeydown(e: KeyboardEvent) {
    if (!confirmStore.open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      confirmStore.resolve(false);
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if confirmStore.open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget) confirmStore.resolve(false);
    }}
    class="fixed inset-0 z-[60] flex items-center justify-center bg-black/55 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-dialog-title"
      class="w-full max-w-md rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-modal)]"
    >
      <div class="flex items-start justify-between gap-3">
        <div class="flex items-center gap-2.5">
          {#if confirmStore.danger}
            <div class="flex h-7 w-7 shrink-0 items-center justify-center rounded-md bg-[var(--danger-soft)] text-[var(--danger)]">
              <AlertTriangle size={15} />
            </div>
          {/if}
          <h2 id="confirm-dialog-title" class="text-sm font-semibold text-[var(--text-primary)]">
            {confirmStore.title}
          </h2>
        </div>
        <button
          type="button"
          onclick={() => confirmStore.resolve(false)}
          aria-label="Close confirmation"
          class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
        >
          <X size={15} />
        </button>
      </div>

      <p class="mt-2.5 text-xs leading-relaxed text-[var(--text-secondary)]">
        {confirmStore.message}
      </p>

      <div class="mt-5 flex justify-end gap-2">
        <button
          bind:this={cancelBtn}
          type="button"
          onclick={() => confirmStore.resolve(false)}
          class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          {confirmStore.cancelLabel}
        </button>
        <button
          bind:this={confirmBtn}
          type="button"
          onclick={() => confirmStore.resolve(true)}
          class="rounded px-3.5 py-1.5 text-xs font-semibold transition-colors {confirmStore.danger
            ? 'bg-[var(--danger)] text-white hover:opacity-90'
            : 'bg-[var(--accent)] text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]'}"
        >
          {confirmStore.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}
