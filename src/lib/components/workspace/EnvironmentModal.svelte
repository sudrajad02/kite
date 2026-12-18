<script lang="ts">
  import { AlertTriangle, Eye, EyeOff, Lock, Plus, ShieldCheck, Trash2, Unlock, X } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import { confirmStore } from "$lib/stores/confirm.svelte";
  import { environmentStore } from "$lib/stores/environment.svelte";
  import type { EnvironmentData } from "$lib/types/environment";
  import { newId, slugifyFilename } from "$lib/utils/format";

  interface Props {
    open: boolean;
    onClose: () => void;
    onNotify: (msg: string) => void;
  }

  let { open, onClose, onNotify }: Props = $props();

  let selectedSlug = $state<string | null>(null);
  let draft = $state<EnvironmentData | null>(null);
  let savedSnapshot = $state<string>("");
  let newEnvName = $state<string>("");
  let revealedSecrets = $state<Record<string, boolean>>({});
  let saving = $state<boolean>(false);
  let errorMsg = $state<string | null>(null);

  let isDirty = $derived(
    draft !== null && JSON.stringify($state.snapshot(draft)) !== savedSnapshot,
  );

  let duplicateKeys = $derived.by<string[]>(() => {
    if (!draft) return [];
    const counts = new Map<string, number>();
    for (const v of draft.variables) {
      const k = v.key.trim();
      if (!k) continue;
      counts.set(k, (counts.get(k) ?? 0) + 1);
    }
    return Array.from(counts.entries())
      .filter(([, count]) => count > 1)
      .map(([k]) => k);
  });

  $effect(() => {
    if (open) {
      errorMsg = null;
      const target =
        environmentStore.activeSlug ?? environmentStore.summaries[0]?.slug ?? null;
      if (target) {
        void loadEnvIntoDraft(target);
      } else {
        selectedSlug = null;
        draft = null;
        savedSnapshot = "";
      }
    }
  });

  async function confirmDiscardIfDirty(): Promise<boolean> {
    if (!isDirty || !draft) return true;
    return confirmStore.ask({
      title: "Discard unsaved environment changes?",
      message: `You have unsaved edits in "${draft.name}". Discard them without saving?`,
      confirmLabel: "Discard",
      danger: true,
    });
  }

  async function loadEnvIntoDraft(slug: string) {
    selectedSlug = slug;
    errorMsg = null;
    try {
      const loaded = await environmentStore.loadEnvironmentBySlug(slug);
      draft = loaded
        ? {
            slug: loaded.slug,
            name: loaded.name,
            variables: loaded.variables.map((v) => ({ ...v })),
          }
        : null;
      savedSnapshot = draft ? JSON.stringify(draft) : "";
      revealedSecrets = {};
    } catch (err) {
      errorMsg = formatKiteError(err);
    }
  }

  async function selectEnv(slug: string) {
    if (slug === selectedSlug) return;
    if (!(await confirmDiscardIfDirty())) return;
    await loadEnvIntoDraft(slug);
  }

  async function requestClose() {
    if (saving) return;
    if (!(await confirmDiscardIfDirty())) return;
    onClose();
  }

  async function handleCreateEnv(e: SubmitEvent) {
    e.preventDefault();
    const trimmed = newEnvName.trim();
    if (!trimmed) return;
    if (!(await confirmDiscardIfDirty())) return;
    errorMsg = null;
    try {
      const created = await environmentStore.createEnvironment(trimmed, slugifyFilename(trimmed));
      newEnvName = "";
      if (created) {
        await loadEnvIntoDraft(created.slug);
      }
    } catch (err) {
      errorMsg = formatKiteError(err);
    }
  }

  function addVariable(isSecret = false) {
    if (!draft) return;
    draft.variables = [
      ...draft.variables,
      { id: newId(), key: "", value: "", isSecret },
    ];
  }

  function removeVariable(id: string) {
    if (!draft) return;
    draft.variables = draft.variables.filter((v) => v.id !== id);
  }

  function toggleReveal(id: string) {
    revealedSecrets = { ...revealedSecrets, [id]: !revealedSecrets[id] };
  }

  async function handleSave(closeAfter = false) {
    if (!draft) return;
    saving = true;
    errorMsg = null;
    try {
      const saved = await environmentStore.saveEnvironment($state.snapshot(draft));
      if (saved) {
        const nextDraft: EnvironmentData = {
          slug: saved.slug,
          name: saved.name,
          variables: saved.variables.map((v) => ({ ...v })),
        };
        draft = nextDraft;
        savedSnapshot = JSON.stringify(nextDraft);
        onNotify(`Saved environment "${saved.name}" (secrets kept git-safe)`);
        if (closeAfter) {
          onClose();
        }
      }
    } catch (err) {
      errorMsg = formatKiteError(err);
    } finally {
      saving = false;
    }
  }

  async function handleDelete(slug: string, name: string) {
    const ok = await confirmStore.ask({
      title: "Delete environment?",
      message: `Delete environment "${name}" and all its variables and secrets?`,
      confirmLabel: "Delete",
      danger: true,
    });
    if (!ok) return;

    errorMsg = null;
    try {
      await environmentStore.deleteEnvironment(slug);
      const next = environmentStore.summaries[0]?.slug ?? null;
      if (next) {
        await loadEnvIntoDraft(next);
      } else {
        selectedSlug = null;
        draft = null;
        savedSnapshot = "";
      }
    } catch (err) {
      errorMsg = formatKiteError(err);
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (!open || confirmStore.open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      void requestClose();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (draft && !saving) {
        void handleSave(false);
      }
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget) void requestClose();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="env-modal-title"
      class="flex h-[560px] w-full max-w-4xl flex-col overflow-hidden rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-[var(--shadow-modal)]"
    >
      <!-- Modal Header -->
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-3">
        <div>
          <div class="flex items-center gap-2">
            <h2 id="env-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
              Environments & Git-Safe Secrets
            </h2>
            {#if isDirty}
              <span class="rounded bg-[var(--warning-soft)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--warning)]">
                Unsaved changes
              </span>
            {/if}
          </div>
          <p class="text-[11px] text-[var(--text-muted)]">
            Use <span class="font-mono-code">{"{{variable}}"}</span> in URLs, headers, params, auth, bodies, SSE, and WebSockets.
          </p>
        </div>
        <button
          type="button"
          onclick={() => void requestClose()}
          aria-label="Close environments"
          class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
        >
          <X size={16} />
        </button>
      </div>

      <!-- Body -->
      <div class="flex min-h-0 flex-1 overflow-hidden">
        <!-- Left List -->
        <div class="flex w-60 shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-surface-2)]">
          <form onsubmit={handleCreateEnv} class="flex gap-1.5 border-b border-[var(--border-subtle)] p-2.5">
            <input
              type="text"
              bind:value={newEnvName}
              placeholder="New env (e.g. prod)"
              class="min-w-0 flex-1 px-2 py-1 text-xs"
            />
            <button
              type="submit"
              title="Create Environment"
              class="inline-flex items-center rounded bg-[var(--accent)] px-2 py-1 text-xs font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
            >
              <Plus size={13} />
            </button>
          </form>

          <div class="flex-1 overflow-y-auto p-1.5">
            {#if environmentStore.summaries.length === 0}
              <div class="p-3 text-center text-xs text-[var(--text-muted)]">
                No environments yet.
              </div>
            {:else}
              {#each environmentStore.summaries as summary (summary.slug)}
                <div
                  class="group flex items-center justify-between rounded px-2 py-1.5 text-xs {selectedSlug === summary.slug
                    ? 'bg-[var(--bg-active)] font-medium text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
                >
                  <button
                    type="button"
                    onclick={() => void selectEnv(summary.slug)}
                    class="flex min-w-0 flex-1 flex-col text-left"
                  >
                    <span class="truncate">{summary.name}</span>
                    <span class="font-mono-code text-[10px] text-[var(--text-muted)]">
                      {summary.slug} · {summary.variableCount} vars · {summary.secretCount} secrets
                    </span>
                  </button>
                  <button
                    type="button"
                    onclick={() => void handleDelete(summary.slug, summary.name)}
                    title="Delete environment"
                    class="rounded p-1 text-[var(--text-muted)] opacity-0 hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] group-hover:opacity-100"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              {/each}
            {/if}
          </div>
        </div>

        <!-- Right Editor -->
        <div class="flex min-w-0 flex-1 flex-col overflow-hidden bg-[var(--bg-surface)]">
          {#if !draft}
            <div class="flex flex-1 items-center justify-center text-xs text-[var(--text-muted)]">
              Select or create an environment on the left.
            </div>
          {:else}
            <div class="flex items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-4 py-2.5">
              <div class="flex min-w-0 flex-1 items-center gap-2">
                <label for="env-display-name" class="text-xs font-medium text-[var(--text-secondary)]">
                  Display Name
                </label>
                <input
                  id="env-display-name"
                  type="text"
                  bind:value={draft.name}
                  class="w-52 px-2.5 py-1 text-xs"
                />
                <span class="rounded bg-[var(--bg-surface-2)] px-2 py-0.5 font-mono-code text-[11px] text-[var(--text-muted)]">
                  {draft.slug}
                </span>
              </div>

              <button
                type="button"
                onclick={() => void environmentStore.selectEnvironment(draft?.slug ?? null)}
                class="rounded border border-[var(--border-subtle)] px-2.5 py-1 text-xs {environmentStore.activeSlug === draft.slug
                  ? 'bg-[var(--success-soft)] font-medium text-[var(--success)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
              >
                {environmentStore.activeSlug === draft.slug ? "Active" : "Set Active"}
              </button>
            </div>

            <div class="flex items-center gap-2 border-b border-[var(--border-subtle)] bg-[var(--purple-soft)] px-4 py-1.5 text-[11px] text-[var(--purple)]">
              <ShieldCheck size={14} class="shrink-0" />
              <span>
                Public variables are shareable in Git, while secret values are kept locally in a gitignored secrets file.
              </span>
            </div>

            {#if duplicateKeys.length > 0}
              <div class="mx-4 mt-2 flex items-center gap-2 rounded border border-[var(--warning)]/40 bg-[var(--warning-soft)] px-3 py-1.5 text-xs text-[var(--warning)]">
                <AlertTriangle size={13} class="shrink-0" />
                <span>
                  Duplicate key{duplicateKeys.length === 1 ? "" : "s"}: <code class="font-mono-code">{duplicateKeys.join(", ")}</code> (later rows overwrite earlier ones).
                </span>
              </div>
            {/if}

            {#if errorMsg}
              <div class="mx-4 mt-2 rounded bg-[var(--danger-soft)] px-3 py-1.5 text-xs text-[var(--danger)]">
                {errorMsg}
              </div>
            {/if}

            <div class="min-h-0 flex-1 overflow-y-auto p-4">
              {#if draft.variables.length === 0}
                <div class="rounded border border-dashed border-[var(--border-subtle)] p-6 text-center text-xs text-[var(--text-muted)]">
                  No variables defined in this environment yet.
                </div>
              {:else}
                <div class="overflow-hidden rounded border border-[var(--border-subtle)]">
                  <div class="grid grid-cols-[1fr_1.4fr_76px_32px] items-center bg-[var(--bg-surface-2)] px-2.5 py-1.5 text-[11px] font-medium text-[var(--text-muted)]">
                    <span>Key</span>
                    <span>Value</span>
                    <span class="text-center">Secret</span>
                    <span></span>
                  </div>
                  {#each draft.variables as v (v.id)}
                    <div class="grid grid-cols-[1fr_1.4fr_76px_32px] items-center gap-1.5 border-t border-[var(--border-subtle)] px-2.5 py-1.5">
                      <input
                        type="text"
                        bind:value={v.key}
                        placeholder="var_name"
                        class="w-full px-2 py-1 font-mono-code text-xs"
                      />
                      <div class="flex items-center gap-1">
                        <input
                          type={v.isSecret && !revealedSecrets[v.id] ? "password" : "text"}
                          bind:value={v.value}
                          placeholder={v.isSecret ? "secret value (gitignored)" : "public value"}
                          class="min-w-0 flex-1 px-2 py-1 font-mono-code text-xs"
                        />
                        {#if v.isSecret}
                          <button
                            type="button"
                            onclick={() => toggleReveal(v.id)}
                            title={revealedSecrets[v.id] ? "Hide value" : "Reveal value"}
                            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                          >
                            {#if revealedSecrets[v.id]}
                              <EyeOff size={13} />
                            {:else}
                              <Eye size={13} />
                            {/if}
                          </button>
                        {/if}
                      </div>
                      <button
                        type="button"
                        onclick={() => (v.isSecret = !v.isSecret)}
                        title={v.isSecret ? "Secret value (gitignored locally)" : "Public variable"}
                        class="mx-auto inline-flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium {v.isSecret
                          ? 'bg-[var(--purple-soft)] text-[var(--purple)]'
                          : 'bg-[var(--bg-surface-2)] text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
                      >
                        {#if v.isSecret}
                          <Lock size={11} />
                          Secret
                        {:else}
                          <Unlock size={11} />
                          Public
                        {/if}
                      </button>
                      <button
                        type="button"
                        onclick={() => removeVariable(v.id)}
                        title="Remove variable"
                        class="flex h-6 w-6 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  {/each}
                </div>
              {/if}

              <div class="mt-3 flex items-center gap-2">
                <button
                  type="button"
                  onclick={() => addVariable(false)}
                  class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                >
                  <Plus size={13} />
                  Add Variable
                </button>
                <button
                  type="button"
                  onclick={() => addVariable(true)}
                  class="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--purple-soft)] px-2.5 py-1 text-xs font-medium text-[var(--purple)] hover:opacity-90"
                >
                  <Lock size={12} />
                  Add Secret
                </button>
              </div>
            </div>

            <div class="flex items-center justify-end gap-2 border-t border-[var(--border-subtle)] px-4 py-2.5">
              <button
                type="button"
                onclick={() => void requestClose()}
                class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              >
                Close
              </button>
              <button
                type="button"
                disabled={saving}
                onclick={() => void handleSave(false)}
                class="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
              >
                {saving ? "Saving..." : "Save"}
              </button>
              <button
                type="button"
                disabled={saving}
                onclick={() => void handleSave(true)}
                class="rounded bg-[var(--accent)] px-4 py-1.5 text-xs font-semibold text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
              >
                {saving ? "Saving..." : "Save & Close"}
              </button>
            </div>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
