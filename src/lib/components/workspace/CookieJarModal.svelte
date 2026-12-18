<script lang="ts">
  import { Cookie, Plus, Search, Trash2, X } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import { confirmStore } from "$lib/stores/confirm.svelte";
  import { cookiesStore } from "$lib/stores/cookies.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { newId } from "$lib/utils/format";

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  let domain = $state<string>("");
  let path = $state<string>("/");
  let name = $state<string>("");
  let value = $state<string>("");
  let secure = $state<boolean>(false);
  let httpOnly = $state<boolean>(false);
  let errorMsg = $state<string | null>(null);
  let searchEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (open) {
      errorMsg = null;
      void cookiesStore.refresh();
      queueMicrotask(() => searchEl?.focus());
    }
  });

  async function handleAddCookie(e: SubmitEvent) {
    e.preventDefault();
    errorMsg = null;
    try {
      await cookiesStore.upsert({
        id: newId(),
        domain: domain.trim(),
        path: path.trim() || "/",
        name: name.trim(),
        value,
        secure,
        httpOnly,
        expiresAt: null,
      });
      name = "";
      value = "";
    } catch (err) {
      errorMsg = formatKiteError(err);
    }
  }

  async function handleClearCookies() {
    const filter = cookiesStore.domainFilter.trim();
    const ok = await confirmStore.ask({
      title: filter ? "Clear matching cookies?" : "Clear all cookies?",
      message: filter
        ? `Remove all stored cookies matching domain "${filter}"?`
        : "Remove all cookies from the workspace Cookie Jar?",
      confirmLabel: filter ? "Clear Filtered" : "Clear All",
      danger: true,
    });
    if (!ok) return;
    await cookiesStore.clear(filter || undefined);
    toastStore.info(filter ? `Cleared cookies for "${filter}"` : "Cookie Jar cleared");
  }

  function formatExpiry(expiresAt: number | null): string {
    if (expiresAt === null) return "Session";
    return new Date(expiresAt * 1000).toLocaleString();
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (open && !confirmStore.open && e.key === "Escape") {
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
      if (e.target === e.currentTarget) onClose();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="cookie-modal-title"
      class="flex h-[540px] w-full max-w-4xl flex-col overflow-hidden rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-[var(--shadow-modal)]"
    >
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-3">
        <div class="flex items-center gap-2">
          <Cookie size={16} class="text-[var(--accent)]" />
          <h2 id="cookie-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Cookie Jar Manager
          </h2>
          <span class="rounded bg-[var(--bg-surface-2)] px-2 py-0.5 font-mono-code text-[11px] text-[var(--text-muted)]">
            {cookiesStore.cookies.length} cookies
          </span>
        </div>
        <button
          type="button"
          onclick={onClose}
          aria-label="Close Cookie Jar"
          class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
        >
          <X size={16} />
        </button>
      </div>

      <!-- Filter & Clear bar -->
      <div class="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-4 py-2">
        <div class="relative flex items-center">
          <Search size={13} class="pointer-events-none absolute left-2.5 text-[var(--text-muted)]" />
          <input
            bind:this={searchEl}
            type="text"
            bind:value={cookiesStore.domainFilter}
            oninput={() => void cookiesStore.refresh()}
            placeholder="Filter by domain..."
            class="h-7 w-64 py-1 pl-8 pr-2.5 text-xs"
          />
        </div>

        <button
          type="button"
          onclick={() => void handleClearCookies()}
          disabled={cookiesStore.cookies.length === 0}
          class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs text-[var(--danger)] hover:bg-[var(--danger-soft)] disabled:opacity-40"
        >
          <Trash2 size={12} />
          {cookiesStore.domainFilter.trim() ? "Clear Filtered" : "Clear All"}
        </button>
      </div>

      <!-- Add cookie form -->
      <form
        onsubmit={handleAddCookie}
        class="grid grid-cols-[1.1fr_72px_1fr_1.2fr_auto_auto_auto] items-center gap-1.5 border-b border-[var(--border-subtle)] px-4 py-2 text-xs"
      >
        <input
          type="text"
          bind:value={domain}
          required
          placeholder="domain (api.example.com)"
          class="px-2 py-1 font-mono-code"
        />
        <input
          type="text"
          bind:value={path}
          placeholder="/"
          class="px-2 py-1 font-mono-code"
        />
        <input
          type="text"
          bind:value={name}
          required
          placeholder="name"
          class="px-2 py-1 font-mono-code"
        />
        <input
          type="text"
          bind:value={value}
          placeholder="value"
          class="px-2 py-1 font-mono-code"
        />
        <Checkbox bind:checked={secure} label="Secure" />
        <Checkbox bind:checked={httpOnly} label="HttpOnly" />
        <button
          type="submit"
          class="inline-flex items-center gap-1 rounded bg-[var(--accent)] px-2.5 py-1 font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
        >
          <Plus size={12} />
          Add
        </button>
      </form>

      {#if errorMsg}
        <div class="mx-4 mt-2 rounded bg-[var(--danger-soft)] px-3 py-1.5 text-xs text-[var(--danger)]">
          {errorMsg}
        </div>
      {/if}

      <div class="min-h-0 flex-1 overflow-y-auto p-4">
        {#if cookiesStore.cookies.length === 0}
          <div class="rounded border border-dashed border-[var(--border-subtle)] p-8 text-center text-xs text-[var(--text-muted)]">
            No cookies stored. Cookies from HTTP <code class="font-mono-code">Set-Cookie</code> responses appear here automatically.
          </div>
        {:else}
          <div class="overflow-hidden rounded border border-[var(--border-subtle)]">
            <div class="grid grid-cols-[1.1fr_64px_1fr_1.4fr_100px_140px_32px] items-center bg-[var(--bg-surface-2)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--text-muted)]">
              <span>Domain</span>
              <span>Path</span>
              <span>Name</span>
              <span>Value</span>
              <span>Flags</span>
              <span>Expires</span>
              <span></span>
            </div>
            {#each cookiesStore.cookies as c (c.id)}
              <div class="grid grid-cols-[1.1fr_64px_1fr_1.4fr_100px_140px_32px] items-center gap-1.5 border-t border-[var(--border-subtle)] px-2.5 py-1.5 font-mono-code text-[11px]">
                <span class="truncate text-[var(--text-primary)]" title={c.domain}>{c.domain}</span>
                <span class="truncate text-[var(--text-muted)]">{c.path}</span>
                <span class="truncate font-semibold text-[var(--accent)]" title={c.name}>{c.name}</span>
                <span class="truncate text-[var(--text-secondary)]" title={c.value}>{c.value}</span>
                <span class="text-[10px] text-[var(--text-muted)]">
                  {[c.secure ? "Secure" : "", c.httpOnly ? "HttpOnly" : ""].filter(Boolean).join(" · ") || "—"}
                </span>
                <span class="truncate text-[10px] text-[var(--text-muted)]">{formatExpiry(c.expiresAt)}</span>
                <button
                  type="button"
                  onclick={() => void cookiesStore.remove(c.id)}
                  title="Delete cookie"
                  class="flex h-6 w-6 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                >
                  <Trash2 size={12} />
                </button>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}
