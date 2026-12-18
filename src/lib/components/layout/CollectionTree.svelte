<script lang="ts">
  import {
    BookOpen,
    ChevronDown,
    ChevronRight,
    EllipsisVertical,
    FilePlus,
    Folder,
    FolderPlus,
    Pencil,
    Trash2,
  } from "lucide-svelte";
  import Self from "./CollectionTree.svelte";
  import type { RequestKind } from "$lib/types/common";
  import type { WorkspaceTreeNode } from "$lib/types/workspace";
  import { methodBadgeColor, statusColorClass } from "$lib/utils/format";

  export type InlineCreateTarget =
    | { parentRelPath: string; mode: "folder" }
    | { parentRelPath: string; mode: "request"; kind: RequestKind };

  export type TreeDropTarget =
    | { mode: "into"; folderRelPath: string }
    | {
        mode: "line";
        folderRelPath: string;
        index: number;
        indicatorRelPath: string;
        edge: "before" | "after";
      };

  interface Props {
    nodes: WorkspaceTreeNode[];
    depth?: number;
    parentRelPath?: string;
    activeRelPath: string | null;
    expanded: Record<string, boolean>;
    expandedExamples: Record<string, boolean>;
    inlineCreate: InlineCreateTarget | null;
    forceExpanded?: boolean;
    draggingRelPath?: string | null;
    dropTarget?: TreeDropTarget | null;
    onRowPointerDown?: (e: PointerEvent, node: WorkspaceTreeNode) => void;
    onToggleFolder: (relPath: string) => void;
    onToggleRequestExamples: (relPath: string) => void;
    onSelectRequest: (relPath: string) => void;
    onPinRequest?: (relPath: string) => void;
    onSelectExample: (relPath: string, exampleIndex: number) => void;
    onStartCreateInFolder: (
      parentRelPath: string,
      mode: "folder" | "request",
      kind?: RequestKind,
    ) => void;
    onCancelInlineCreate: () => void;
    onCommitSubfolder: (parentRelPath: string, name: string) => Promise<void>;
    onCommitRequest: (parentRelPath: string, name: string, kind: RequestKind) => Promise<void>;
    onRenameEntry: (node: WorkspaceTreeNode, newName: string) => Promise<void>;
    onDeleteEntry: (node: WorkspaceTreeNode) => void;
  }

  let {
    nodes,
    depth = 0,
    parentRelPath = "",
    activeRelPath,
    expanded,
    expandedExamples,
    inlineCreate,
    forceExpanded = false,
    draggingRelPath = null,
    dropTarget = null,
    onRowPointerDown,
    onToggleFolder,
    onToggleRequestExamples,
    onSelectRequest,
    onPinRequest,
    onSelectExample,
    onStartCreateInFolder,
    onCancelInlineCreate,
    onCommitSubfolder,
    onCommitRequest,
    onRenameEntry,
    onDeleteEntry,
  }: Props = $props();

  let editingRelPath = $state<string | null>(null);
  let draftName = $state<string>("");
  let renameInputEl = $state<HTMLInputElement | null>(null);
  let renaming = $state<boolean>(false);

  let inlineName = $state<string>("");
  let inlineKind = $state<RequestKind>("http");
  let inlineSubmitting = $state<boolean>(false);
  let inlineInputEl = $state<HTMLInputElement | null>(null);

  let contextMenu = $state<{ node: WorkspaceTreeNode; x: number; y: number } | null>(null);

  $effect(() => {
    if (inlineCreate && nodes.some((n) => n.nodeType === "folder" && n.relPath === inlineCreate.parentRelPath)) {
      inlineName = "";
      inlineKind = inlineCreate.mode === "request" ? inlineCreate.kind : "http";
      queueMicrotask(() => {
        inlineInputEl?.focus();
      });
    }
  });

  function isExpanded(relPath: string): boolean {
    if (forceExpanded) return true;
    return expanded[relPath] ?? false;
  }

  function areExamplesExpanded(relPath: string): boolean {
    if (forceExpanded) return true;
    return expandedExamples[relPath] ?? false;
  }

  function badgeText(node: WorkspaceTreeNode): string {
    if (node.kind === "sse") return "SSE";
    if (node.kind === "ws") return "WS";
    return node.method ?? "HTTP";
  }

  function compactBadgeText(method: string): string {
    const upper = method.toUpperCase();
    if (upper === "DELETE") return "DEL";
    if (upper === "OPTIONS") return "OPT";
    return method;
  }

  function startRename(node: WorkspaceTreeNode) {
    contextMenu = null;
    editingRelPath = node.relPath;
    draftName = node.name;
    queueMicrotask(() => {
      renameInputEl?.focus();
      renameInputEl?.select();
    });
  }

  function cancelRename() {
    editingRelPath = null;
    draftName = "";
  }

  async function commitRename(node: WorkspaceTreeNode) {
    if (renaming || editingRelPath !== node.relPath) return;
    const trimmed = draftName.trim();
    if (!trimmed || trimmed === node.name) {
      cancelRename();
      return;
    }
    renaming = true;
    try {
      await onRenameEntry(node, trimmed);
      editingRelPath = null;
      draftName = "";
    } finally {
      renaming = false;
    }
  }

  async function submitInlineCreate(parentRelPath: string) {
    if (!inlineCreate || inlineSubmitting) return;
    const trimmed = inlineName.trim();
    if (!trimmed) {
      onCancelInlineCreate();
      return;
    }
    inlineSubmitting = true;
    try {
      if (inlineCreate.mode === "folder") {
        await onCommitSubfolder(parentRelPath, trimmed);
      } else {
        await onCommitRequest(parentRelPath, trimmed, inlineKind);
      }
      inlineName = "";
    } finally {
      inlineSubmitting = false;
    }
  }

  function menuDimensions(node: WorkspaceTreeNode): { width: number; height: number } {
    return node.nodeType === "folder" ? { width: 176, height: 228 } : { width: 160, height: 80 };
  }

  function openEntryMenuAt(x: number, y: number, node: WorkspaceTreeNode) {
    const { width, height } = menuDimensions(node);
    const clampedX = Math.min(x, Math.max(8, window.innerWidth - width - 8));
    const clampedY = Math.min(y, Math.max(8, window.innerHeight - height - 8));
    contextMenu = { node, x: Math.max(8, clampedX), y: Math.max(8, clampedY) };
  }

  function openEntryContextMenu(e: MouseEvent, node: WorkspaceTreeNode) {
    e.preventDefault();
    e.stopPropagation();
    openEntryMenuAt(e.clientX, e.clientY, node);
  }

  function toggleEntryMenuFromButton(e: MouseEvent, node: WorkspaceTreeNode) {
    e.stopPropagation();
    if (contextMenu?.node.relPath === node.relPath) {
      contextMenu = null;
      return;
    }
    const { height } = menuDimensions(node);
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const openUp = rect.bottom + 4 + height + 8 > window.innerHeight;
    const y = openUp ? rect.top - height - 4 : rect.bottom + 4;
    openEntryMenuAt(rect.left, y, node);
  }
  function runMenuAction(action: (node: WorkspaceTreeNode) => void) {
    if (!contextMenu) return;
    const node = contextMenu.node;
    contextMenu = null;
    action(node);
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (contextMenu && e.key === "Escape") {
      e.preventDefault();
      contextMenu = null;
    }
  }}
