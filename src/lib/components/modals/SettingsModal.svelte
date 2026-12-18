<script lang="ts">
  import { X } from "lucide-svelte";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import type { ProxyConfig } from "$lib/types/common";
  import type { SplitDirection, ThemeMode } from "$lib/types/settings";

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  let theme = $state<ThemeMode>("system");
  let splitDirection = $state<SplitDirection>("horizontal");
  let defaultTimeoutMs = $state<number>(30000);
  let defaultVerifyTls = $state<boolean>(true);
  let proxyMode = $state<"system" | "none" | "custom">("system");
  let proxyUrl = $state<string>("");
  let themeSelectEl = $state<HTMLSelectElement | null>(null);

  $effect(() => {
    if (open) {
      theme = settingsStore.value.theme;
      splitDirection = settingsStore.value.splitDirection;
      defaultTimeoutMs = settingsStore.value.defaultTimeoutMs;
      defaultVerifyTls = settingsStore.value.defaultVerifyTls;
      proxyMode = settingsStore.value.proxy.mode;
      proxyUrl =
        settingsStore.value.proxy.mode === "custom"
          ? settingsStore.value.proxy.url
          : "";
      queueMicrotask(() => themeSelectEl?.focus());
    }
  });

  async function save(e: SubmitEvent) {
    e.preventDefault();
    const proxy: ProxyConfig =
      proxyMode === "system"
        ? { mode: "system" }
        : proxyMode === "none"
          ? { mode: "none" }
          : { mode: "custom", url: proxyUrl.trim() };

    await settingsStore.update({
      theme,
      splitDirection,
      defaultTimeoutMs,
      defaultVerifyTls,
      proxy,
    });
    toastStore.success("Settings saved");
    onClose();
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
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
      aria-labelledby="settings-modal-title"
      class="w-full max-w-lg rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-modal)]"
    >
      <form onsubmit={save}>
        <div class="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
          <h2 id="settings-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Application Settings
          </h2>
          <button
            type="button"
            onclick={onClose}
            aria-label="Close settings"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
          >
            <X size={15} />
          </button>
        </div>

        <div class="mt-4 flex flex-col gap-3.5 text-xs">
          <label class="flex items-center justify-between">
            <span class="font-medium text-[var(--text-secondary)]">Theme</span>
            <select bind:this={themeSelectEl} bind:value={theme} class="w-44 px-2.5 py-1.5">
              <option value="system">System</option>
              <option value="dark">Dark</option>
              <option value="light">Light</option>
            </select>
          </label>

          <label class="flex items-center justify-between">
            <span class="font-medium text-[var(--text-secondary)]">Split Pane Orientation</span>
            <select bind:value={splitDirection} class="w-44 px-2.5 py-1.5">
              <option value="horizontal">Horizontal (Left / Right)</option>
              <option value="vertical">Vertical (Top / Bottom)</option>
            </select>
          </label>

          <label class="flex items-center justify-between">
            <span class="font-medium text-[var(--text-secondary)]">Default HTTP Timeout (ms)</span>
            <input
              type="number"
              min="0"
              step="500"
              bind:value={defaultTimeoutMs}
              class="w-44 px-2.5 py-1.5 font-mono-code"
            />
          </label>

          <div class="flex items-center justify-between">
            <span class="font-medium text-[var(--text-secondary)]">Verify SSL/TLS by Default</span>
            <Checkbox bind:checked={defaultVerifyTls} ariaLabel="Verify SSL/TLS by Default" />
          </div>

          <label class="flex items-center justify-between">
            <span class="font-medium text-[var(--text-secondary)]">HTTP/SSE Proxy</span>
            <select bind:value={proxyMode} class="w-44 px-2.5 py-1.5">
              <option value="system">System Proxy</option>
              <option value="none">Direct (No Proxy)</option>
              <option value="custom">Custom URL</option>
            </select>
          </label>

          {#if proxyMode === "custom"}
            <label class="flex items-center justify-between">
              <span class="font-medium text-[var(--text-secondary)]">Custom Proxy URL</span>
              <input
                type="text"
                bind:value={proxyUrl}
                required
                placeholder="http://127.0.0.1:8888"
                class="w-44 px-2.5 py-1.5 font-mono-code"
              />
            </label>
          {/if}
        </div>

        <div class="mt-5 flex justify-end gap-2 border-t border-[var(--border-subtle)] pt-3">
          <button
            type="button"
            onclick={onClose}
            class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded bg-[var(--accent)] px-3.5 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
          >
            Save Settings
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
