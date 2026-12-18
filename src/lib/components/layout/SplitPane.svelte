<script lang="ts">
  import type { Snippet } from "svelte";
  import type { SplitDirection } from "$lib/types/settings";

  interface Props {
    direction?: SplitDirection;
    initialRatio?: number;
    storageKey?: string;
    first: Snippet;
    second: Snippet;
  }

  let {
    direction = "horizontal",
    initialRatio = 0.48,
    storageKey,
    first,
    second,
  }: Props = $props();

  function loadStoredRatio(): number | null {
    if (!storageKey || typeof localStorage === "undefined") return null;
    try {
      const raw = localStorage.getItem(`kite:split:${storageKey}`);
      if (!raw) return null;
      const parsed = Number.parseFloat(raw);
      if (Number.isFinite(parsed) && parsed >= 0.18 && parsed <= 0.82) {
        return parsed;
      }
    } catch {
      // ignore storage errors
    }
    return null;
  }

  function persistRatio(next: number) {
    if (!storageKey || typeof localStorage === "undefined") return;
    try {
      localStorage.setItem(`kite:split:${storageKey}`, next.toFixed(4));
    } catch {
      // ignore storage errors
    }
  }

  let ratio = $state<number>(0.48);
  let initialized = false;
  let dragging = $state<boolean>(false);
  let containerEl = $state<HTMLDivElement | null>(null);

  $effect(() => {
    if (!initialized) {
      ratio = loadStoredRatio() ?? initialRatio;
      initialized = true;
    }
  });

  function startDrag(e: PointerEvent) {
    e.preventDefault();
    dragging = true;
    const target = e.currentTarget as HTMLElement;
    target.setPointerCapture(e.pointerId);
  }

  function onDrag(e: PointerEvent) {
    if (!dragging || !containerEl) return;
    const rect = containerEl.getBoundingClientRect();
    let next: number;
    if (direction === "horizontal") {
      next = (e.clientX - rect.left) / Math.max(rect.width, 1);
    } else {
      next = (e.clientY - rect.top) / Math.max(rect.height, 1);
    }
    ratio = Math.min(0.82, Math.max(0.18, next));
  }

  function stopDrag() {
    if (dragging) {
      dragging = false;
      persistRatio(ratio);
    }
  }

  function resetRatio() {
    ratio = initialRatio;
    persistRatio(ratio);
  }
</script>

<div
  bind:this={containerEl}
  class="flex h-full w-full min-h-0 min-w-0 {direction === 'horizontal' ? 'flex-row' : 'flex-col'}"
>
  <div
    class="flex min-h-0 min-w-0 flex-col overflow-hidden"
    style="flex: 0 0 calc({(ratio * 100).toFixed(2)}% - 2px);"
  >
    {@render first()}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onpointerdown={startDrag}
    onpointermove={onDrag}
    onpointerup={stopDrag}
    onpointercancel={stopDrag}
    ondblclick={resetRatio}
    title="Drag to resize · Double-click to reset"
    class="group relative shrink-0 bg-[var(--border-subtle)] transition-colors hover:bg-[var(--accent)] {direction === 'horizontal'
      ? 'w-1 cursor-col-resize'
      : 'h-1 cursor-row-resize'} {dragging ? 'bg-[var(--accent)]' : ''}"
  >
    <div
      class="absolute z-10 {direction === 'horizontal'
        ? '-left-1 -right-1 top-0 bottom-0'
        : '-top-1 -bottom-1 left-0 right-0'}"
    ></div>
    <div
      class="pointer-events-none absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-[var(--border-strong)] opacity-0 transition-opacity group-hover:opacity-100 {direction === 'horizontal'
        ? 'h-6 w-1'
        : 'h-1 w-6'} {dragging ? 'opacity-100 bg-[var(--accent)]' : ''}"
    ></div>
  </div>

  <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
    {@render second()}
  </div>
</div>
