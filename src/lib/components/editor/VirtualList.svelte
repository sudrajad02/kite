<script lang="ts" generics="T">
  import type { Snippet } from "svelte";

  interface Props {
    items: T[];
    itemHeight?: number;
    overscan?: number;
    autoScroll?: boolean;
    getKey?: (item: T, index: number) => string | number;
    children: Snippet<[T, number]>;
  }

  let {
    items,
    itemHeight = 34,
    overscan = 8,
    autoScroll = $bindable<boolean>(false),
    getKey,
    children,
  }: Props = $props();

  let viewportEl = $state<HTMLDivElement | null>(null);
  let scrollTop = $state<number>(0);
  let viewportHeight = $state<number>(400);
  let lastScrollTop = 0;
  let programmaticScroll = false;

  let totalHeight = $derived(items.length * itemHeight);
  let startIndex = $derived(Math.max(0, Math.floor(scrollTop / itemHeight) - overscan));
  let visibleCount = $derived(Math.ceil(viewportHeight / itemHeight) + overscan * 2);
  let endIndex = $derived(Math.min(items.length, startIndex + visibleCount));
  let visibleItems = $derived(items.slice(startIndex, endIndex));
  let offsetY = $derived(startIndex * itemHeight);

  function resolveKey(item: T, index: number): string | number {
    if (getKey) return getKey(item, index);
    if (item && typeof item === "object" && "localId" in item) {
      const id = (item as { localId?: unknown }).localId;
      if (typeof id === "string" || typeof id === "number") return id;
    }
    return index;
  }

  function handleScroll() {
    if (!viewportEl) return;
    const currentTop = viewportEl.scrollTop;
    scrollTop = currentTop;

    if (programmaticScroll) {
      lastScrollTop = currentTop;
      return;
    }

    const distanceFromBottom =
      viewportEl.scrollHeight - currentTop - viewportEl.clientHeight;

    if (autoScroll && currentTop < lastScrollTop && distanceFromBottom > 24) {
      autoScroll = false;
    } else if (!autoScroll && currentTop > lastScrollTop && distanceFromBottom <= 8 && items.length > 0) {
      autoScroll = true;
    }

    lastScrollTop = currentTop;
  }

  $effect(() => {
    if (!viewportEl) return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        viewportHeight = entry.contentRect.height;
      }
    });
    ro.observe(viewportEl);
    viewportHeight = viewportEl.clientHeight;
    return () => ro.disconnect();
  });

  $effect(() => {
    const _len = items.length;
    const shouldFollow = autoScroll;
    if (shouldFollow && viewportEl && _len > 0) {
      queueMicrotask(() => {
        if (viewportEl && autoScroll) {
          programmaticScroll = true;
          viewportEl.scrollTop = viewportEl.scrollHeight;
          lastScrollTop = viewportEl.scrollTop;
          scrollTop = viewportEl.scrollTop;
          queueMicrotask(() => {
            programmaticScroll = false;
          });
        }
      });
    }
  });
</script>

<div
  bind:this={viewportEl}
  onscroll={handleScroll}
  class="relative h-full w-full overflow-y-auto"
>
  <div style="height: {totalHeight}px; position: relative;">
    <div style="transform: translateY({offsetY}px); position: absolute; left: 0; right: 0; top: 0;">
      {#each visibleItems as item, i (resolveKey(item, startIndex + i))}
        <div style="height: {itemHeight}px;">
          {@render children(item, startIndex + i)}
        </div>
      {/each}
    </div>
  </div>
</div>
