<script lang="ts">
  import { onDestroy } from "svelte";
  import {
    ChevronsDownUp,
    ChevronsUpDown,
    Folder,
    FolderPlus,
    Plus,
    RefreshCw,
    Search,
    Trash2,
    X,
  } from "lucide-svelte";
  import { formatKiteError } from "$lib/api/errors";
  import { loadRequestFile, saveRequestFile } from "$lib/api/workspace";
  import { confirmStore } from "$lib/stores/confirm.svelte";
  import { historyStore } from "$lib/stores/history.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { tabsStore } from "$lib/stores/tabs.svelte";
  import { toastStore } from "$lib/stores/toast.svelte";
  import { workspaceStore } from "$lib/stores/workspace.svelte";
  import type { RequestKind } from "$lib/types/common";
  import type { RequestDocument, WorkspaceTreeNode } from "$lib/types/workspace";
  import {
    formatBytes,
    formatDuration,
    formatRelativeTime,
    methodBadgeColor,
    slugifyFilename,
    statusColorClass,
  } from "$lib/utils/format";
  import CollectionTree, { type TreeDropTarget } from "./CollectionTree.svelte";

  const WIDTH_STORAGE_KEY = "kite:sidebar-width";
  const DRAG_THRESHOLD_PX = 5;
  const AUTO_EXPAND_DELAY_MS = 550;

  interface Props {
    collapsed: boolean;
  }

  interface PendingDrag {
    node: WorkspaceTreeNode;
    startX: number;
    startY: number;
    pointerId: number;
  }

  interface ActiveDrag {
    node: WorkspaceTreeNode;
    clientX: number;
    clientY: number;
    pointerId: number;
  }

  let { collapsed }: Props = $props();

  function loadSidebarWidth(): number {
    if (typeof localStorage === "undefined") return 256;
    try {
      const parsed = Number.parseFloat(localStorage.getItem(WIDTH_STORAGE_KEY) ?? "");
      if (Number.isFinite(parsed) && parsed >= 200 && parsed <= 420) {
        return parsed;
      }
    } catch {
      // ignore
    }
    return 256;
  }

  type InlineCreateTarget =
    | { parentRelPath: string; mode: "folder" }
    | { parentRelPath: string; mode: "request"; kind: RequestKind };

  let width = $state<number>(loadSidebarWidth());
  let resizing = $state<boolean>(false);
  let activeSection = $state<"collections" | "history">("collections");
  let collectionSearch = $state<string>("");
  let creatingFolder = $state<boolean>(false);
  let newFolderName = $state<string>("");
  let newFolderInputEl = $state<HTMLInputElement | null>(null);
  let newTabMenuOpen = $state<boolean>(false);
  let expanded = $state<Record<string, boolean>>({});
  let expandedExamples = $state<Record<string, boolean>>({});
  let inlineCreate = $state<InlineCreateTarget | null>(null);
  let pendingDrag = $state<PendingDrag | null>(null);
  let activeDrag = $state<ActiveDrag | null>(null);
  let dropTarget = $state<TreeDropTarget | null>(null);
  let movingEntry = $state<boolean>(false);
  let treeScrollEl = $state<HTMLDivElement | null>(null);

  let autoExpandTimer: ReturnType<typeof setTimeout> | null = null;
  let autoExpandTarget: string | null = null;
  let autoScrollRaf: number | null = null;
  let savedBodyUserSelect = "";
  let savedBodyCursor = "";
  let dragStylesApplied = false;

  function filterTreeNodes(nodes: WorkspaceTreeNode[], q: string): WorkspaceTreeNode[] {
    const terms = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (terms.length === 0) return nodes;

    const out: WorkspaceTreeNode[] = [];
    for (const node of nodes) {
      const examplesHay = (node.examples ?? [])
        .map((ex) => `${ex.name} ${ex.status}`)
        .join(" ");
      const hay =
        `${node.name} ${node.relPath} ${node.method ?? ""} ${node.kind ?? ""} ${examplesHay}`.toLowerCase();
      const selfMatches = terms.every((t) => hay.includes(t));
      if (node.nodeType === "folder") {
        const filteredChildren = selfMatches ? node.children : filterTreeNodes(node.children, q);
        if (selfMatches || filteredChildren.length > 0) {
          out.push({ ...node, children: filteredChildren });
        }
      } else if (selfMatches) {
        out.push(node);
      }
    }
    return out;
  }

  let filteredTree = $derived(filterTreeNodes(workspaceStore.tree, collectionSearch));
  let allFolderPaths = $derived(workspaceStore.collectFolderPaths());
  let anyFolderCollapsed = $derived(
    allFolderPaths.some((p) => !(expanded[p] ?? false)),
  );

  // Auto-reveal: expand ancestor folders & scroll active request into view when switching tabs
  let lastRevealedRelPath: string | null = null;
  $effect(() => {
    const relPath = tabsStore.activeTab?.relPath ?? null;
    if (!relPath || relPath === lastRevealedRelPath) {
      if (!relPath) lastRevealedRelPath = null;
      return;
    }
    lastRevealedRelPath = relPath;

    const parts = relPath.split("/");
    if (parts.length > 1) {
      const next: Record<string, boolean> = { ...expanded };
      let changed = false;
      for (let i = 1; i < parts.length; i++) {
        const ancestor = parts.slice(0, i).join("/");
        if (!next[ancestor]) {
          next[ancestor] = true;
          changed = true;
        }
      }
      if (changed) {
        expanded = next;
      }
    }

    requestAnimationFrame(() => {
      if (!treeScrollEl) return;
      const escaped = typeof CSS !== "undefined" && CSS.escape ? CSS.escape(relPath) : relPath;
      const row = treeScrollEl.querySelector<HTMLElement>(
        `[data-drop-kind="request"][data-drop-rel="${escaped}"]`,
      );
      row?.scrollIntoView({ block: "nearest" });
    });
  });

  function toggleFolder(relPath: string) {
    expanded = { ...expanded, [relPath]: !(expanded[relPath] ?? false) };
  }

  function toggleRequestExamples(relPath: string) {
    expandedExamples = {
      ...expandedExamples,
      [relPath]: !(expandedExamples[relPath] ?? false),
    };
  }

  function startCreateInFolder(
    parentRelPath: string,
    mode: "folder" | "request",
    kind: RequestKind = "http",
  ) {
    expanded = { ...expanded, [parentRelPath]: true };
    inlineCreate = mode === "folder" ? { parentRelPath, mode } : { parentRelPath, mode, kind };
  }

  function cancelInlineCreate() {
    inlineCreate = null;
  }

  async function handleCreateSubfolder(parentRelPath: string, name: string) {
    const cleaned = name.trim().replace(/^\/+|\/+$/g, "");
    if (!cleaned) return;
    const targetRelPath = `${parentRelPath}/${cleaned}`;
    try {
      await workspaceStore.createFolder(targetRelPath);
      expanded = { ...expanded, [parentRelPath]: true, [targetRelPath]: true };
      inlineCreate = null;
      toastStore.success(`Created folder "${targetRelPath}"`);
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  function buildBlankDocument(name: string, kind: RequestKind): RequestDocument {
    if (kind === "http") {
      return {
        version: 1,
        kind: "http",
        name,
        http: {
          method: "GET",
          url: "",
          params: [],
          headers: [],
          auth: { type: "none" },
          body: { type: "none" },
          timeoutMs: settingsStore.value.defaultTimeoutMs,
          verifyTls: settingsStore.value.defaultVerifyTls,
          followRedirects: true,
          useCookieJar: true,
        },
        sse: null,
        ws: null,
        scripts: null,
        examples: [],
      };
    }
    if (kind === "sse") {
      return {
        version: 1,
        kind: "sse",
        name,
        http: {
          method: "GET",
          url: "",
          params: [],
          headers: [],
          auth: { type: "none" },
          body: { type: "none" },
          timeoutMs: settingsStore.value.defaultTimeoutMs,
          verifyTls: settingsStore.value.defaultVerifyTls,
          followRedirects: true,
          useCookieJar: false,
        },
        sse: {
          autoReconnect: true,
          retryMs: 3000,
          lastEventId: null,
        },
        ws: null,
        scripts: null,
      };
    }
    return {
      version: 1,
      kind: "ws",
      name,
      http: null,
      sse: null,
      ws: {
        url: "",
        headers: [],
        subprotocols: [],
        auth: { type: "none" },
        verifyTls: settingsStore.value.defaultVerifyTls,
        autoReconnect: false,
        reconnectDelayMs: 3000,
        presets: [],
      },
      scripts: null,
    };
  }

  async function handleCreateRequestInFolder(
    parentRelPath: string,
    name: string,
    kind: RequestKind,
  ) {
    const root = workspaceStore.rootPath;
    const trimmed = name.trim();
    if (!root || !trimmed) return;

    const existing = workspaceStore.collectAllRelPaths();
    const baseSlug = slugifyFilename(trimmed);
    let candidate = `${parentRelPath}/${baseSlug}.yaml`;
    let suffix = 2;
    while (existing.has(candidate.toLowerCase())) {
      candidate = `${parentRelPath}/${baseSlug}-${suffix}.yaml`;
      suffix += 1;
    }

    try {
      const doc = buildBlankDocument(trimmed, kind);
      await saveRequestFile(root, candidate, doc);
      expanded = { ...expanded, [parentRelPath]: true };
      inlineCreate = null;
      await workspaceStore.refreshTree();
      await tabsStore.openWorkspaceRequest(candidate);
      toastStore.success(`Created ${kind.toUpperCase()} request "${trimmed}"`);
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  function toggleAllFolders() {
    const nextVal = anyFolderCollapsed;
    const next: Record<string, boolean> = {};
    for (const p of allFolderPaths) {
      next[p] = nextVal;
    }
    expanded = next;
  }

  function openNewFolderForm() {
    creatingFolder = !creatingFolder;
    if (creatingFolder) {
      queueMicrotask(() => newFolderInputEl?.focus());
    }
  }

  async function handleCreateFolder(e: SubmitEvent) {
    e.preventDefault();
    const cleaned = newFolderName.trim();
    if (!cleaned) return;
    try {
      await workspaceStore.createFolder(cleaned);
      toastStore.success(`Created folder "${cleaned}"`);
      newFolderName = "";
      creatingFolder = false;
    } catch (err) {
      toastStore.error(formatKiteError(err));
    }
  }

  function parentRelPathOf(relPath: string): string {
    const idx = relPath.lastIndexOf("/");
    return idx === -1 ? "" : relPath.slice(0, idx);
  }

  function baseNameOf(relPath: string): string {
    const idx = relPath.lastIndexOf("/");
    return idx === -1 ? relPath : relPath.slice(idx + 1);
  }

  function findFolderChildren(folderRelPath: string): WorkspaceTreeNode[] {
    if (!folderRelPath) return workspaceStore.tree;
    const parts = folderRelPath.split("/");
    let current = workspaceStore.tree;
    for (let i = 0; i < parts.length; i++) {
      const prefix = parts.slice(0, i + 1).join("/");
      const match = current.find(
        (n) => n.nodeType === "folder" && n.relPath === prefix,
      );
      if (!match) return [];
      current = match.children;
    }
    return current;
  }

  function indexInParent(parentRelPath: string, relPath: string): number {
    return findFolderChildren(parentRelPath).findIndex((n) => n.relPath === relPath);
  }

  function isValidDropTarget(dragged: WorkspaceTreeNode, candidate: TreeDropTarget): boolean {
    const targetFolder = candidate.folderRelPath;
    if (dragged.nodeType === "folder") {
      if (
        targetFolder === dragged.relPath ||
        targetFolder.startsWith(`${dragged.relPath}/`)
      ) {
        return false;
      }
    }
    if (candidate.mode === "into") {
      return targetFolder !== parentRelPathOf(dragged.relPath);
    }
    if (targetFolder === parentRelPathOf(dragged.relPath)) {
      const draggedIdx = indexInParent(targetFolder, dragged.relPath);
      if (
        draggedIdx !== -1 &&
        (candidate.index === draggedIdx || candidate.index === draggedIdx + 1)
      ) {
        return false;
      }
    }
    return true;
  }

  function remapPathRecord(
    record: Record<string, boolean>,
    oldRelPath: string,
    newRelPath: string,
  ): Record<string, boolean> {
    const oldPrefix = `${oldRelPath}/`;
    const next: Record<string, boolean> = {};
    for (const [key, val] of Object.entries(record)) {
      if (key === oldRelPath) {
        next[newRelPath] = val;
      } else if (key.startsWith(oldPrefix)) {
        next[`${newRelPath}/${key.slice(oldPrefix.length)}`] = val;
      } else {
        next[key] = val;
      }
    }
    return next;
  }

  function remapEntryUiState(oldRelPath: string, newRelPath: string) {
    expanded = remapPathRecord(expanded, oldRelPath, newRelPath);
    expandedExamples = remapPathRecord(expandedExamples, oldRelPath, newRelPath);
    if (inlineCreate) {
      const oldPrefix = `${oldRelPath}/`;
      if (inlineCreate.parentRelPath === oldRelPath) {
        inlineCreate = { ...inlineCreate, parentRelPath: newRelPath };
      } else if (inlineCreate.parentRelPath.startsWith(oldPrefix)) {
        inlineCreate = {
          ...inlineCreate,
          parentRelPath: `${newRelPath}/${inlineCreate.parentRelPath.slice(oldPrefix.length)}`,
        };
      }
    }
  }

  function applyDragBodyStyles() {
    if (dragStylesApplied || typeof document === "undefined") return;
    savedBodyUserSelect = document.body.style.userSelect;
    savedBodyCursor = document.body.style.cursor;
    document.body.style.userSelect = "none";
    document.body.style.cursor = "grabbing";
    dragStylesApplied = true;
  }

  function clearDragBodyStyles() {
    if (!dragStylesApplied || typeof document === "undefined") return;
    document.body.style.userSelect = savedBodyUserSelect;
    document.body.style.cursor = savedBodyCursor;
    dragStylesApplied = false;
  }

  function clearAutoExpand() {
    if (autoExpandTimer !== null) {
      clearTimeout(autoExpandTimer);
      autoExpandTimer = null;
    }
    autoExpandTarget = null;
  }

  function scheduleAutoExpand(folderRelPath: string | null) {
    if (!folderRelPath || expanded[folderRelPath] !== false) {
      clearAutoExpand();
      return;
    }
    if (autoExpandTarget === folderRelPath) return;
    clearAutoExpand();
    autoExpandTarget = folderRelPath;
    autoExpandTimer = setTimeout(() => {
      if (activeDrag && autoExpandTarget === folderRelPath) {
        expanded = { ...expanded, [folderRelPath]: true };
      }
      clearAutoExpand();
    }, AUTO_EXPAND_DELAY_MS);
  }

  function stopAutoScroll() {
    if (autoScrollRaf !== null) {
      cancelAnimationFrame(autoScrollRaf);
      autoScrollRaf = null;
    }
  }

  function updateDropTarget(clientX: number, clientY: number) {
    if (!activeDrag || typeof document === "undefined") {
      dropTarget = null;
      clearAutoExpand();
      return;
    }
    const el = document.elementFromPoint(clientX, clientY);
    const zone = el instanceof Element ? el.closest<HTMLElement>("[data-drop-kind]") : null;
    if (!zone) {
      dropTarget = null;
      clearAutoExpand();
      return;
    }

    const dragged = activeDrag.node;
    const kind = zone.dataset.dropKind;
    let candidate: TreeDropTarget | null = null;

    if (kind === "root") {
      if (parentRelPathOf(dragged.relPath) !== "") {
        candidate = { mode: "into", folderRelPath: "" };
      } else if (workspaceStore.tree.length > 0) {
        const last = workspaceStore.tree[workspaceStore.tree.length - 1];
        candidate = {
          mode: "line",
          folderRelPath: "",
          index: workspaceStore.tree.length,
          indicatorRelPath: last.relPath,
          edge: "after",
        };
      }
    } else if (kind === "examples") {
      const parentRel = zone.dataset.dropParent ?? "";
      const nodeRel = zone.dataset.dropRel ?? "";
      const idx = indexInParent(parentRel, nodeRel);
      if (idx !== -1) {
        candidate = {
          mode: "line",
          folderRelPath: parentRel,
          index: idx + 1,
          indicatorRelPath: nodeRel,
          edge: "after",
        };
      }
    } else if (kind === "request") {
      const parentRel = zone.dataset.dropParent ?? "";
      const nodeRel = zone.dataset.dropRel ?? "";
      const idx = indexInParent(parentRel, nodeRel);
      if (idx !== -1) {
        const rect = zone.getBoundingClientRect();
        const isBefore = clientY < rect.top + rect.height / 2;
        candidate = {
          mode: "line",
          folderRelPath: parentRel,
          index: isBefore ? idx : idx + 1,
          indicatorRelPath: nodeRel,
          edge: isBefore ? "before" : "after",
        };
      }
    } else if (kind === "folder") {
      const parentRel = zone.dataset.dropParent ?? "";
      const folderRel = zone.dataset.dropRel ?? "";
      const idx = indexInParent(parentRel, folderRel);
      const hasExpandedChildren = zone.dataset.dropExpanded === "true";
      const rect = zone.getBoundingClientRect();
      const relY = (clientY - rect.top) / Math.max(1, rect.height);

      if (relY < 0.25 && idx !== -1) {
        candidate = {
          mode: "line",
          folderRelPath: parentRel,
          index: idx,
          indicatorRelPath: folderRel,
          edge: "before",
        };
      } else if (relY > 0.75 && !hasExpandedChildren && idx !== -1) {
        candidate = {
          mode: "line",
          folderRelPath: parentRel,
          index: idx + 1,
          indicatorRelPath: folderRel,
          edge: "after",
        };
      } else if (
        relY > 0.75 &&
        hasExpandedChildren &&
        folderRel === parentRelPathOf(dragged.relPath)
      ) {
        const firstChild = findFolderChildren(folderRel)[0];
        if (firstChild) {
          candidate = {
            mode: "line",
            folderRelPath: folderRel,
            index: 0,
            indicatorRelPath: firstChild.relPath,
            edge: "before",
          };
        }
      } else {
        candidate = { mode: "into", folderRelPath: folderRel };
      }
    }

    if (!candidate || !isValidDropTarget(dragged, candidate)) {
      dropTarget = null;
      clearAutoExpand();
      return;
    }

    dropTarget = candidate;
    if (candidate.mode === "into" && candidate.folderRelPath) {
      scheduleAutoExpand(candidate.folderRelPath);
    } else {
      clearAutoExpand();
    }
  }

  function tickAutoScroll() {
    if (!activeDrag || !treeScrollEl) {
      autoScrollRaf = null;
      return;
    }
    const rect = treeScrollEl.getBoundingClientRect();
    const edge = 28;
    const y = activeDrag.clientY;
    let delta = 0;
    if (y < rect.top + edge) {
      delta = -Math.max(2, Math.round(((rect.top + edge - y) / edge) * 8));
    } else if (y > rect.bottom - edge) {
      delta = Math.max(2, Math.round(((y - (rect.bottom - edge)) / edge) * 8));
    }
    if (delta !== 0) {
      treeScrollEl.scrollTop += delta;
      updateDropTarget(activeDrag.clientX, activeDrag.clientY);
      autoScrollRaf = requestAnimationFrame(tickAutoScroll);
    } else {
      autoScrollRaf = null;
    }
  }

  function cancelTreeDrag() {
    pendingDrag = null;
    activeDrag = null;
    dropTarget = null;
    clearAutoExpand();
    stopAutoScroll();
    clearDragBodyStyles();
  }

  function startRowPointerDown(e: PointerEvent, node: WorkspaceTreeNode) {
    if (e.button !== 0 || movingEntry) return;
    const target = e.target;
    if (
      target instanceof Element &&
      target.closest("input, select, textarea, form, [data-no-drag]")
    ) {
      return;
    }
    pendingDrag = {
      node,
      startX: e.clientX,
      startY: e.clientY,
      pointerId: e.pointerId,
    };
  }

  function onWindowPointerMove(e: PointerEvent) {
    if (pendingDrag && !activeDrag && e.pointerId === pendingDrag.pointerId) {
      const dist = Math.hypot(e.clientX - pendingDrag.startX, e.clientY - pendingDrag.startY);
      if (dist >= DRAG_THRESHOLD_PX) {
        if (typeof window !== "undefined") {
          window.getSelection()?.removeAllRanges();
        }
        applyDragBodyStyles();
        activeDrag = {
          node: pendingDrag.node,
          clientX: e.clientX,
          clientY: e.clientY,
          pointerId: e.pointerId,
        };
        pendingDrag = null;
        updateDropTarget(e.clientX, e.clientY);
      }
      return;
    }

    if (activeDrag && e.pointerId === activeDrag.pointerId) {
      activeDrag = { ...activeDrag, clientX: e.clientX, clientY: e.clientY };
      updateDropTarget(e.clientX, e.clientY);
      if (treeScrollEl) {
        const rect = treeScrollEl.getBoundingClientRect();
        const edge = 28;
        if (e.clientY < rect.top + edge || e.clientY > rect.bottom - edge) {
          if (autoScrollRaf === null) {
            autoScrollRaf = requestAnimationFrame(tickAutoScroll);
          }
        } else {
          stopAutoScroll();
        }
      }
    }
  }

  function onWindowPointerUp(e: PointerEvent) {
    if (pendingDrag && e.pointerId === pendingDrag.pointerId) {
      pendingDrag = null;
      return;
    }
    if (!activeDrag || e.pointerId !== activeDrag.pointerId) return;

    const dragged = activeDrag.node;
    const target = dropTarget;
    cancelTreeDrag();

    if (typeof window !== "undefined") {
      const suppressClick = (clickEvent: MouseEvent) => {
        clickEvent.preventDefault();
        clickEvent.stopPropagation();
      };
      window.addEventListener("click", suppressClick, { capture: true, once: true });
      setTimeout(() => {
        window.removeEventListener("click", suppressClick, { capture: true });
      }, 0);
    }

    if (target !== null) {
      void handleDropEntry(dragged, target);
    }
  }

  function onWindowPointerCancel(e: PointerEvent) {
    if (
      (pendingDrag && e.pointerId === pendingDrag.pointerId) ||
      (activeDrag && e.pointerId === activeDrag.pointerId)
    ) {
      cancelTreeDrag();
    }
  }

  function onWindowKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape" && (activeDrag || pendingDrag)) {
      e.preventDefault();
      cancelTreeDrag();
    }
  }

  function dragGhostPosition(x: number, y: number): { left: number; top: number } {
    if (typeof window === "undefined") {
      return { left: x + 12, top: y + 12 };
    }
    return {
      left: Math.min(x + 12, Math.max(8, window.innerWidth - 224)),
      top: Math.min(y + 12, Math.max(8, window.innerHeight - 44)),
    };
  }

  async function handleDropEntry(node: WorkspaceTreeNode, target: TreeDropTarget) {
    if (movingEntry) return;
    const targetFolder = target.folderRelPath;
    const targetIndex = target.mode === "line" ? target.index : null;
    const sameParent = targetFolder === parentRelPathOf(node.relPath);

    movingEntry = true;
    try {
      const nextRelPath = await workspaceStore.moveEntry(
        node.relPath,
        targetFolder,
        targetIndex,
      );
      if (nextRelPath !== node.relPath) {
        tabsStore.syncRenamedEntry(node.relPath, nextRelPath);
        remapEntryUiState(node.relPath, nextRelPath);
      }
      if (targetFolder) {
        expanded = { ...expanded, [targetFolder]: true };
      }
      if (sameParent) {
        toastStore.success(`Reordered "${node.name}"`);
      } else {
        const targetLabel = targetFolder ? `"${targetFolder}"` : "root";
        toastStore.success(`Moved "${node.name}" to ${targetLabel}`);
      }
    } catch (err) {
      toastStore.error(`Move failed: ${formatKiteError(err)}`);
    } finally {
      movingEntry = false;
    }
  }

  $effect(() => {
    if (collapsed || activeSection !== "collections") {
      cancelTreeDrag();
    }
  });

  onDestroy(() => {
    cancelTreeDrag();
  });

  async function handleRenameEntry(node: WorkspaceTreeNode, newName: string) {
    const root = workspaceStore.rootPath;
    if (!root) return;
    const parts = node.relPath.split("/");
    parts.pop();
    const parentPrefix = parts.length > 0 ? `${parts.join("/")}/` : "";

    try {
      if (node.nodeType === "folder") {
        const nextRelPath = `${parentPrefix}${newName}`;
        if (nextRelPath === node.relPath) return;
        await workspaceStore.renameEntry(node.relPath, nextRelPath);
        tabsStore.syncRenamedEntry(node.relPath, nextRelPath);
        remapEntryUiState(node.relPath, nextRelPath);
        toastStore.success(`Renamed folder to "${newName}"`);
      } else {
        const ext = node.relPath.endsWith(".yml") ? ".yml" : ".yaml";
        const nextRelPath = `${parentPrefix}${slugifyFilename(newName)}${ext}`;
        if (nextRelPath !== node.relPath) {
          await workspaceStore.renameEntry(node.relPath, nextRelPath);
        }
        const doc = await loadRequestFile(root, nextRelPath);
        doc.name = newName;
        await saveRequestFile(root, nextRelPath, doc);
        await workspaceStore.refreshTree();
        tabsStore.syncRenamedEntry(node.relPath, nextRelPath, newName);
        remapEntryUiState(node.relPath, nextRelPath);
        toastStore.success(`Renamed request to "${newName}"`);
      }
    } catch (err) {
      toastStore.error(`Rename failed: ${formatKiteError(err)}`);
    }
  }

  async function handleDeleteEntry(node: WorkspaceTreeNode) {
    const isFolder = node.nodeType === "folder";
    const ok = await confirmStore.ask({
      title: isFolder ? "Delete folder?" : "Delete request?",
      message: isFolder
        ? `Delete folder "${node.relPath}" and all requests inside it?`
        : `Delete "${node.name}" from this workspace?`,
      confirmLabel: "Delete",
      danger: true,
    });
    if (!ok) return;

    try {
      await workspaceStore.deleteEntry(node.relPath);
      tabsStore.syncDeletedEntry(node.relPath);
      toastStore.info(`Deleted ${node.relPath}`);
    } catch (err) {
      toastStore.error(`Delete failed: ${formatKiteError(err)}`);
    }
  }

  async function handleClearHistory() {
    const ok = await confirmStore.ask({
      title: "Clear all request history?",
      message: "This permanently removes all recorded HTTP, SSE, and WebSocket history entries from local SQLite.",
      confirmLabel: "Clear History",
      danger: true,
    });
    if (!ok) return;
    await historyStore.clear();
    toastStore.info("History cleared");
  }

  function setKindFilter(kind: RequestKind | null) {
    historyStore.kindFilter = kind;
    void historyStore.refresh();
  }

  function startResize(e: PointerEvent) {
    e.preventDefault();
    resizing = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onResizeMove(e: PointerEvent) {
    if (!resizing) return;
    width = Math.min(420, Math.max(200, Math.round(e.clientX)));
  }

  function stopResize() {
    if (!resizing) return;
    resizing = false;
    try {
      localStorage.setItem(WIDTH_STORAGE_KEY, String(width));
    } catch {
      // ignore
    }
  }

  function resetWidth() {
    width = 256;
    try {
      localStorage.setItem(WIDTH_STORAGE_KEY, "256");
    } catch {
      // ignore
    }
  }
</script>

<svelte:window
  onpointermove={onWindowPointerMove}
  onpointerup={onWindowPointerUp}
  onpointercancel={onWindowPointerCancel}
  onblur={cancelTreeDrag}
  onkeydown={onWindowKeyDown}
/>

{#if !collapsed}
  <aside
    style="width: {width}px;"
    class="relative flex h-full shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-app)]"
  >
    <div class="p-1.5 border-b border-[var(--border-subtle)]">
      <div class="flex rounded-md bg-[var(--bg-surface-2)] p-0.5 gap-0.5">
        <button
          type="button"
          onclick={() => (activeSection = "collections")}
          class="flex-1 rounded py-1 text-xs font-medium transition-colors {activeSection === 'collections'
            ? 'bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          Collections
        </button>
        <button
          type="button"
          onclick={() => {
            activeSection = "history";
            void historyStore.refresh();
          }}
          class="flex-1 rounded py-1 text-xs font-medium transition-colors {activeSection === 'history'
            ? 'bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs'
            : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'}"
        >
          History
        </button>
      </div>
    </div>

    {#if activeSection === "collections"}
      <div class="flex items-center justify-between border-b border-[var(--border-subtle)] px-2.5 py-1.5">
        <span class="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          Requests
        </span>
        <div class="relative flex items-center gap-0.5">
          {#if allFolderPaths.length > 0}
            <button
              type="button"
              onclick={toggleAllFolders}
              title={anyFolderCollapsed ? "Expand All Folders" : "Collapse All Folders"}
              class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
            >
              {#if anyFolderCollapsed}
                <ChevronsUpDown size={13} />
              {:else}
                <ChevronsDownUp size={13} />
              {/if}
            </button>
          {/if}
          <button
            type="button"
            onclick={openNewFolderForm}
            title="New Folder"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <FolderPlus size={13} />
          </button>
          <button
            type="button"
            onclick={() => (newTabMenuOpen = !newTabMenuOpen)}
            title="New Request Tab"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <Plus size={13} />
          </button>
          <button
            type="button"
            onclick={() => void workspaceStore.refreshTree()}
            title="Refresh Tree"
            class="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <RefreshCw size={13} />
          </button>

          {#if newTabMenuOpen}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="fixed inset-0 z-30"
              onclick={() => (newTabMenuOpen = false)}
              onkeydown={() => {}}
            ></div>
            <div class="absolute right-0 top-7 z-40 w-36 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-modal)]">
              <button
                type="button"
                onclick={() => {
                  tabsStore.createTab("http");
                  newTabMenuOpen = false;
                }}
                class="flex w-full items-center justify-between rounded px-2 py-1 text-left text-xs hover:bg-[var(--bg-hover)]"
              >
                <span>HTTP</span>
                <span class="font-mono-code text-[10px] font-bold {methodBadgeColor('GET')}">GET</span>
              </button>
              <button
                type="button"
                onclick={() => {
                  tabsStore.createTab("sse");
                  newTabMenuOpen = false;
                }}
                class="flex w-full items-center justify-between rounded px-2 py-1 text-left text-xs hover:bg-[var(--bg-hover)]"
              >
                <span>SSE Stream</span>
                <span class="font-mono-code text-[10px] font-bold {methodBadgeColor('SSE')}">SSE</span>
              </button>
              <button
                type="button"
                onclick={() => {
                  tabsStore.createTab("ws");
                  newTabMenuOpen = false;
                }}
                class="flex w-full items-center justify-between rounded px-2 py-1 text-left text-xs hover:bg-[var(--bg-hover)]"
              >
                <span>WebSocket</span>
                <span class="font-mono-code text-[10px] font-bold {methodBadgeColor('WS')}">WS</span>
              </button>
            </div>
          {/if}
        </div>
      </div>

      <div class="border-b border-[var(--border-subtle)] px-2 py-1.5">
        <div class="relative flex items-center">
          <Search size={12} class="pointer-events-none absolute left-2 text-[var(--text-muted)]" />
          <input
            type="text"
            bind:value={collectionSearch}
            placeholder="Filter collections..."
            class="h-7 w-full bg-[var(--bg-surface)] py-1 pl-6 pr-6 text-xs"
          />
          {#if collectionSearch}
            <button
              type="button"
              onclick={() => (collectionSearch = "")}
              title="Clear filter"
              class="absolute right-1.5 rounded p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            >
              <X size={11} />
            </button>
          {/if}
        </div>
      </div>

      {#if creatingFolder}
        <form onsubmit={handleCreateFolder} class="flex gap-1 border-b border-[var(--border-subtle)] p-2">
          <input
            bind:this={newFolderInputEl}
            type="text"
            bind:value={newFolderName}
            onkeydown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                creatingFolder = false;
                newFolderName = "";
              }
            }}
            placeholder="folder/sub"
            class="min-w-0 flex-1 px-2 py-1 text-xs"
          />
          <button
            type="submit"
            class="rounded bg-[var(--accent)] px-2 py-1 text-xs font-medium text-[var(--accent-contrast)] hover:bg-[var(--accent-hover)]"
          >
            Add
          </button>
        </form>
      {/if}

      <div
        bind:this={treeScrollEl}
        data-drop-kind="root"
        class="relative flex flex-1 flex-col overflow-y-auto p-1.5"
      >
        {#if workspaceStore.loading}
          <div class="p-3 text-xs text-[var(--text-muted)]">Loading workspace...</div>
        {:else if workspaceStore.tree.length === 0}
          <div class="p-3 text-center text-xs text-[var(--text-muted)]">
            No saved requests yet. Press <span class="font-mono-code">Ctrl+S</span> on a tab to save it to this workspace.
          </div>
        {:else if filteredTree.length === 0}
          <div class="p-3 text-center text-xs text-[var(--text-muted)]">
            No matching requests in collections.
          </div>
        {:else}
          <CollectionTree
            nodes={filteredTree}
            activeRelPath={tabsStore.activeTab?.relPath ?? null}
            {expanded}
            {expandedExamples}
            {inlineCreate}
            forceExpanded={collectionSearch.trim().length > 0}
            draggingRelPath={activeDrag?.node.relPath ?? null}
            {dropTarget}
            onRowPointerDown={startRowPointerDown}
            onToggleFolder={toggleFolder}
            onToggleRequestExamples={toggleRequestExamples}
            onSelectRequest={(relPath) =>
              void tabsStore.openWorkspaceRequest(relPath, undefined, { preview: true })}
            onPinRequest={(relPath) =>
              void tabsStore.openWorkspaceRequest(relPath, undefined, { preview: false })}
            onSelectExample={(relPath, idx) =>
              void tabsStore.openWorkspaceRequest(relPath, idx, { preview: true })}
            onStartCreateInFolder={startCreateInFolder}
            onCancelInlineCreate={cancelInlineCreate}
            onCommitSubfolder={handleCreateSubfolder}
            onCommitRequest={handleCreateRequestInFolder}
            onRenameEntry={handleRenameEntry}
            onDeleteEntry={(node) => void handleDeleteEntry(node)}
          />
          <div data-drop-kind="root" class="min-h-8 flex-1"></div>
          {#if activeDrag && parentRelPathOf(activeDrag.node.relPath) !== ""}
            {@const rootActive = dropTarget?.mode === "into" && dropTarget.folderRelPath === ""}
            <div
              data-drop-kind="root"
              class="sticky bottom-1 mt-1 rounded border border-dashed px-2 py-1.5 text-center text-[11px] font-medium backdrop-blur-xs transition-colors {rootActive
                ? 'border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]'
                : 'border-[var(--border-strong)] bg-[var(--bg-surface)]/90 text-[var(--text-muted)]'}"
            >
              Drop here to move to root
            </div>
          {/if}
        {/if}
      </div>
    {:else}
      <div class="flex flex-col gap-1.5 border-b border-[var(--border-subtle)] p-2">
        <div class="relative flex items-center">
          <Search size={13} class="pointer-events-none absolute left-2 text-[var(--text-muted)]" />
          <input
            type="text"
            bind:value={historyStore.search}
            oninput={() => void historyStore.refresh()}
            placeholder="Filter URL or method..."
            class="h-7 w-full bg-[var(--bg-surface)] py-1 pl-7 pr-6 text-xs"
          />
          {#if historyStore.search}
            <button
              type="button"
              onclick={() => {
                historyStore.search = "";
                void historyStore.refresh();
              }}
              title="Clear search"
              class="absolute right-1.5 rounded p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            >
              <X size={11} />
            </button>
          {/if}
        </div>
        <div class="flex items-center justify-between gap-1">
          <div class="flex items-center gap-1">
            {#each [
              { label: "All", val: null },
              { label: "HTTP", val: "http" as RequestKind },
              { label: "SSE", val: "sse" as RequestKind },
              { label: "WS", val: "ws" as RequestKind },
            ] as pill (pill.label)}
              <button
                type="button"
                onclick={() => setKindFilter(pill.val)}
                class="rounded px-1.5 py-0.5 text-[11px] font-medium {historyStore.kindFilter === pill.val
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-muted)] hover:bg-[var(--bg-hover)]'}"
              >
                {pill.label}
              </button>
            {/each}
          </div>
          {#if historyStore.entries.length > 0}
            <button
              type="button"
              onclick={() => void handleClearHistory()}
              title="Clear History"
              class="text-[11px] text-[var(--text-muted)] hover:text-[var(--danger)]"
            >
              Clear
            </button>
          {/if}
        </div>
      </div>

      <div class="flex-1 overflow-y-auto p-1.5">
        {#if historyStore.entries.length === 0}
          <div class="p-3 text-center text-xs text-[var(--text-muted)]">
            No history entries yet.
          </div>
        {:else}
          <div class="flex flex-col gap-1">
            {#each historyStore.entries as entry (entry.id)}
              <div class="group rounded border border-transparent p-1.5 hover:border-[var(--border-subtle)] hover:bg-[var(--bg-hover)]">
                <div class="flex items-center justify-between gap-1">
                  <button
                    type="button"
                    onclick={() => tabsStore.openHistoryEntry(entry, { preview: true })}
                    ondblclick={() => {
                      if (tabsStore.activeTabId) tabsStore.pinTab(tabsStore.activeTabId);
                    }}
                    class="flex min-w-0 flex-1 items-center gap-1.5 text-left"
                  >
                    <span class="font-mono-code text-[10px] font-bold uppercase {methodBadgeColor(entry.method ?? entry.kind)}">
                      {entry.method ?? entry.kind}
                    </span>
                    {#if entry.status !== null}
                      <span class="rounded px-1 py-0.2 font-mono-code text-[10px] {statusColorClass(entry.status)}">
                        {entry.status}
                      </span>
                    {/if}
                    <span class="ml-auto text-[10px] text-[var(--text-muted)]">
                      {formatRelativeTime(entry.timestampMs)}
                    </span>
                  </button>
                  <button
                    type="button"
                    onclick={() => void historyStore.remove(entry.id)}
                    title="Delete entry"
                    class="rounded p-0.5 text-[var(--text-muted)] opacity-0 hover:text-[var(--danger)] group-hover:opacity-100"
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
                <button
                  type="button"
                  onclick={() => tabsStore.openHistoryEntry(entry, { preview: true })}
                  ondblclick={() => {
                    if (tabsStore.activeTabId) tabsStore.pinTab(tabsStore.activeTabId);
                  }}
                  class="mt-0.5 block w-full truncate text-left font-mono-code text-[11px] text-[var(--text-secondary)]"
                  title={entry.url}
                >
                  {entry.url}
                </button>
                {#if entry.durationMs !== null || entry.sizeBytes !== null}
                  <div class="mt-0.5 flex gap-2 text-[10px] text-[var(--text-muted)] tabular-nums">
                    {#if entry.durationMs !== null}
                      <span>{formatDuration(entry.durationMs)}</span>
                    {/if}
                    {#if entry.sizeBytes !== null}
                      <span>{formatBytes(entry.sizeBytes)}</span>
                    {/if}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    <!-- Resize Handle -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onpointerdown={startResize}
      onpointermove={onResizeMove}
      onpointerup={stopResize}
      onpointercancel={stopResize}
      ondblclick={resetWidth}
      title="Drag to resize sidebar · Double-click to reset"
      class="absolute -right-1 top-0 bottom-0 z-20 w-2 cursor-col-resize transition-colors hover:bg-[var(--accent)]/40 {resizing
        ? 'bg-[var(--accent)]/50'
        : ''}"
    ></div>
  </aside>
{/if}

{#if activeDrag}
  {@const dragNode = activeDrag.node}
  {@const ghostPos = dragGhostPosition(activeDrag.clientX, activeDrag.clientY)}
  {@const dragBadge =
    dragNode.kind === "sse" ? "SSE" : dragNode.kind === "ws" ? "WS" : (dragNode.method ?? "HTTP")}
  <div
    style="left: {ghostPos.left}px; top: {ghostPos.top}px;"
    class="pointer-events-none fixed z-50 flex max-w-[216px] items-center gap-1.5 rounded-md border border-[var(--border-strong)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs shadow-[var(--shadow-modal)]"
  >
    {#if dragNode.nodeType === "folder"}
      <Folder size={13} class="shrink-0 text-[var(--accent)]" />
    {:else}
      <span class="shrink-0 font-mono-code text-[10px] font-bold uppercase {methodBadgeColor(dragBadge)}">
        {dragBadge}
      </span>
    {/if}
    <span class="truncate font-medium text-[var(--text-primary)]">{dragNode.name}</span>
    {#if dropTarget !== null}
      {@const sameParent = dropTarget.folderRelPath === parentRelPathOf(dragNode.relPath)}
      <span class="shrink-0 rounded bg-[var(--accent-soft)] px-1 py-0.5 text-[10px] font-medium text-[var(--accent)]">
        {#if dropTarget.mode === "line" && sameParent}
          Reorder
        {:else}
          → {dropTarget.folderRelPath ? baseNameOf(dropTarget.folderRelPath) : "root"}
        {/if}
      </span>
    {/if}
  </div>
{/if}
