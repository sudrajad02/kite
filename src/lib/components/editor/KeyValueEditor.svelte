<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { Plus, Trash2, Upload } from "lucide-svelte";
  import Checkbox from "$lib/components/shared/Checkbox.svelte";
  import EnvVarInput from "$lib/components/shared/EnvVarInput.svelte";
  import type { KeyValue, MultipartField } from "$lib/types/common";
  import { newId } from "$lib/utils/format";

  interface Props {
    items?: KeyValue[];
    multipartItems?: MultipartField[];
    mode?: "kv" | "multipart";
    keyPlaceholder?: string;
    valuePlaceholder?: string;
    onchange?: () => void;
  }

  let {
    items = $bindable<KeyValue[]>([]),
    multipartItems = $bindable<MultipartField[]>([]),
    mode = "kv",
    keyPlaceholder = "Key",
    valuePlaceholder = "Value",
    onchange,
  }: Props = $props();

  let tableEl = $state<HTMLDivElement | null>(null);
  let ghostKey = $state<string>("");
  let ghostValue = $state<string>("");

  let allKvEnabled = $derived(items.length > 0 && items.every((i) => i.enabled));
  let someKvEnabled = $derived(items.some((i) => i.enabled) && !allKvEnabled);

  let allMultipartEnabled = $derived(
    multipartItems.length > 0 && multipartItems.every((i) => i.enabled),
  );
  let someMultipartEnabled = $derived(
    multipartItems.some((i) => i.enabled) && !allMultipartEnabled,
  );

  function toggleAllKv(checked: boolean) {
    items = items.map((item) => ({ ...item, enabled: checked }));
    onchange?.();
  }

  function toggleAllMultipart(checked: boolean) {
    multipartItems = multipartItems.map((field) => ({ ...field, enabled: checked }));
    onchange?.();
  }

  function focusKvField(id: string, col: "key" | "value") {
    queueMicrotask(() => {
      const target = tableEl?.querySelector<HTMLElement>(
        `[data-kv-id="${id}"][data-kv-col="${col}"]`,
      );
      if (!target) return;
      if (target instanceof HTMLInputElement) {
        target.focus();
        const len = target.value.length;
        target.setSelectionRange(len, len);
      } else {
        target.dispatchEvent(new CustomEvent("kite:focus-end"));
      }
    });
  }

  function addKv() {
    const id = newId();
    items = [...items, { id, key: "", value: "", enabled: true }];
    onchange?.();
    focusKvField(id, "key");
  }

  function promoteGhostRow(col: "key" | "value") {
    const k = ghostKey;
    const v = ghostValue;
    if (!k && !v) return;
    const id = newId();
    items = [...items, { id, key: k, value: v, enabled: true }];
    ghostKey = "";
    ghostValue = "";
    onchange?.();
    focusKvField(id, col);
  }

  function removeKv(id: string) {
    items = items.filter((item) => item.id !== id);
    onchange?.();
  }

  function addMultipart() {
    const id = newId();
    multipartItems = [
      ...multipartItems,
      {
        id,
        key: "",
        value: "",
        kind: "text",
        filePath: null,
        contentType: null,
        enabled: true,
      },
    ];
    onchange?.();
    queueMicrotask(() => {
      const input = tableEl?.querySelector<HTMLInputElement>(
        `[data-kv-id="${id}"][data-kv-col="key"]`,
      );
      input?.focus();
    });
  }

  function removeMultipart(id: string) {
    multipartItems = multipartItems.filter((item) => item.id !== id);
    onchange?.();
  }

  async function pickMultipartFile(field: MultipartField) {
    const selected = await open({ multiple: false, directory: false });
    if (typeof selected === "string") {
      field.filePath = selected;
      onchange?.();
    }
  }
</script>

