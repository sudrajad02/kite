<script lang="ts">
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";

  interface Props {
    onOpenSettings?: () => void;
    onOpenPalette?: () => void;
  }

  let { onOpenSettings, onOpenPalette }: Props = $props();

  let proxyLabel = $derived(
    settingsStore.value.proxy.mode === "system"
      ? "Proxy: System"
      : settingsStore.value.proxy.mode === "none"
        ? "Proxy: Direct"
        : `Proxy: ${settingsStore.value.proxy.url}`,
  );
</script>

<footer class="flex h-6 shrink-0 items-center justify-between gap-4 border-t border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 text-[11px] text-[var(--text-muted)]">
  <div class="flex min-w-0 items-center gap-3">
    <span class="truncate font-mono-code text-[10.5px]" title={workspaceStore.rootPath ?? ""}>
      {workspaceStore.rootPath ?? "No workspace loaded"}
    </span>
    {#if tabsStore.hasActiveStreams}
      <span class="inline-flex shrink-0 items-center gap-1 font-medium text-[var(--success)]">
        <span class="h-1.5 w-1.5 rounded-full bg-[var(--success)] animate-pulse"></span>
        Active I/O
      </span>
    {/if}
  </div>

  <div class="flex shrink-0 items-center gap-3">
    <button
      type="button"
      onclick={onOpenSettings}
      title="Open Network & Proxy Settings"
      class="hover:text-[var(--text-primary)]"
    >
      {proxyLabel}
    </button>
    <button
      type="button"
      onclick={onOpenSettings}
      title="Open TLS Settings"
      class="hover:text-[var(--text-primary)]"
    >
      TLS: {settingsStore.value.defaultVerifyTls ? "Verify" : "Skip"}
    </button>
    <button
      type="button"
      onclick={onOpenPalette}
      title="Open Command Palette (Ctrl+K)"
      class="hidden sm:inline-flex items-center gap-1 rounded px-1 py-0.2 hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <kbd class="font-mono-code text-[10px]">Ctrl+K</kbd>
      <span>Commands</span>
    </button>
  </div>
</footer>
