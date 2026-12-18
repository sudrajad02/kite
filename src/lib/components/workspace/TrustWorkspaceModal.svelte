<script lang="ts">
  import { Lock, ShieldAlert, ShieldCheck, X } from "lucide-svelte";
  import { trustStore } from "$lib/stores/trust.svelte";

  let status = $derived(trustStore.status);

  function handleWindowKeydown(e: KeyboardEvent) {
    if (trustStore.modalOpen && e.key === "Escape" && !trustStore.loading) {
      e.preventDefault();
      trustStore.closeModal();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if trustStore.modalOpen && status}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget && !trustStore.loading) {
        trustStore.closeModal();
      }
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="trust-modal-title"
      class="w-full max-w-lg rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-modal)]"
    >
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
        <div class="flex items-center gap-2">
          {#if status.trusted}
            <ShieldCheck size={18} class="text-[var(--success)]" />
          {:else}
            <ShieldAlert size={18} class="text-[var(--warning)]" />
          {/if}
          <h2 id="trust-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Workspace Trust & QuickJS Sandbox
          </h2>
        </div>
        <button
          type="button"
          onclick={() => trustStore.closeModal()}
          aria-label="Close trust dialog"
          class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
        >
          <X size={15} />
        </button>
      </div>

      <div class="mt-4 flex flex-col gap-3 text-xs">
        {#if trustStore.pendingReason}
          <div class="rounded border border-[var(--warning)]/40 bg-[var(--warning-soft)] px-3 py-2 text-[var(--warning)]">
            {trustStore.pendingReason}
          </div>
        {/if}

        <div class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 py-2">
          <div class="text-[11px] font-medium text-[var(--text-muted)]">Workspace Path</div>
          <div class="mt-0.5 break-all font-mono-code text-[11.5px] text-[var(--text-primary)]">
            {status.workspaceRoot}
          </div>
          <div class="mt-1.5 flex items-center gap-2 text-[11px]">
            <span class="rounded px-1.5 py-0.5 font-medium {status.trusted
              ? 'bg-[var(--success-soft)] text-[var(--success)]'
              : 'bg-[var(--warning-soft)] text-[var(--warning)]'}">
              {status.trusted ? "Trusted" : "Not Trusted"}
            </span>
            {#if status.hasScripts}
              <span class="text-[var(--text-muted)]">Contains executable scripts</span>
            {/if}
          </div>
        </div>

        <div class="rounded border border-[var(--border-subtle)] p-3 text-[11.5px] text-[var(--text-secondary)]">
          <div class="mb-1.5 flex items-center gap-1.5 font-semibold text-[var(--text-primary)]">
            <Lock size={13} class="text-[var(--accent)]" />
            Embedded QuickJS Sandbox Guarantees
          </div>
          <ul class="list-disc space-y-1 pl-4">
            <li>Isolated QuickJS context per run with <strong>16 MB</strong> memory cap and <strong>5 second</strong> interrupt timeout.</li>
            <li>No access to local filesystem, shell commands, OS environment variables, or raw sockets.</li>
            <li>Only <code class="font-mono-code">req</code>, <code class="font-mono-code">res</code>, <code class="font-mono-code">env</code>, <code class="font-mono-code">test</code>, <code class="font-mono-code">expect</code>, <code class="font-mono-code">crypto</code>, and <code class="font-mono-code">console</code> are exposed.</li>
          </ul>
        </div>

        {#if trustStore.error}
          <div class="rounded bg-[var(--danger-soft)] px-3 py-2 text-[var(--danger)]">
            {trustStore.error}
          </div>
        {/if}
      </div>

      <div class="mt-5 flex items-center justify-end gap-2 border-t border-[var(--border-subtle)] pt-3">
        <button
          type="button"
          onclick={() => trustStore.closeModal()}
          class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          Cancel
        </button>

        {#if status.trusted}
          <button
            type="button"
            disabled={trustStore.loading}
            onclick={() => void trustStore.setTrust(false)}
            class="rounded border border-[var(--danger)]/40 bg-[var(--danger-soft)] px-3.5 py-1.5 text-xs font-semibold text-[var(--danger)] hover:opacity-90 disabled:opacity-50"
          >
            Revoke Trust
          </button>
        {:else}
          <button
            type="button"
            disabled={trustStore.loading}
            onclick={() => void trustStore.setTrust(true)}
            class="rounded bg-[var(--accent)] px-4 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            {trustStore.hasPendingRetry ? "Trust & Run Script" : "Trust Workspace"}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}