<div bind:this={tableEl} class="flex shrink-0 flex-col bg-[var(--bg-surface)]">
  {#if mode === "kv"}
    <div class="w-full">
      <div class="grid grid-cols-[38px_1fr_1fr] items-center border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/65 text-[11px] font-medium text-[var(--text-muted)]">
        <div class="flex h-7 items-center justify-center border-r border-[var(--border-subtle)]">
          {#if items.length > 0}
            <Checkbox
              checked={allKvEnabled}
              indeterminate={someKvEnabled}
              ariaLabel="Toggle all rows"
              onchange={toggleAllKv}
            />
          {/if}
        </div>
        <div class="flex h-7 items-center border-r border-[var(--border-subtle)] px-2.5">
          {keyPlaceholder}
        </div>
        <div class="flex h-7 items-center justify-between px-2.5">
          <span>{valuePlaceholder}</span>
          {#if items.length > 0}
            <span class="font-mono-code text-[10px] text-[var(--text-muted)]/80 tabular-nums">
              {items.filter((i) => i.enabled && i.key.trim()).length} active
            </span>
          {/if}
        </div>
      </div>

      {#each items as item (item.id)}
        <div
          class="group grid grid-cols-[38px_1fr_1fr] items-center border-b border-[var(--border-subtle)] transition-colors hover:bg-[var(--bg-hover)]/45 {item.enabled
            ? ''
            : 'opacity-55'}"
        >
          <div class="flex h-8 items-center justify-center border-r border-[var(--border-subtle)]">
            <Checkbox
              bind:checked={item.enabled}
              ariaLabel="Enable row"
              onchange={() => onchange?.()}
            />
          </div>
          <div class="h-8 border-r border-[var(--border-subtle)]">
            <EnvVarInput
              dataKvId={item.id}
              dataKvCol="key"
              bind:value={item.key}
              oninput={() => onchange?.()}
              placeholder={keyPlaceholder}
              paddingClass="px-2.5"
              focusBgClass="focus-within:bg-[var(--accent-soft)]/35"
              class="h-full w-full"
            />
          </div>
          <div class="flex h-8 min-w-0 items-center">
            <EnvVarInput
              dataKvId={item.id}
              dataKvCol="value"
              bind:value={item.value}
              oninput={() => onchange?.()}
              placeholder={valuePlaceholder}
              paddingClass="px-2.5"
              focusBgClass="focus-within:bg-[var(--accent-soft)]/35"
              class="h-full flex-1"
            />
            <button
              type="button"
              onclick={() => removeKv(item.id)}
              title="Remove row"
              class="mr-1.5 flex h-6 w-6 shrink-0 items-center justify-center rounded text-[var(--text-muted)]/60 transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] group-hover:text-[var(--text-muted)]"
            >
              <Trash2 size={13} />
            </button>
          </div>
        </div>
      {/each}

      <!-- Ghost row for effortless inline entry -->
      <div class="grid grid-cols-[38px_1fr_1fr] items-center border-b border-[var(--border-subtle)] bg-[var(--bg-surface)]/50">
        <div class="flex h-8 items-center justify-center border-r border-[var(--border-subtle)] text-[var(--text-muted)]">
          <Plus size={12} class="opacity-50" />
        </div>
        <div class="h-8 border-r border-[var(--border-subtle)]">
          <input
            type="text"
            bind:value={ghostKey}
            oninput={() => promoteGhostRow("key")}
            placeholder="Add {keyPlaceholder.toLowerCase()}..."
            class="h-full w-full rounded-none border-0 bg-transparent px-2.5 font-mono-code text-xs placeholder:text-[var(--text-muted)]/70 focus:bg-[var(--accent-soft)]/35"
          />
        </div>
        <div class="h-8">
          <input
            type="text"
            bind:value={ghostValue}
            oninput={() => promoteGhostRow("value")}
            placeholder={valuePlaceholder}
            class="h-full w-full rounded-none border-0 bg-transparent px-2.5 font-mono-code text-xs placeholder:text-[var(--text-muted)]/70 focus:bg-[var(--accent-soft)]/35"
          />
        </div>
      </div>
    </div>
  {:else}
    <div class="w-full">
      <div class="grid grid-cols-[38px_1fr_88px_1.4fr] items-center border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/65 text-[11px] font-medium text-[var(--text-muted)]">
        <div class="flex h-7 items-center justify-center border-r border-[var(--border-subtle)]">
          {#if multipartItems.length > 0}
            <Checkbox
              checked={allMultipartEnabled}
              indeterminate={someMultipartEnabled}
              ariaLabel="Toggle all fields"
              onchange={toggleAllMultipart}
            />
          {/if}
        </div>
        <div class="flex h-7 items-center border-r border-[var(--border-subtle)] px-2.5">Field</div>
        <div class="flex h-7 items-center border-r border-[var(--border-subtle)] px-2.5">Kind</div>
        <div class="flex h-7 items-center px-2.5">Value / File</div>
      </div>

      {#each multipartItems as field (field.id)}
        <div
          class="group grid grid-cols-[38px_1fr_88px_1.4fr] items-center border-b border-[var(--border-subtle)] transition-colors hover:bg-[var(--bg-hover)]/45 {field.enabled
            ? ''
            : 'opacity-55'}"
        >
          <div class="flex h-8 items-center justify-center border-r border-[var(--border-subtle)]">
            <Checkbox
              bind:checked={field.enabled}
              ariaLabel="Enable field"
              onchange={() => onchange?.()}
            />
          </div>
          <div class="h-8 border-r border-[var(--border-subtle)]">
            <input
              type="text"
              data-kv-id={field.id}
              data-kv-col="key"
              bind:value={field.key}
              oninput={() => onchange?.()}
              placeholder="field_name"
              class="h-full w-full rounded-none border-0 bg-transparent px-2.5 font-mono-code text-xs focus:bg-[var(--accent-soft)]/35"
            />
          </div>
          <div class="h-8 border-r border-[var(--border-subtle)]">
            <select
              bind:value={field.kind}
              onchange={() => onchange?.()}
              class="h-full w-full rounded-none border-0 bg-transparent px-2 text-xs focus:bg-[var(--accent-soft)]/35"
            >
              <option value="text">Text</option>
              <option value="file">File</option>
            </select>
          </div>
          <div class="flex h-8 min-w-0 items-center">
            {#if field.kind === "text"}
              <EnvVarInput
                bind:value={field.value}
                oninput={() => onchange?.()}
                placeholder="Value"
                paddingClass="px-2.5"
                focusBgClass="focus-within:bg-[var(--accent-soft)]/35"
                class="h-full flex-1"
              />
            {:else}
              <div class="flex min-w-0 flex-1 items-center gap-1.5 px-2">
                <span class="min-w-0 flex-1 truncate font-mono-code text-xs text-[var(--text-secondary)]">
                  {field.filePath ?? "No file selected"}
                </span>
                <button
                  type="button"
                  onclick={() => pickMultipartFile(field)}
                  class="inline-flex shrink-0 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2 py-0.5 text-[11px] hover:bg-[var(--bg-hover)]"
                >
                  <Upload size={11} />
                  Pick
                </button>
              </div>
            {/if}
            <button
              type="button"
              onclick={() => removeMultipart(field.id)}
              title="Remove field"
              class="mr-1.5 flex h-6 w-6 shrink-0 items-center justify-center rounded text-[var(--text-muted)]/60 transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] group-hover:text-[var(--text-muted)]"
            >
              <Trash2 size={13} />
            </button>
          </div>
        </div>
      {/each}

      <div class="px-2.5 py-2">
        <button
          type="button"
          onclick={addMultipart}
          class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
        >
          <Plus size={12} />
          Add Multipart Field
        </button>
      </div>
    </div>
  {/if}

  {#if mode === "kv" && items.length > 0}
    <div class="flex items-center justify-end px-2.5 py-1.5">
      <button
        type="button"
        onclick={addKv}
        class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-medium text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Plus size={11} />
        Add Row
      </button>
    </div>
  {/if}
</div>
