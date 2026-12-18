<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    Check,
    ChevronDown,
    Columns2,
    Command,
    Cookie,
    FolderOpen,
    FolderPlus,
    Layers,
    Minus,
    Monitor,
    Moon,
    PanelLeftClose,
    PanelLeftOpen,
    Pencil,
    Plus,
    Rows2,
    Settings,
    Shield,
    ShieldAlert,
    ShieldCheck,
    Square,
    Sun,
    Type,
    Upload,
    X,
  } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import {
    closeWindow,
    minimizeWindow,
    subscribeWindowMaximized,
    toggleMaximizeWindow,
  } from "$lib/api/window";
  import { cookiesStore } from "$lib/stores/cookies.svelte";
  import { environmentStore } from "$lib/stores/environment.svelte";
  import {
    DEFAULT_FONT_SIZE,
    MAX_FONT_SIZE,
    MIN_FONT_SIZE,
    settingsStore,
  } from "$lib/stores/settings.svelte";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { trustStore } from "$lib/stores/trust.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";
  import type { ThemeMode } from "$lib/types/settings";

  interface Props {
    sidebarOpen: boolean;
    renameWorkspaceOpen: boolean;
    onToggleSidebar: () => void;
    onOpenSettings: () => void;
    onOpenEnvironments: () => void;
    onOpenCookies: () => void;
    onOpenImport: () => void;
    onOpenPalette: () => void;
    onOpenRenameWorkspace: () => void;
    onCloseRenameWorkspace: () => void;
  }

  let {
    sidebarOpen,
    renameWorkspaceOpen,
    onToggleSidebar,
    onOpenSettings,
    onOpenEnvironments,
    onOpenCookies,
    onOpenImport,
    onOpenPalette,
    onOpenRenameWorkspace,
    onCloseRenameWorkspace,
  }: Props = $props();

  let workspaceMenuOpen = $state<boolean>(false);
  let envMenuOpen = $state<boolean>(false);
  let newWsName = $state<string>("");
  let showNewWsModal = $state<boolean>(false);
  let pendingDir = $state<string | null>(null);
  let newWsError = $state<string | null>(null);
  let newWsInputEl = $state<HTMLInputElement | null>(null);
  let renameWsName = $state<string>("");
  let renameWsError = $state<string | null>(null);
  let renameWsSaving = $state<boolean>(false);
  let renameWsInputEl = $state<HTMLInputElement | null>(null);
  let isMaximized = $state<boolean>(false);

  onMount(() => {
    let cleanup: (() => void) | null = null;
    let disposed = false;
    void subscribeWindowMaximized((maximized) => {
      isMaximized = maximized;
    }).then((unlisten) => {
      if (disposed) {
        unlisten();
      } else {
        cleanup = unlisten;
      }
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  });

  $effect(() => {
    if (showNewWsModal) {
      newWsError = null;
      queueMicrotask(() => newWsInputEl?.focus());
    }
  });

  $effect(() => {
    if (renameWorkspaceOpen) {
      renameWsName = workspaceStore.info?.name ?? "";
      renameWsError = null;
      queueMicrotask(() => {
        renameWsInputEl?.focus();
        renameWsInputEl?.select();
      });
    }
  });

  function folderBasename(dirPath: string): string {
    return dirPath.split(/[/\\]/).filter(Boolean).pop() ?? dirPath;
  }

  async function switchToWorkspace(dir: string) {
    workspaceMenuOpen = false;
    if (dir === workspaceStore.rootPath) return;
    try {
      await workspaceStore.openFolder(dir);
      await tabsStore.onWorkspaceSwitched(dir);
      toastStore.success(`Opened workspace "${workspaceStore.info?.name ?? folderBasename(dir)}"`);
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  async function handleOpenWorkspace() {
    workspaceMenuOpen = false;
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string") {
      await switchToWorkspace(selected);
    }
  }

  async function handleStartNewWorkspace() {
    workspaceMenuOpen = false;
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string") {
      pendingDir = selected;
      newWsName = folderBasename(selected) || "My API";
      showNewWsModal = true;
    }
  }

  async function confirmCreateWorkspace(e: SubmitEvent) {
    e.preventDefault();
    if (!pendingDir || !newWsName.trim()) return;
    newWsError = null;
    try {
      await workspaceStore.createNew(pendingDir, newWsName.trim());
      if (workspaceStore.rootPath) {
        await tabsStore.onWorkspaceSwitched(workspaceStore.rootPath);
      }
      toastStore.success(`Initialized workspace "${newWsName.trim()}"`);
      showNewWsModal = false;
      pendingDir = null;
    } catch (err) {
      newWsError = formatKiteError(err);
    }
  }

  function closeNewWsModal() {
    showNewWsModal = false;
    pendingDir = null;
    newWsError = null;
  }

  async function confirmRenameWorkspace(e: SubmitEvent) {
    e.preventDefault();
    const trimmed = renameWsName.trim();
    if (!trimmed || renameWsSaving) return;
    renameWsSaving = true;
    renameWsError = null;
    try {
      await workspaceStore.renameCurrent(trimmed);
      toastStore.success(`Renamed workspace to "${trimmed}"`);
      onCloseRenameWorkspace();
    } catch (err) {
      renameWsError = formatKiteError(err);
    } finally {
      renameWsSaving = false;
    }
  }

  async function handleMinimize() {
    try {
      await minimizeWindow();
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  async function handleToggleMaximize() {
    try {
      isMaximized = await toggleMaximizeWindow();
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  async function handleCloseWindow() {
    try {
      await closeWindow();
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  function cycleTheme() {
    const order: ThemeMode[] = ["system", "dark", "light"];
    const idx = order.indexOf(settingsStore.value.theme);
    const next = order[(idx + 1) % order.length];
    void settingsStore.setTheme(next);
  }

  function toggleSplit() {
    const next =
      settingsStore.value.splitDirection === "horizontal" ? "vertical" : "horizontal";
    void settingsStore.setSplitDirection(next);
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    if (renameWorkspaceOpen) {
      e.preventDefault();
      onCloseRenameWorkspace();
    } else if (showNewWsModal) {
      e.preventDefault();
      closeNewWsModal();
    } else if (workspaceMenuOpen) {
      e.preventDefault();
      workspaceMenuOpen = false;
    } else if (envMenuOpen) {
      e.preventDefault();
      envMenuOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<header
  data-tauri-drag-region
  class="flex h-10 shrink-0 select-none items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-app)] pl-2.5 pr-1"
>
  <div class="flex min-w-0 items-center gap-2">
    <button
      type="button"
      onclick={onToggleSidebar}
      title={sidebarOpen ? "Hide Sidebar (Ctrl+B)" : "Show Sidebar (Ctrl+B)"}
      class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      {#if sidebarOpen}
        <PanelLeftClose size={15} />
      {:else}
        <PanelLeftOpen size={15} />
      {/if}
    </button>

    <div
      data-tauri-drag-region
      class="flex shrink-0 items-center gap-2 font-semibold tracking-tight text-[var(--text-primary)]"
    >
      <div class="pointer-events-none flex h-6 w-6 items-center justify-center rounded-md bg-[var(--accent)] text-xs font-bold text-[var(--accent-contrast)] shadow-sm">
        K
      </div>
      <span class="pointer-events-none hidden sm:inline text-sm">Kite</span>
    </div>

    <div class="h-4 w-px shrink-0 bg-[var(--border-subtle)]"></div>

    <!-- Workspace Switcher & Recent Workspaces -->
    <div class="relative min-w-0">
      <button
        type="button"
        onclick={() => (workspaceMenuOpen = !workspaceMenuOpen)}
        title={workspaceStore.rootPath ?? "Switch or open workspace"}
        class="inline-flex h-7 max-w-[230px] items-center gap-1.5 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <FolderOpen size={13} class="shrink-0 text-[var(--accent)]" />
        <span class="truncate">{workspaceStore.info?.name ?? "No Workspace"}</span>
        <ChevronDown size={12} class="shrink-0 text-[var(--text-muted)]" />
      </button>

      {#if workspaceMenuOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="fixed inset-0 z-30"
          onclick={() => (workspaceMenuOpen = false)}
          onkeydown={() => {}}
        ></div>
        <div class="absolute left-0 top-8 z-40 w-72 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-modal)]">
          {#if workspaceStore.info}
            <div class="flex items-center justify-between gap-2 rounded bg-[var(--bg-surface-2)]/70 px-2 py-1.5 mb-1">
              <div class="min-w-0 flex-1">
                <div class="truncate text-xs font-semibold text-[var(--text-primary)]">
                  {workspaceStore.info.name}
                </div>
                <div class="truncate font-mono-code text-[10px] text-[var(--text-muted)]" title={workspaceStore.info.rootPath}>
                  {workspaceStore.info.rootPath}
                </div>
              </div>
              <button
                type="button"
                onclick={() => {
                  workspaceMenuOpen = false;
                  onOpenRenameWorkspace();
                }}
                title="Rename Workspace"
                class="inline-flex shrink-0 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              >
                <Pencil size={11} />
                Rename
              </button>
            </div>
          {/if}

          <div class="flex items-center gap-1 p-1">
            <button
              type="button"
              onclick={() => void handleOpenWorkspace()}
              class="flex flex-1 items-center justify-center gap-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <FolderOpen size={13} />
              Open Folder
            </button>
            <button
              type="button"
              onclick={() => void handleStartNewWorkspace()}
              class="flex flex-1 items-center justify-center gap-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <FolderPlus size={13} />
              New
            </button>
          </div>

          {#if settingsStore.value.recentWorkspaces.length > 0}
            <div class="my-1 border-t border-[var(--border-subtle)]"></div>
            <div class="px-2 py-1 text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              Recent Workspaces
            </div>
            <div class="max-h-56 overflow-y-auto">
              {#each settingsStore.value.recentWorkspaces as recentPath (recentPath)}
                {@const isCurrent = recentPath === workspaceStore.rootPath}
                <button
                  type="button"
                  onclick={() => void switchToWorkspace(recentPath)}
                  class="flex w-full items-center justify-between gap-2 rounded px-2 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] {isCurrent
                    ? 'bg-[var(--accent-soft)] text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)]'}"
                >
                  <div class="min-w-0 flex-1">
                    <div class="truncate font-medium text-[var(--text-primary)]">
                      {isCurrent && workspaceStore.info ? workspaceStore.info.name : folderBasename(recentPath)}
                    </div>
                    <div class="truncate font-mono-code text-[10px] text-[var(--text-muted)]" title={recentPath}>
                      {recentPath}
                    </div>
                  </div>
                  {#if isCurrent}
                    <Check size={13} class="shrink-0 text-[var(--accent)]" />
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <!-- Draggable Window Titlebar Spacer -->
  <div data-tauri-drag-region class="h-full min-w-[16px] flex-1"></div>

  <div class="flex min-w-0 shrink-0 items-center gap-1">
    <!-- Environment Switcher -->
    <div class="relative flex items-center gap-0.5 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 py-0.5">
      <button
        type="button"
        aria-label="Active Environment"
        onclick={() => {
          workspaceMenuOpen = false;
          envMenuOpen = !envMenuOpen;
        }}
        class="inline-flex h-6 max-w-[140px] items-center gap-1.5 rounded px-1 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <Layers size={13} class="shrink-0 text-[var(--accent)]" />
        <span class="truncate">{environmentStore.activeEnv?.name ?? "No Env"}</span>
        <ChevronDown size={11} class="shrink-0 text-[var(--text-muted)]" />
      </button>
      <div class="h-3.5 w-px bg-[var(--border-subtle)]"></div>
      <button
        type="button"
        onclick={() => {
          envMenuOpen = false;
          onOpenEnvironments();
        }}
        title="Manage Environments & Secrets"
        class="rounded px-1.5 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        Manage
      </button>

      {#if envMenuOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="fixed inset-0 z-30"
          onclick={() => (envMenuOpen = false)}
          onkeydown={() => {}}
        ></div>
        <div class="absolute right-0 top-8 z-40 w-56 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-modal)]">
          <button
            type="button"
            onclick={() => {
              envMenuOpen = false;
              void environmentStore.selectEnvironment(null);
            }}
            class="flex w-full items-center justify-between rounded px-2 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] {!environmentStore.activeSlug
              ? 'bg-[var(--accent-soft)] font-medium text-[var(--text-primary)]'
              : 'text-[var(--text-secondary)]'}"
          >
            <span>No Environment</span>
            {#if !environmentStore.activeSlug}
              <Check size={12} class="text-[var(--accent)]" />
            {/if}
          </button>

          {#if environmentStore.summaries.length > 0}
            <div class="my-1 border-t border-[var(--border-subtle)]"></div>
            <div class="max-h-56 overflow-y-auto">
              {#each environmentStore.summaries as env (env.slug)}
                {@const isActiveEnv = environmentStore.activeSlug === env.slug}
                <button
                  type="button"
                  onclick={() => {
                    envMenuOpen = false;
                    void environmentStore.selectEnvironment(env.slug);
                  }}
                  class="flex w-full items-center justify-between gap-2 rounded px-2 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] {isActiveEnv
                    ? 'bg-[var(--accent-soft)] font-medium text-[var(--text-primary)]'
                    : 'text-[var(--text-secondary)]'}"
                >
                  <div class="min-w-0 flex-1">
                    <div class="truncate text-[var(--text-primary)]">{env.name}</div>
                    <div class="font-mono-code text-[10px] text-[var(--text-muted)]">
                      {env.variableCount} vars · {env.secretCount} secrets
                    </div>
                  </div>
                  {#if isActiveEnv}
                    <Check size={12} class="shrink-0 text-[var(--accent)]" />
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <button
      type="button"
      onclick={onOpenCookies}
      title="Cookie Jar Manager"
      class="inline-flex h-7 items-center gap-1 rounded px-2 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <Cookie size={14} />
      <span class="hidden xl:inline">Cookies</span>
      {#if cookiesStore.cookies.length > 0}
        <span class="rounded-full bg-[var(--accent-soft)] px-1.5 text-[10px] font-medium text-[var(--accent)] tabular-nums">
          {cookiesStore.cookies.length}
        </span>
      {/if}
    </button>

    {#if trustStore.status}
      {@const needsAttention = trustStore.status.hasScripts && !trustStore.status.trusted}
      <button
        type="button"
        onclick={() => trustStore.openReviewModal()}
        title={trustStore.status.trusted
          ? "Workspace Trusted (QuickJS scripts allowed)"
          : trustStore.status.hasScripts
            ? "Workspace Not Trusted (scripts blocked — click to review)"
            : "QuickJS Sandbox Status (no scripts in workspace)"}
        class="inline-flex h-7 items-center gap-1 rounded px-2 text-xs {trustStore.status.trusted
          ? 'text-[var(--success)] hover:bg-[var(--success-soft)]'
          : needsAttention
            ? 'text-[var(--warning)] hover:bg-[var(--warning-soft)]'
            : 'text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]'}"
      >
        {#if trustStore.status.trusted}
          <ShieldCheck size={14} />
        {:else if needsAttention}
          <ShieldAlert size={14} />
        {:else}
          <Shield size={14} />
        {/if}
        <span class="hidden xl:inline">
          {trustStore.status.trusted ? "Trusted" : needsAttention ? "Untrusted" : "Sandbox"}
        </span>
      </button>
    {/if}

    <div class="h-4 w-px bg-[var(--border-subtle)]"></div>

    <button
      type="button"
      onclick={onOpenImport}
      title="Import cURL / Postman v2.1 / OpenAPI 3.x (Ctrl+Shift+I)"
      class="inline-flex h-7 items-center gap-1 rounded px-2 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <Upload size={14} />
      <span class="hidden md:inline">Import</span>
    </button>

    <button
      type="button"
      onclick={onOpenPalette}
      title="Command Palette (Ctrl+K)"
      class="inline-flex h-7 items-center gap-1.5 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <Command size={13} />
      <span class="hidden lg:inline">Palette</span>
      <kbd class="hidden md:inline rounded bg-[var(--bg-surface-2)] px-1 font-mono-code text-[10px] text-[var(--text-muted)]">
        Ctrl+K
      </kbd>
    </button>

    <!-- Font Size Control -->
    <div
      class="flex h-7 shrink-0 items-center overflow-hidden rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)]"
      title="Font Size ({settingsStore.fontSize}px · Ctrl+- / Ctrl+= / Ctrl+0)"
    >
      <button
        type="button"
        disabled={settingsStore.fontSize <= MIN_FONT_SIZE}
        onclick={() => settingsStore.stepFontSize(-1)}
        aria-label="Decrease font size"
        title="Decrease font size (Ctrl+-)"
        class="inline-flex h-full w-6 items-center justify-center text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] disabled:opacity-35"
      >
        <Minus size={11} />
      </button>
      <button
        type="button"
        onclick={() => settingsStore.resetFontSize()}
        aria-label="Reset font size to default"
        title="Reset font size to {DEFAULT_FONT_SIZE}px (Ctrl+0)"
        class="inline-flex h-full items-center gap-1 border-x border-[var(--border-subtle)] px-1.5 font-mono-code text-[11px] text-[var(--text-primary)] tabular-nums hover:bg-[var(--bg-hover)]"
      >
        <Type size={11} class="text-[var(--text-muted)]" />
        <span>{settingsStore.fontSize}</span>
      </button>
      <button
        type="button"
        disabled={settingsStore.fontSize >= MAX_FONT_SIZE}
        onclick={() => settingsStore.stepFontSize(1)}
        aria-label="Increase font size"
        title="Increase font size (Ctrl+=)"
        class="inline-flex h-full w-6 items-center justify-center text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)] disabled:opacity-35"
      >
        <Plus size={11} />
      </button>
    </div>

    <button
      type="button"
      onclick={toggleSplit}
      title="Toggle Split Orientation ({settingsStore.value.splitDirection})"
      class="inline-flex h-7 items-center gap-1 rounded px-2 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      {#if settingsStore.value.splitDirection === "horizontal"}
        <Columns2 size={14} />
      {:else}
        <Rows2 size={14} />
      {/if}
      <span class="hidden lg:inline capitalize">{settingsStore.value.splitDirection}</span>
    </button>

    <button
      type="button"
      onclick={cycleTheme}
      title="Theme: {settingsStore.value.theme} (click to cycle)"
      class="inline-flex h-7 items-center gap-1 rounded px-2 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      {#if settingsStore.value.theme === "dark"}
        <Moon size={14} />
      {:else if settingsStore.value.theme === "light"}
        <Sun size={14} />
      {:else}
        <Monitor size={14} />
      {/if}
      <span class="hidden lg:inline capitalize">{settingsStore.value.theme}</span>
    </button>

    <button
      type="button"
      onclick={onOpenSettings}
      title="Application Settings (Ctrl+,)"
      class="inline-flex h-7 w-7 items-center justify-center rounded text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
    >
      <Settings size={14} />
    </button>

    <div class="mx-1 h-4 w-px bg-[var(--border-subtle)]"></div>

    <!-- Custom Window Controls (Minimize, Maximize/Restore, Close) -->
    <div class="flex items-center gap-0.5">
      <button
        type="button"
        onclick={() => void handleMinimize()}
        aria-label="Minimize window"
        title="Minimize"
        class="inline-flex h-7 w-8 items-center justify-center rounded text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        <Minus size={14} />
      </button>
      <button
        type="button"
        onclick={() => void handleToggleMaximize()}
        aria-label={isMaximized ? "Restore window" : "Maximize window"}
        title={isMaximized ? "Restore" : "Maximize"}
        class="inline-flex h-7 w-8 items-center justify-center rounded text-[var(--text-secondary)] transition-colors hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
      >
        {#if isMaximized}
          <svg
            width="12"
            height="12"
            viewBox="0 0 12 12"
            fill="none"
            stroke="currentColor"
            stroke-width="1.25"
            aria-hidden="true"
          >
            <rect x="1.5" y="3.5" width="7" height="7" rx="0.8" />
            <path d="M3.5 3.5V2.3A0.8 0.8 0 0 1 4.3 1.5H9.7A0.8 0.8 0 0 1 10.5 2.3V7.7A0.8 0.8 0 0 1 9.7 8.5H8.5" />
          </svg>
        {:else}
          <Square size={11} />
        {/if}
      </button>
      <button
        type="button"
        onclick={() => void handleCloseWindow()}
        aria-label="Close window"
        title="Close"
        class="inline-flex h-7 w-8 items-center justify-center rounded text-[var(--text-secondary)] transition-colors hover:bg-[var(--danger)] hover:text-white"
      >
        <X size={14} />
      </button>
    </div>
  </div>
</header>

{#if showNewWsModal}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget) closeNewWsModal();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="new-ws-modal-title"
      class="w-full max-w-md rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 shadow-[var(--shadow-modal)]"
    >
      <form onsubmit={confirmCreateWorkspace}>
        <div class="flex items-center justify-between">
          <h3 id="new-ws-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Initialize Kite Workspace
          </h3>
          <button
            type="button"
            onclick={closeNewWsModal}
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
          >
            <X size={15} />
          </button>
        </div>
        <p class="mt-1 truncate font-mono-code text-[11px] text-[var(--text-muted)]" title={pendingDir ?? ""}>
          {pendingDir}
        </p>
        <label class="mt-3 block text-xs font-medium text-[var(--text-secondary)]">
          Workspace Name
          <input
            bind:this={newWsInputEl}
            type="text"
            bind:value={newWsName}
            required
            class="mt-1 w-full px-2.5 py-1.5 text-xs"
          />
        </label>
        {#if newWsError}
          <div class="mt-3 rounded bg-[var(--danger-soft)] px-2.5 py-1.5 text-xs text-[var(--danger)]">
            {newWsError}
          </div>
        {/if}
        <div class="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onclick={closeNewWsModal}
            class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
          >
            Create Workspace
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if renameWorkspaceOpen && workspaceStore.info}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={(e) => {
      if (e.target === e.currentTarget) onCloseRenameWorkspace();
    }}
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="rename-ws-modal-title"
      class="w-full max-w-md rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4 shadow-[var(--shadow-modal)]"
    >
      <form onsubmit={confirmRenameWorkspace}>
        <div class="flex items-center justify-between">
          <h3 id="rename-ws-modal-title" class="text-sm font-semibold text-[var(--text-primary)]">
            Rename Workspace
          </h3>
          <button
            type="button"
            onclick={onCloseRenameWorkspace}
            aria-label="Close rename workspace dialog"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
          >
            <X size={15} />
          </button>
        </div>
        <p
          class="mt-1 truncate font-mono-code text-[11px] text-[var(--text-muted)]"
          title={workspaceStore.info.rootPath}
        >
          {workspaceStore.info.rootPath}
        </p>
        <label class="mt-3 block text-xs font-medium text-[var(--text-secondary)]">
          Workspace Name
          <input
            bind:this={renameWsInputEl}
            type="text"
            bind:value={renameWsName}
            required
            class="mt-1 w-full px-2.5 py-1.5 text-xs"
          />
        </label>
        <p class="mt-1.5 text-[11px] text-[var(--text-muted)]">
          Updates <code class="font-mono-code">name</code> in <code class="font-mono-code">kite.yaml</code> without moving the folder on disk.
        </p>
        {#if renameWsError}
          <div class="mt-3 rounded bg-[var(--danger-soft)] px-2.5 py-1.5 text-xs text-[var(--danger)]">
            {renameWsError}
          </div>
        {/if}
        <div class="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onclick={onCloseRenameWorkspace}
            class="rounded border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={renameWsSaving || !renameWsName.trim()}
            class="rounded bg-[var(--accent)] px-3 py-1.5 text-xs font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            {renameWsSaving ? "Renaming..." : "Rename"}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