/>

<div class="flex flex-col">
  {#each nodes as node (node.relPath)}
    {@const isEditing = editingRelPath === node.relPath}
    {@const isDragging = draggingRelPath === node.relPath}
    {@const lineEdge =
      dropTarget?.mode === "line" && dropTarget.indicatorRelPath === node.relPath
        ? dropTarget.edge
        : null}
    {@const isMenuOpen = contextMenu?.node.relPath === node.relPath}
    {#if node.nodeType === "folder"}
      {@const isDropInto =
        dropTarget?.mode === "into" && dropTarget.folderRelPath === node.relPath}
      {@const folderExpanded = isExpanded(node.relPath)}
      <div class="relative flex flex-col">
        {#if lineEdge}
          <div
            style="left: {depth * 12 + 6}px;"
            class="pointer-events-none absolute right-1.5 z-20 flex items-center {lineEdge === 'before'
              ? '-top-[2px]'
              : '-bottom-[2px]'}"
          >
            <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent)]"></span>
            <span class="h-[2px] flex-1 rounded-full bg-[var(--accent)]"></span>
          </div>
        {/if}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          data-drop-kind="folder"
          data-drop-rel={node.relPath}
          data-drop-parent={parentRelPath}
          data-drop-expanded={folderExpanded && node.children.length > 0 ? "true" : "false"}
          onpointerdown={(e) => {
            if (!isEditing) onRowPointerDown?.(e, node);
          }}
          oncontextmenu={(e) => openEntryContextMenu(e, node)}
          class="group flex items-center justify-between gap-1 rounded px-1.5 py-1 text-xs transition-colors {isDragging
            ? 'opacity-45'
            : ''} {isDropInto
            ? 'bg-[var(--accent-soft)] text-[var(--text-primary)] ring-1 ring-inset ring-[var(--accent)]'
            : 'hover:bg-[var(--bg-hover)]'}"
          style="padding-left: {depth * 12 + 6}px;"
        >
          {#if isEditing}
            <form
              onsubmit={(e) => {
                e.preventDefault();
                void commitRename(node);
              }}
              class="flex min-w-0 flex-1 items-center gap-1"
            >
              <span class="h-3.5 w-3.5 shrink-0" aria-hidden="true"></span>
              <Folder size={13} class="shrink-0 text-[var(--accent)]" />
              <input
                bind:this={renameInputEl}
                type="text"
                bind:value={draftName}
                onkeydown={(e) => {
                  if (e.key === "Escape") {
                    e.preventDefault();
                    cancelRename();
                  }
                }}
                onblur={() => void commitRename(node)}
                class="min-w-0 flex-1 px-1.5 py-0.5 text-xs"
              />
            </form>
          {:else}
            <button
              type="button"
              onclick={() => onToggleFolder(node.relPath)}
              class="flex min-w-0 flex-1 items-center gap-1 text-left font-medium text-[var(--text-secondary)]"
            >
              <span class="flex h-3.5 w-3.5 shrink-0 items-center justify-center text-[var(--text-muted)]">
                {#if folderExpanded}
                  <ChevronDown size={13} />
                {:else}
                  <ChevronRight size={13} />
                {/if}
              </span>
              <Folder size={13} class="shrink-0 text-[var(--accent)]" />
              <span class="truncate">{node.name}</span>
            </button>
            <div
              data-no-drag="true"
              class="shrink-0 items-center {isMenuOpen
                ? 'flex'
                : draggingRelPath === null
                  ? 'hidden group-hover:flex group-focus-within:flex'
                  : 'hidden'}"
            >
              <button
                type="button"
                title="Folder actions"
                aria-label="Folder actions"
                aria-expanded={isMenuOpen}
                onclick={(e) => toggleEntryMenuFromButton(e, node)}
                class="rounded p-0.5 transition-colors {isMenuOpen
                  ? 'bg-[var(--bg-surface-3)] text-[var(--text-primary)]'
                  : 'text-[var(--text-muted)] hover:bg-[var(--bg-surface-3)] hover:text-[var(--text-primary)]'}"
              >
                <EllipsisVertical size={12} />
              </button>
            </div>
          {/if}
        </div>

        {#if folderExpanded}
          {#if inlineCreate?.parentRelPath === node.relPath}
            <form
              onsubmit={(e) => {
                e.preventDefault();
                void submitInlineCreate(node.relPath);
              }}
              class="my-0.5 flex items-center gap-1.5 pr-1.5"
              style="padding-left: {(depth + 1) * 12 + 24}px;"
            >
              {#if inlineCreate.mode === "folder"}
                <FolderPlus size={12} class="shrink-0 text-[var(--accent)]" />
                <input
                  bind:this={inlineInputEl}
                  type="text"
                  bind:value={inlineName}
                  onkeydown={(e) => {
                    if (e.key === "Escape") {
                      e.preventDefault();
                      onCancelInlineCreate();
                    }
                  }}
                  placeholder="subfolder-name"
                  class="h-6 min-w-0 flex-1 px-1.5 text-xs"
                />
              {:else}
                <select
                  bind:value={inlineKind}
                  aria-label="Request protocol"
                  class="h-6 shrink-0 px-1 font-mono-code text-[10px] font-bold uppercase"
                >
                  <option value="http">HTTP</option>
                  <option value="sse">SSE</option>
                  <option value="ws">WS</option>
                </select>
                <input
                  bind:this={inlineInputEl}
                  type="text"
                  bind:value={inlineName}
                  onkeydown={(e) => {
                    if (e.key === "Escape") {
                      e.preventDefault();
                      onCancelInlineCreate();
                    }
                  }}
                  placeholder="Request name"
                  class="h-6 min-w-0 flex-1 px-1.5 text-xs"
                />
              {/if}
              <button
                type="submit"
                disabled={inlineSubmitting || !inlineName.trim()}
                class="h-6 shrink-0 rounded bg-[var(--accent)] px-1.5 text-[10.5px] font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)] disabled:opacity-50"
              >
                Add
              </button>
            </form>
          {/if}

          <Self
            nodes={node.children}
            depth={depth + 1}
            parentRelPath={node.relPath}
            {activeRelPath}
            {expanded}
            {expandedExamples}
            {inlineCreate}
            {forceExpanded}
            {draggingRelPath}
            {dropTarget}
            {onRowPointerDown}
            {onToggleFolder}
            {onToggleRequestExamples}
            {onSelectRequest}
            {onPinRequest}
            {onSelectExample}
            {onStartCreateInFolder}
            {onCancelInlineCreate}
            {onCommitSubfolder}
            {onCommitRequest}
            {onRenameEntry}
            {onDeleteEntry}
          />
        {/if}
      </div>
    {:else}
      {@const isSelected = activeRelPath === node.relPath}
      {@const examples = node.examples ?? []}
      <div class="relative flex flex-col">
        {#if lineEdge}
          <div
            style="left: {depth * 12 + 6}px;"
            class="pointer-events-none absolute right-1.5 z-20 flex items-center {lineEdge === 'before'
              ? '-top-[2px]'
              : '-bottom-[2px]'}"
          >
            <span class="h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent)]"></span>
            <span class="h-[2px] flex-1 rounded-full bg-[var(--accent)]"></span>
          </div>
        {/if}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          data-drop-kind="request"
          data-drop-rel={node.relPath}
          data-drop-parent={parentRelPath}
          onpointerdown={(e) => {
            if (!isEditing) onRowPointerDown?.(e, node);
          }}
          oncontextmenu={(e) => openEntryContextMenu(e, node)}
          class="group flex items-center justify-between gap-1 rounded px-1.5 py-1 text-xs transition-colors {isDragging
            ? 'opacity-45'
            : ''} {isSelected
            ? 'bg-[var(--bg-active)] text-[var(--text-primary)]'
            : 'text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]'}"
          style="padding-left: {depth * 12 + 6}px;"
        >
          {#if isEditing}
            {@const fullBadge = badgeText(node)}
            <form
              onsubmit={(e) => {
                e.preventDefault();
                void commitRename(node);
              }}
              class="flex min-w-0 flex-1 items-center gap-1"
            >
              <span class="h-3.5 w-3.5 shrink-0" aria-hidden="true"></span>
              <span
                title={fullBadge}
                class="w-[30px] shrink-0 truncate font-mono-code text-[10px] font-bold uppercase tracking-tight leading-none {methodBadgeColor(fullBadge)}"
              >
                {compactBadgeText(fullBadge)}
              </span>
              <input
                bind:this={renameInputEl}
                type="text"
                bind:value={draftName}
                onkeydown={(e) => {
                  if (e.key === "Escape") {
                    e.preventDefault();
                    cancelRename();
                  }
                }}
                onblur={() => void commitRename(node)}
                class="min-w-0 flex-1 px-1.5 py-0.5 text-xs"
              />
            </form>
          {:else}
            {@const fullBadge = badgeText(node)}
            <div class="flex min-w-0 flex-1 items-center gap-1">
              {#if examples.length > 0}
                <button
                  type="button"
                  data-no-drag="true"
                  onclick={() => onToggleRequestExamples(node.relPath)}
                  title={areExamplesExpanded(node.relPath)
                    ? "Hide saved examples"
                    : `Show ${examples.length} saved example${examples.length === 1 ? "" : "s"}`}
                  class="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--bg-surface-3)] hover:text-[var(--text-primary)]"
                >
                  {#if areExamplesExpanded(node.relPath)}
                    <ChevronDown size={11} />
                  {:else}
                    <ChevronRight size={11} />
                  {/if}
                </button>
              {:else}
                <span class="h-3.5 w-3.5 shrink-0" aria-hidden="true"></span>
              {/if}
              <button
                type="button"
                onclick={() => onSelectRequest(node.relPath)}
                ondblclick={() => onPinRequest?.(node.relPath)}
                class="flex min-w-0 flex-1 items-center gap-1 text-left"
              >
                <span
                  title={fullBadge}
                  class="w-[30px] shrink-0 truncate font-mono-code text-[10px] font-bold uppercase tracking-tight leading-none {methodBadgeColor(fullBadge)}"
                >
                  {compactBadgeText(fullBadge)}
                </span>
                <span class="truncate">{node.name}</span>
                {#if examples.length > 0}
                  <span
                    class="ml-auto shrink-0 rounded-full bg-[var(--bg-surface-2)] px-1.5 text-[9.5px] font-medium text-[var(--text-muted)] tabular-nums {isMenuOpen
                      ? 'hidden'
                      : draggingRelPath === null
                        ? 'group-hover:hidden group-focus-within:hidden'
                        : ''}"
                    title="{examples.length} saved example{examples.length === 1 ? '' : 's'}"
                  >
                    {examples.length}
                  </span>
                {/if}
              </button>
            </div>
            <div
              data-no-drag="true"
              class="shrink-0 items-center {isMenuOpen
                ? 'flex'
                : draggingRelPath === null
                  ? 'hidden group-hover:flex group-focus-within:flex'
                  : 'hidden'}"
            >
              <button
                type="button"
                title="Request actions"
                aria-label="Request actions"
                aria-expanded={isMenuOpen}
                onclick={(e) => toggleEntryMenuFromButton(e, node)}
                class="rounded p-0.5 transition-colors {isMenuOpen
                  ? 'bg-[var(--bg-surface-3)] text-[var(--text-primary)]'
                  : 'text-[var(--text-muted)] hover:bg-[var(--bg-surface-3)] hover:text-[var(--text-primary)]'}"
              >
                <EllipsisVertical size={12} />
              </button>
            </div>
          {/if}
        </div>

        {#if examples.length > 0 && areExamplesExpanded(node.relPath)}
          <div
            data-drop-kind="examples"
            data-drop-rel={node.relPath}
            data-drop-parent={parentRelPath}
            class="flex flex-col"
          >
            {#each examples as ex, idx (`${node.relPath}:ex:${idx}`)}
              <button
                type="button"
                onclick={() => onSelectExample(node.relPath, idx)}
                title="Open example: {ex.name} ({ex.status})"
                style="padding-left: {(depth + 1) * 12 + 24}px;"
                class="flex items-center gap-1.5 rounded px-1.5 py-0.5 text-left text-[11px] text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              >
                <BookOpen size={10} class="shrink-0 text-[var(--text-muted)]" />
                <span class="shrink-0 rounded px-1 py-0.2 font-mono-code text-[9.5px] font-bold {statusColorClass(ex.status)}">
                  {ex.status}
                </span>
                <span class="truncate">{ex.name}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  {/each}
</div>

{#if contextMenu}
  {@const target = contextMenu.node}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-40"
    onclick={() => (contextMenu = null)}
    oncontextmenu={(e) => {
      e.preventDefault();
      contextMenu = null;
    }}
    onkeydown={() => {}}
  ></div>
  <div
    style="left: {contextMenu.x}px; top: {contextMenu.y}px;"
    class="fixed z-50 {target.nodeType === 'folder'
      ? 'w-44'
      : 'w-40'} rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 text-xs shadow-[var(--shadow-modal)]"
  >
    {#if target.nodeType === "folder"}
      <button
        type="button"
        onclick={() =>
          runMenuAction((node) => onStartCreateInFolder(node.relPath, "request", "http"))}
        class="flex w-full items-center justify-between rounded px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <span class="inline-flex items-center gap-1.5">
          <FilePlus size={12} class="text-[var(--text-muted)]" />
          New HTTP Request
        </span>
        <span class="font-mono-code text-[9.5px] font-bold {methodBadgeColor('GET')}">HTTP</span>
      </button>
      <button
        type="button"
        onclick={() =>
          runMenuAction((node) => onStartCreateInFolder(node.relPath, "request", "sse"))}
        class="flex w-full items-center justify-between rounded px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <span class="inline-flex items-center gap-1.5">
          <FilePlus size={12} class="text-[var(--text-muted)]" />
          New SSE Stream
        </span>
        <span class="font-mono-code text-[9.5px] font-bold {methodBadgeColor('SSE')}">SSE</span>
      </button>
      <button
        type="button"
        onclick={() =>
          runMenuAction((node) => onStartCreateInFolder(node.relPath, "request", "ws"))}
        class="flex w-full items-center justify-between rounded px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <span class="inline-flex items-center gap-1.5">
          <FilePlus size={12} class="text-[var(--text-muted)]" />
          New WebSocket
        </span>
        <span class="font-mono-code text-[9.5px] font-bold {methodBadgeColor('WS')}">WS</span>
      </button>
      <div class="my-1 border-t border-[var(--border-subtle)]"></div>
      <button
        type="button"
        onclick={() => runMenuAction((node) => onStartCreateInFolder(node.relPath, "folder"))}
        class="flex w-full items-center gap-1.5 rounded px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <FolderPlus size={12} class="text-[var(--text-muted)]" />
        New Subfolder
      </button>
      <div class="my-1 border-t border-[var(--border-subtle)]"></div>
      <button
        type="button"
        onclick={() => runMenuAction((node) => startRename(node))}
        class="flex w-full items-center gap-1.5 rounded px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <Pencil size={12} class="text-[var(--text-muted)]" />
        Rename Folder
      </button>
      <button
        type="button"
        onclick={() => runMenuAction((node) => onDeleteEntry(node))}
        class="flex w-full items-center gap-1.5 rounded px-2 py-1.5 text-left text-[var(--danger)] hover:bg-[var(--danger-soft)]"
      >
        <Trash2 size={12} />
        Delete Folder
      </button>
    {:else}
      <button
        type="button"
        onclick={() => runMenuAction((node) => startRename(node))}
        class="flex w-full items-center gap-1.5 rounded px-2 py-1.5 text-left text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
      >
        <Pencil size={12} class="text-[var(--text-muted)]" />
        Rename Request
      </button>
      <button
        type="button"
        onclick={() => runMenuAction((node) => onDeleteEntry(node))}
        class="flex w-full items-center gap-1.5 rounded px-2 py-1.5 text-left text-[var(--danger)] hover:bg-[var(--danger-soft)]"
      >
        <Trash2 size={12} />
        Delete Request
      </button>
    {/if}
  </div>
{/if}
