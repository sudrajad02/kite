<script lang="ts">
  import { Lock, TriangleAlert } from "lucide-svelte";
  import { environmentStore } from "$lib/stores/environment.svelte";

  interface Props {
    text: string;
  }

  let { text }: Props = $props();

  const VAR_RE = /\{\{\s*([^{}\n]+?)\s*\}\}/g;

  let tokens = $derived.by(() => {
    const seen = new Set<string>();
    const list: { key: string; resolved: boolean; isSecret: boolean; preview: string }[] = [];
    VAR_RE.lastIndex = 0;
    let m: RegExpExecArray | null;
    while ((m = VAR_RE.exec(text)) !== null) {
      const key = m[1].trim();
      if (!key || seen.has(key)) continue;
      seen.add(key);
      const entry = environmentStore.variableMap[key];
      list.push({
        key,
        resolved: Boolean(entry),
        isSecret: Boolean(entry?.isSecret),
        preview: !entry
          ? "Unresolved"
          : entry.isSecret
            ? "•••••••• (secret)"
            : entry.value || "(empty)",
      });
    }
    return list;
  });

  let interpolatedPreview = $derived.by(() => {
    if (tokens.length === 0) return "";
    return text.replace(VAR_RE, (full, rawKey: string) => {
      const entry = environmentStore.variableMap[rawKey.trim()];
      if (!entry) return full;
      return entry.isSecret ? "••••••••" : entry.value;
    });
  });
</script>

{#if tokens.length > 0}
  <div class="flex flex-wrap items-center gap-1.5 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 py-1 text-[11px]">
    {#each tokens as tok (tok.key)}
      <span
        title="{tok.key} = {tok.preview}"
        class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-mono-code text-[10.5px] {tok.resolved
          ? tok.isSecret
            ? 'bg-[var(--purple-soft)] text-[var(--purple)]'
            : 'bg-[var(--accent-soft)] text-[var(--accent)]'
          : 'bg-[var(--warning-soft)] text-[var(--warning)]'}"
      >
        {#if tok.isSecret}
          <Lock size={10} />
        {:else if !tok.resolved}
          <TriangleAlert size={10} />
        {/if}
        <span>{tok.key}</span>
        <span class="opacity-75">= {tok.preview}</span>
      </span>
    {/each}
    <span
      class="ml-auto truncate max-w-[420px] font-mono-code text-[10.5px] text-[var(--text-muted)]"
      title={interpolatedPreview}
    >
      → {interpolatedPreview}
    </span>
  </div>
{/if}
