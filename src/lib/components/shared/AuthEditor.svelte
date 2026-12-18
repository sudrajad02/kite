<script lang="ts">
  import EnvVarInput from "$lib/components/shared/EnvVarInput.svelte";
  import type { AuthConfig } from "$lib/types/common";

  interface Props {
    auth: AuthConfig;
    onchange?: () => void;
  }

  let { auth = $bindable<AuthConfig>({ type: "none" }), onchange }: Props = $props();

  function setAuthType(nextType: AuthConfig["type"]) {
    if (nextType === auth.type) return;
    if (nextType === "none") {
      auth = { type: "none" };
    } else if (nextType === "bearer") {
      auth = { type: "bearer", token: "" };
    } else if (nextType === "basic") {
      auth = { type: "basic", username: "", password: "" };
    } else {
      auth = { type: "apiKey", key: "X-API-Key", value: "", addTo: "header" };
    }
    onchange?.();
  }
</script>

<div class="flex flex-col">
  <div class="flex items-center gap-1 border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 px-3 py-1.5">
    {#each [
      { id: "none", label: "No Auth" },
      { id: "bearer", label: "Bearer Token" },
      { id: "basic", label: "Basic Auth" },
      { id: "apiKey", label: "API Key" },
    ] as opt (opt.id)}
      <button
        type="button"
        onclick={() => setAuthType(opt.id as AuthConfig["type"])}
        class="rounded-md px-2.5 py-1 text-xs font-medium transition-colors {auth.type === opt.id
          ? 'bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs'
          : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
      >
        {opt.label}
      </button>
    {/each}
  </div>

  <div class="max-w-lg p-4">
    {#if auth.type === "bearer"}
      <div class="flex flex-col gap-3">
        <label class="flex flex-col gap-1.5">
          <span class="text-xs font-medium text-[var(--text-secondary)]">Token</span>
          <EnvVarInput
            bind:value={auth.token}
            oninput={() => onchange?.()}
            placeholder={"eyJhbGciOi... or {{api_token}}"}
            paddingClass="px-2.5"
            bordered
            class="h-8 w-full"
          />
        </label>
        <p class="text-[11px] text-[var(--text-muted)]">
          Sent as <code class="font-mono-code">Authorization: Bearer &lt;token&gt;</code>
        </p>
      </div>
    {:else if auth.type === "basic"}
      <div class="flex flex-col gap-3">
        <label class="flex flex-col gap-1.5">
          <span class="text-xs font-medium text-[var(--text-secondary)]">Username</span>
          <EnvVarInput
            bind:value={auth.username}
            oninput={() => onchange?.()}
            placeholder="username"
            paddingClass="px-2.5"
            bordered
            class="h-8 w-full"
          />
        </label>
        <label class="flex flex-col gap-1.5">
          <span class="text-xs font-medium text-[var(--text-secondary)]">Password</span>
          <input
            type="password"
            bind:value={auth.password}
            oninput={() => onchange?.()}
            placeholder="password"
            class="h-8 w-full px-2.5 font-mono-code text-xs"
          />
        </label>
      </div>
    {:else if auth.type === "apiKey"}
      <div class="flex flex-col gap-3">
        <div class="grid grid-cols-[1fr_140px] gap-2.5">
          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-[var(--text-secondary)]">Key Name</span>
            <EnvVarInput
              bind:value={auth.key}
              oninput={() => onchange?.()}
              placeholder="X-API-Key"
              paddingClass="px-2.5"
              bordered
              class="h-8 w-full"
            />
          </label>
          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-[var(--text-secondary)]">Add To</span>
            <select
              bind:value={auth.addTo}
              onchange={() => onchange?.()}
              class="h-8 px-2.5 text-xs"
            >
              <option value="header">Header</option>
              <option value="query">Query Params</option>
            </select>
          </label>
        </div>
        <label class="flex flex-col gap-1.5">
          <span class="text-xs font-medium text-[var(--text-secondary)]">Value</span>
          <EnvVarInput
            bind:value={auth.value}
            oninput={() => onchange?.()}
            placeholder={"{{api_key}}"}
            paddingClass="px-2.5"
            bordered
            class="h-8 w-full"
          />
        </label>
      </div>
    {:else}
      <p class="py-4 text-xs text-[var(--text-muted)]">
        This request does not send authentication credentials. Choose an auth scheme above if needed.
      </p>
    {/if}
  </div>
</div>
