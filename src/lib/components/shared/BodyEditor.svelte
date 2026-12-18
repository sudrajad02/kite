<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { Sparkles, Upload } from "lucide-svelte";
  import CodeEditor from "$lib/components/editor/CodeEditor.svelte";
  import KeyValueEditor from "$lib/components/editor/KeyValueEditor.svelte";
  import type { BodyConfig } from "$lib/types/common";
  import { tryPrettyJson } from "$lib/utils/format";

  interface Props {
    body: BodyConfig;
    onchange?: () => void;
  }

  let { body = $bindable<BodyConfig>({ type: "none" }), onchange }: Props = $props();

  function switchBodyType(nextType: BodyConfig["type"]) {
    if (nextType === body.type) return;
    if (nextType === "none") {
      body = { type: "none" };
    } else if (nextType === "json") {
      body = { type: "json", content: "{\n  \n}" };
    } else if (nextType === "raw") {
      body = { type: "raw", content: "", contentType: "text/plain" };
    } else if (nextType === "formUrlEncoded") {
      body = { type: "formUrlEncoded", fields: [] };
    } else if (nextType === "multipart") {
      body = { type: "multipart", fields: [] };
    } else {
      body = { type: "binary", filePath: "" };
    }
    onchange?.();
  }

  function prettifyJson() {
    if (body.type !== "json") return;
    const res = tryPrettyJson(body.content);
    if (res.valid) {
      body.content = res.formatted;
      onchange?.();
    }
  }

  async function pickBinaryFile() {
    if (body.type !== "binary") return;
    const selected = await open({ multiple: false, directory: false });
    if (typeof selected === "string") {
      body.filePath = selected;
      onchange?.();
    }
  }
</script>

<div class="flex h-full min-h-0 flex-col bg-[var(--bg-surface)]">
  <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1.5">
    <div class="flex flex-wrap items-center gap-1">
      {#each [
        { id: "none", label: "None" },
        { id: "json", label: "JSON" },
        { id: "raw", label: "Raw" },
        { id: "formUrlEncoded", label: "Form" },
        { id: "multipart", label: "Multipart" },
        { id: "binary", label: "Binary" },
      ] as opt (opt.id)}
        <button
          type="button"
          onclick={() => switchBodyType(opt.id as BodyConfig["type"])}
          class="rounded-md px-2 py-0.5 text-xs font-medium transition-colors {body.type === opt.id
            ? 'bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          {opt.label}
        </button>
      {/each}
    </div>

    {#if body.type === "json"}
      <button
        type="button"
        onclick={prettifyJson}
        class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Sparkles size={11} />
        Prettify
      </button>
    {:else if body.type === "raw"}
      <select
        bind:value={body.contentType}
        onchange={() => onchange?.()}
        class="h-6 bg-[var(--bg-surface)] px-2 text-[11px]"
      >
        <option value="text/plain">text/plain</option>
        <option value="application/xml">application/xml</option>
        <option value="text/html">text/html</option>
        <option value="application/javascript">application/javascript</option>
        <option value="text/csv">text/csv</option>
      </select>
    {/if}
  </div>

  <div class="flex min-h-0 flex-1 flex-col overflow-auto">
    {#if body.type === "none"}
      <div class="flex h-full items-center justify-center p-6 text-center text-xs text-[var(--text-muted)]">
        This request has no body payload. Select JSON, Form, or Raw above to attach one.
      </div>
    {:else if body.type === "json"}
      <CodeEditor
        bind:value={body.content}
        language="json"
        bare={true}
        placeholder={'{"key": "value"}'}
        onchange={() => onchange?.()}
      />
    {:else if body.type === "raw"}
      <CodeEditor
        bind:value={body.content}
        language={body.contentType.includes("xml")
          ? "xml"
          : body.contentType.includes("html")
            ? "html"
            : body.contentType.includes("javascript")
              ? "javascript"
              : "text"}
        bare={true}
        placeholder="Raw request payload..."
        onchange={() => onchange?.()}
      />
    {:else if body.type === "formUrlEncoded"}
      <KeyValueEditor
        bind:items={body.fields}
        mode="kv"
        keyPlaceholder="Field"
        valuePlaceholder="Value"
        onchange={() => onchange?.()}
      />
    {:else if body.type === "multipart"}
      <KeyValueEditor
        bind:multipartItems={body.fields}
        mode="multipart"
        onchange={() => onchange?.()}
      />
    {:else if body.type === "binary"}
      <div class="p-4">
        <div class="flex max-w-lg items-center gap-2">
          <input
            type="text"
            bind:value={body.filePath}
            oninput={() => onchange?.()}
            placeholder="/path/to/file.bin"
            class="h-8 flex-1 px-2.5 font-mono-code text-xs"
          />
          <button
            type="button"
            onclick={pickBinaryFile}
            class="inline-flex h-8 items-center gap-1.5 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            <Upload size={13} />
            Choose File
          </button>
        </div>
      </div>
    {/if}
  </div>
</div>
