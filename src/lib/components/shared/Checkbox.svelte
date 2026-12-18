<script lang="ts">
  import { Check, Minus } from "lucide-svelte";

  interface Props {
    checked: boolean;
    indeterminate?: boolean;
    label?: string;
    ariaLabel?: string;
    onchange?: (checked: boolean) => void;
  }

  let {
    checked = $bindable<boolean>(false),
    indeterminate = false,
    label,
    ariaLabel = "Toggle",
    onchange,
  }: Props = $props();
</script>

<label class="relative inline-flex cursor-pointer items-center justify-center gap-1.5 p-1 select-none">
  <input
    type="checkbox"
    aria-label={label ? undefined : ariaLabel}
    bind:checked
    onchange={() => onchange?.(checked)}
    class="peer sr-only"
  />
  <span
    class="flex h-4 w-4 shrink-0 items-center justify-center rounded-[5px] border transition-all duration-150 peer-focus-visible:ring-2 peer-focus-visible:ring-[var(--accent)]/30 {checked || indeterminate
      ? 'border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-contrast)] shadow-xs'
      : 'border-[var(--border-strong)] bg-[var(--bg-surface)] text-transparent hover:border-[var(--text-muted)]'}"
  >
    {#if indeterminate && !checked}
      <Minus size={11} strokeWidth={3} />
    {:else}
      <Check size={11} strokeWidth={3} />
    {/if}
  </span>
  {#if label}
    <span class="text-[11px] text-[var(--text-secondary)]">{label}</span>
  {/if}
</label>
