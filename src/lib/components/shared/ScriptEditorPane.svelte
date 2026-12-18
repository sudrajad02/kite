<script lang="ts">
  import { ShieldAlert, Sparkles } from "lucide-svelte";
  import CodeEditor from "$lib/components/editor/CodeEditor.svelte";
  import { trustStore } from "$lib/stores/trust.svelte";
  import type { ScriptConfig } from "$lib/types/script";

  interface Props {
    scripts: ScriptConfig;
    showPostResponse?: boolean;
    onchange?: () => void;
  }

  let {
    scripts = $bindable<ScriptConfig>({ preRequest: null, postResponse: null }),
    showPostResponse = true,
    onchange,
  }: Props = $props();

  let phase = $state<"preRequest" | "postResponse">("preRequest");

  let activeCode = $derived(
    phase === "preRequest" ? (scripts.preRequest ?? "") : (scripts.postResponse ?? ""),
  );

  let hasAnyScript = $derived(
    Boolean(scripts.preRequest?.trim()) || Boolean(scripts.postResponse?.trim()),
  );

  function updateCode(next: string) {
    const val = next.length > 0 ? next : null;
    if (phase === "preRequest") {
      scripts = { ...scripts, preRequest: val };
    } else {
      scripts = { ...scripts, postResponse: val };
    }
    onchange?.();
  }

  function insertSnippet(snippet: string) {
    const current = activeCode.trimEnd();
    const joined = current ? `${current}\n${snippet}\n` : `${snippet}\n`;
    updateCode(joined);
  }
</script>

<div class="flex min-h-0 flex-1 flex-col bg-[var(--bg-surface)]">
  {#if hasAnyScript && trustStore.status && !trustStore.status.trusted}
    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--warning)]/30 bg-[var(--warning-soft)] px-3 py-1.5 text-xs text-[var(--warning)]">
      <div class="flex items-center gap-1.5">
        <ShieldAlert size={14} class="shrink-0" />
        <span>Workspace is untrusted. Scripts will not execute until you trust this workspace.</span>
      </div>
      <button
        type="button"
        onclick={() =>
          trustStore.openReviewModal(
            "Review sandbox guarantees before running scripts in this workspace.",
          )}
        class="rounded bg-[var(--bg-surface)] px-2.5 py-0.5 text-[11px] font-semibold text-[var(--text-primary)] shadow-xs hover:bg-[var(--bg-hover)]"
      >
        Trust Workspace
      </button>
    </div>
  {/if}

  <div class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1.5">
    <div class="flex items-center gap-1">
      <button
        type="button"
        onclick={() => (phase = "preRequest")}
        class="rounded-md px-2.5 py-0.5 text-xs font-medium transition-colors {phase === 'preRequest'
          ? 'bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
      >
        Pre-request
        {#if scripts.preRequest?.trim()}
          <span class="ml-1 inline-block h-1.5 w-1.5 rounded-full bg-[var(--accent)]"></span>
        {/if}
      </button>

      {#if showPostResponse}
        <button
          type="button"
          onclick={() => (phase = "postResponse")}
          class="rounded-md px-2.5 py-0.5 text-xs font-medium transition-colors {phase === 'postResponse'
            ? 'bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          Post-response & Tests
          {#if scripts.postResponse?.trim()}
            <span class="ml-1 inline-block h-1.5 w-1.5 rounded-full bg-[var(--accent)]"></span>
          {/if}
        </button>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-1">
      <span class="mr-0.5 inline-flex items-center gap-1 text-[11px] text-[var(--text-muted)]">
        <Sparkles size={11} />
      </span>
      {#if phase === "preRequest"}
        <button
          type="button"
          onclick={() => insertSnippet('req.setHeader("X-Request-Id", crypto.uuid());')}
          class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 font-mono-code text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          + X-Request-Id
        </button>
        <button
          type="button"
          onclick={() =>
            insertSnippet(
              'const sig = crypto.hmacSha256(env.get("api_key") || "", req.body);\nreq.setHeader("X-Signature", sig);',
            )}
          class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 font-mono-code text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          + HMAC Sign
        </button>
      {:else}
        <button
          type="button"
          onclick={() =>
            insertSnippet(
              'test("Status is 200", () => {\n  expect(res).toHaveStatus(200);\n});',
            )}
          class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 font-mono-code text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          + Status Test
        </button>
        <button
          type="button"
          onclick={() =>
            insertSnippet(
              'const data = res.json();\nconst token = data?.token ?? data?.data?.token;\nif (token) {\n  env.setSecret("token", token);\n} else {\n  console.warn("Token not found in response JSON");\n}',
            )}
          class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-0.5 font-mono-code text-[10.5px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          + Save Token
        </button>
      {/if}
    </div>
  </div>

  <div class="flex min-h-0 flex-1 flex-col">
    <CodeEditor
      value={activeCode}
      language="javascript"
      bare={true}
      placeholder={phase === "preRequest"
        ? '// Runs in QuickJS sandbox (16 MB / 5s limit)\n// Available: req, env, crypto, console\nreq.setHeader("X-Request-Id", crypto.uuid());'
        : '// Runs after HTTP response in QuickJS sandbox\n// Available: req, res, env, test, expect, crypto, console\ntest("status is 200", () => {\n  expect(res).toHaveStatus(200);\n});'}
      onchange={updateCode}
    />
  </div>
</div>
