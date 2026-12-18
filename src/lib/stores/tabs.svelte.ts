import { formatKiteError, isUntrustedWorkspaceError } from "$lib/api/errors";
import {
  cancelHttpRequest,
  loadFullResponseFile,
  sendHttpRequest,
} from "$lib/api/http";
import { sseConnect, sseDisconnect } from "$lib/api/sse";
import { loadRequestFile, saveRequestFile } from "$lib/api/workspace";
import { wsConnect, wsDisconnect, wsPing, wsSend } from "$lib/api/ws";
import type { AuthConfig, BodyConfig, KeyValue, RequestKind } from "$lib/types/common";
import type { HistoryEntry } from "$lib/types/history";
import type { HttpRequestSpec, HttpResponse } from "$lib/types/http";
import type { ScriptConfig } from "$lib/types/script";
import type { SseConnectRequest, SseStreamEvent } from "$lib/types/sse";
import type { RequestDocument, ResponseExample, WsPresetData } from "$lib/types/workspace";
import type { WsConnectRequest, WsPayloadFormat, WsStreamEvent } from "$lib/types/ws";
import { newId } from "$lib/utils/format";
import { confirmStore } from "./confirm.svelte";
import { cookiesStore } from "./cookies.svelte";
import { environmentStore } from "./environment.svelte";
import { historyStore } from "./history.svelte";
import { settingsStore } from "./settings.svelte";
import { toastStore } from "./toast.svelte";
import { trustStore } from "./trust.svelte";
import { workspaceStore } from "./workspace.svelte";

const STANDARD_HTTP_METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
const TAB_SESSION_PREFIX = "kite:tab-session:";

export type HttpReqSubTab = "params" | "headers" | "auth" | "body" | "scripts" | "options";
export type HttpResSubTab = "body" | "headers" | "cookies" | "tests" | "console" | "examples";
export type SseCfgSubTab = "headers" | "params" | "auth" | "body" | "scripts" | "options";
export type WsCfgSubTab = "message" | "presets" | "headers" | "subprotocols" | "scripts" | "options";

/** Bounded ring-buffer cap for high-throughput SSE and WS event logs. */
export const MAX_STREAM_EVENTS = 3000;
/** Cap saved example response body size to keep YAML files lightweight and Git-friendly. */
export const MAX_EXAMPLE_BODY_BYTES = 512 * 1024;

export type ConnectionState =
  | "idle"
  | "connecting"
  | "connected"
  | "reconnecting"
  | "error"
  | "closed";

export interface HttpTabState {
  id: string;
  kind: "http";
  title: string;
  relPath: string | null;
  dirty: boolean;
  isPreview: boolean;
  method: string;
  url: string;
  params: KeyValue[];
  headers: KeyValue[];
  auth: AuthConfig;
  body: BodyConfig;
  timeoutMs: number;
  verifyTls: boolean;
  followRedirects: boolean;
  useCookieJar: boolean;
  scripts: ScriptConfig;
  examples: ResponseExample[];
  selectedExampleId: string | null;
  sending: boolean;
  activeRequestId: string | null;
  response: HttpResponse | null;
  error: string | null;
  loadingFull: boolean;
  reqSubTab: HttpReqSubTab;
  resSubTab: HttpResSubTab;
  prettyMode: boolean;
  customMethodMode: boolean;
}

export interface SseLogItem {
  localId: string;
  kind: "connected" | "event" | "reconnecting" | "error" | "closed";
  seq: number | null;
  id: string | null;
  event: string;
  data: string;
  retry: number | null;
  timestampMs: number;
}

export interface SseTabState {
  id: string;
  kind: "sse";
  title: string;
  relPath: string | null;
  dirty: boolean;
  isPreview: boolean;
  method: string;
  url: string;
  params: KeyValue[];
  headers: KeyValue[];
  auth: AuthConfig;
  body: BodyConfig;
  verifyTls: boolean;
  autoReconnect: boolean;
  retryMs: number;
  lastEventId: string;
  scripts: ScriptConfig;
  sessionId: string;
  status: ConnectionState;
  statusDetail: string | null;
  events: SseLogItem[];
  droppedCount: number;
  selectedEventId: string | null;
  detailOpen: boolean;
  searchQuery: string;
  eventTypeFilter: string;
  regexMode: boolean;
  caseSensitive: boolean;
  autoScroll: boolean;
  cfgSubTab: SseCfgSubTab;
}

export interface WsLogItem {
  localId: string;
  kind: "connected" | "message" | "pong" | "reconnecting" | "error" | "closed";
  seq: number | null;
  direction: "sent" | "received" | "system";
  frameKind: "text" | "binary" | "system";
  text: string | null;
  binaryBase64: string | null;
  binaryHex: string | null;
  sizeBytes: number;
  latencyMs: number | null;
  timestampMs: number;
}

export interface WsTabState {
  id: string;
  kind: "ws";
  title: string;
  relPath: string | null;
  dirty: boolean;
  isPreview: boolean;
  url: string;
  headers: KeyValue[];
  subprotocols: string[];
  auth: AuthConfig;
  verifyTls: boolean;
  autoReconnect: boolean;
  reconnectDelayMs: number;
  presets: WsPresetData[];
  scripts: ScriptConfig;
  composerFormat: WsPayloadFormat;
  composerPayload: string;
  sessionId: string;
  status: ConnectionState;
  negotiatedProtocol: string | null;
  lastLatencyMs: number | null;
  statusDetail: string | null;
  messages: WsLogItem[];
  droppedCount: number;
  selectedMessageId: string | null;
  detailOpen: boolean;
  directionFilter: "all" | "sent" | "received" | "system";
  frameKindFilter: "all" | "text" | "binary";
  searchQuery: string;
  regexMode: boolean;
  caseSensitive: boolean;
  autoScroll: boolean;
  cfgSubTab: WsCfgSubTab;
}

export type RequestTab = HttpTabState | SseTabState | WsTabState;

function makeBlankHttpTab(title = "Untitled HTTP"): HttpTabState {
  return {
    id: newId(),
    kind: "http",
    title,
    relPath: null,
    dirty: false,
    isPreview: false,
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
    scripts: { preRequest: null, postResponse: null },
    examples: [],
    selectedExampleId: null,
    sending: false,
    activeRequestId: null,
    response: null,
    error: null,
    loadingFull: false,
    reqSubTab: "params",
    resSubTab: "body",
    prettyMode: true,
    customMethodMode: false,
  };
}

function makeBlankSseTab(title = "Untitled SSE"): SseTabState {
  return {
    id: newId(),
    kind: "sse",
    title,
    relPath: null,
    dirty: false,
    isPreview: false,
    method: "GET",
    url: "",
    params: [],
    headers: [],
    auth: { type: "none" },
    body: { type: "none" },
    verifyTls: settingsStore.value.defaultVerifyTls,
    autoReconnect: true,
    retryMs: 3000,
    lastEventId: "",
    scripts: { preRequest: null, postResponse: null },
    sessionId: newId(),
    status: "idle",
    statusDetail: null,
    events: [],
    droppedCount: 0,
    selectedEventId: null,
    detailOpen: false,
    searchQuery: "",
    eventTypeFilter: "",
    regexMode: false,
    caseSensitive: false,
    autoScroll: true,
    cfgSubTab: "headers",
  };
}

function makeBlankWsTab(title = "Untitled WS"): WsTabState {
  return {
    id: newId(),
    kind: "ws",
    title,
    relPath: null,
    dirty: false,
    isPreview: false,
    url: "",
    headers: [],
    subprotocols: [],
    auth: { type: "none" },
    verifyTls: settingsStore.value.defaultVerifyTls,
    autoReconnect: false,
    reconnectDelayMs: 3000,
    presets: [],
    scripts: { preRequest: null, postResponse: null },
    composerFormat: "json",
    composerPayload: "{\n  \"type\": \"ping\"\n}",
    sessionId: newId(),
    status: "idle",
    negotiatedProtocol: null,
    lastLatencyMs: null,
    statusDetail: null,
    messages: [],
    droppedCount: 0,
    selectedMessageId: null,
    detailOpen: false,
    directionFilter: "all",
    frameKindFilter: "all",
    searchQuery: "",
    regexMode: false,
    caseSensitive: false,
    autoScroll: true,
    cfgSubTab: "message",
  };
}

function pushBounded<T>(arr: T[], item: T): { next: T[]; dropped: number } {
  if (arr.length >= MAX_STREAM_EVENTS) {
    const excess = arr.length - MAX_STREAM_EVENTS + 1;
    return { next: [...arr.slice(excess), item], dropped: excess };
  }
  return { next: [...arr, item], dropped: 0 };
}

class TabsStore {
  tabs = $state<RequestTab[]>([]);
  activeTabId = $state<string | null>(null);
  saveModalTabId = $state<string | null>(null);
  saveExampleModalTabId = $state<string | null>(null);

  activeTab = $derived<RequestTab | null>(
    this.tabs.find((t) => t.id === this.activeTabId) ?? null,
  );

  hasActiveStreams = $derived<boolean>(
    this.tabs.some(
      (t) =>
        (t.kind === "http" && t.sending) ||
        ((t.kind === "sse" || t.kind === "ws") &&
          (t.status === "connecting" ||
            t.status === "connected" ||
            t.status === "reconnecting")),
    ),
  );

  restoringSession = false;

  persistWorkspaceSession(): void {
    if (this.restoringSession || typeof localStorage === "undefined") return;
    const root = workspaceStore.rootPath;
    if (!root) return;
    try {
      const openRelPaths = this.tabs
        .map((t) => t.relPath)
        .filter((p): p is string => Boolean(p));
      const activeRelPath = this.activeTab?.relPath ?? null;
      localStorage.setItem(
        `${TAB_SESSION_PREFIX}${root}`,
        JSON.stringify({ openRelPaths, activeRelPath }),
      );
    } catch {
      // Ignore storage quota errors.
    }
  }

  async restoreWorkspaceSession(rootPath: string | null): Promise<number> {
    if (!rootPath || typeof localStorage === "undefined") return 0;
    let raw: string | null = null;
    try {
      raw = localStorage.getItem(`${TAB_SESSION_PREFIX}${rootPath}`);
    } catch {
      return 0;
    }
    if (!raw) return 0;

    try {
      const parsed = JSON.parse(raw) as {
        openRelPaths?: unknown;
        activeRelPath?: unknown;
      };
      const paths = Array.isArray(parsed.openRelPaths)
        ? parsed.openRelPaths.filter((p): p is string => typeof p === "string" && p.length > 0)
        : [];
      if (paths.length === 0) return 0;

      this.restoringSession = true;
      let restoredCount = 0;
      for (const relPath of paths.slice(0, 20)) {
        try {
          await this.openWorkspaceRequest(relPath);
          restoredCount += 1;
        } catch {
          // Skip files that were removed or moved outside Kite.
        }
      }

      if (typeof parsed.activeRelPath === "string") {
        const activeMatch = this.tabs.find((t) => t.relPath === parsed.activeRelPath);
        if (activeMatch) {
          this.activeTabId = activeMatch.id;
        }
      }
      return restoredCount;
    } catch {
      return 0;
    } finally {
      this.restoringSession = false;
      this.persistWorkspaceSession();
    }
  }

  createTab(kind: RequestKind = "http"): RequestTab {
    const tab =
      kind === "http"
        ? makeBlankHttpTab()
        : kind === "sse"
          ? makeBlankSseTab()
          : makeBlankWsTab();
    this.tabs = [...this.tabs, tab];
    this.activeTabId = tab.id;
    this.persistWorkspaceSession();
    return tab;
  }

  selectTab(id: string): void {
    this.activeTabId = id;
    this.persistWorkspaceSession();
  }

  pinTab(id: string): void {
    const tab = this.tabs.find((t) => t.id === id);
    if (tab && tab.isPreview) {
      tab.isPreview = false;
      this.persistWorkspaceSession();
    }
  }

  private isTabLive(tab: RequestTab): boolean {
    if (tab.kind === "http") return tab.sending;
    return (
      tab.status === "connecting" ||
      tab.status === "connected" ||
      tab.status === "reconnecting"
    );
  }

  private insertTab(tab: RequestTab, preview: boolean): void {
    tab.isPreview = preview;
    if (preview) {
      const previewIdx = this.tabs.findIndex(
        (t) => t.isPreview && !t.dirty && !this.isTabLive(t),
      );
      if (previewIdx !== -1) {
        const next = [...this.tabs];
        next[previewIdx] = tab;
        this.tabs = next;
      } else {
        this.tabs = [...this.tabs, tab];
      }
    } else {
      this.tabs = [...this.tabs, tab];
    }
    this.activeTabId = tab.id;
  }

  markDirty(id: string): void {
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab) return;
    if (!tab.dirty) {
      tab.dirty = true;
    }
    if (tab.isPreview) {
      tab.isPreview = false;
    }
  }

  async requestCloseTab(id: string): Promise<boolean> {
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab) return false;
    if (tab.dirty) {
      const confirmed = await confirmStore.ask({
        title: "Discard unsaved changes?",
        message: `"${tab.title}" has unsaved modifications. Closing it will discard your changes.`,
        confirmLabel: "Discard & Close",
        danger: true,
      });
      if (!confirmed) return false;
    }
    await this.closeTab(id);
    return true;
  }

  async closeOtherTabs(keepId: string): Promise<void> {
    const others = this.tabs.filter((t) => t.id !== keepId);
    const dirtyCount = others.filter((t) => t.dirty).length;
    if (dirtyCount > 0) {
      const ok = await confirmStore.ask({
        title: "Close other tabs?",
        message: `${dirtyCount} other tab${dirtyCount === 1 ? " has" : "s have"} unsaved changes that will be discarded.`,
        confirmLabel: "Discard & Close Others",
        danger: true,
      });
      if (!ok) return;
    }
    for (const tab of others) {
      await this.closeTab(tab.id);
    }
  }

  async closeSavedTabs(): Promise<void> {
    const clean = this.tabs.filter((t) => !t.dirty);
    for (const tab of clean) {
      await this.closeTab(tab.id);
    }
  }

  duplicateTab(id: string): RequestTab | null {
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab) return null;
    const doc = this.tabToDocument(tab, `${tab.title} (Copy)`);
    const cloned = this.documentToTab(doc, null);
    this.tabs = [...this.tabs, cloned];
    this.activeTabId = cloned.id;
    return cloned;
  }

  async closeTab(id: string): Promise<void> {
    const idx = this.tabs.findIndex((t) => t.id === id);
    if (idx === -1) return;
    const tab = this.tabs[idx];

    // Zero orphan tasks: cancel or disconnect active I/O immediately.
    if (tab.kind === "http" && tab.sending && tab.activeRequestId) {
      await cancelHttpRequest(tab.activeRequestId).catch(() => {});
    } else if (tab.kind === "sse") {
      await sseDisconnect(tab.sessionId).catch(() => {});
    } else if (tab.kind === "ws") {
      await wsDisconnect(tab.sessionId).catch(() => {});
    }

    const nextTabs = this.tabs.filter((t) => t.id !== id);
    this.tabs = nextTabs;

    if (this.activeTabId === id) {
      if (nextTabs.length === 0) {
        this.activeTabId = null;
      } else {
        const nextIdx = Math.min(idx, nextTabs.length - 1);
        this.activeTabId = nextTabs[nextIdx].id;
      }
    }
    this.persistWorkspaceSession();
  }

  cycleTab(delta: 1 | -1): void {
    if (this.tabs.length <= 1) return;
    const currentIdx = this.tabs.findIndex((t) => t.id === this.activeTabId);
    const startIdx = currentIdx === -1 ? 0 : currentIdx;
    const nextIdx = (startIdx + delta + this.tabs.length) % this.tabs.length;
    this.activeTabId = this.tabs[nextIdx].id;
    this.persistWorkspaceSession();
  }

  async onWorkspaceSwitched(newRoot: string): Promise<void> {
    this.restoringSession = true;
    try {
      const cleanTabs = this.tabs.filter((t) => !t.dirty);
      for (const t of cleanTabs) {
        await this.closeTab(t.id);
      }
    } finally {
      this.restoringSession = false;
    }

    const restored = await this.restoreWorkspaceSession(newRoot);
    if (restored === 0 && this.tabs.length === 0) {
      this.createTab("http");
    }
  }

  syncRenamedEntry(oldRelPath: string, newRelPath: string, newTitle?: string): void {
    const oldPrefix = `${oldRelPath}/`;
    let changed = false;
    for (const tab of this.tabs) {
      if (!tab.relPath) continue;
      if (tab.relPath === oldRelPath) {
        tab.relPath = newRelPath;
        if (newTitle) {
          tab.title = newTitle;
        }
        changed = true;
      } else if (tab.relPath.startsWith(oldPrefix)) {
        tab.relPath = `${newRelPath}/${tab.relPath.slice(oldPrefix.length)}`;
        changed = true;
      }
    }
    if (changed) this.persistWorkspaceSession();
  }

  syncDeletedEntry(relPath: string): void {
    const prefix = `${relPath}/`;
    let changed = false;
    for (const tab of this.tabs) {
      if (!tab.relPath) continue;
      if (tab.relPath === relPath || tab.relPath.startsWith(prefix)) {
        tab.relPath = null;
        tab.dirty = true;
        changed = true;
      }
    }
    if (changed) this.persistWorkspaceSession();
  }

  private documentToTab(doc: RequestDocument, relPath: string | null = null): RequestTab {
    if (doc.kind === "http") {
      const base = makeBlankHttpTab(doc.name);
      const h = doc.http;
      const method = h?.method ?? "GET";
      const examples = doc.examples ?? [];
      return {
        ...base,
        relPath,
        dirty: relPath === null,
        method,
        customMethodMode: !STANDARD_HTTP_METHODS.includes(method.toUpperCase()),
        url: h?.url ?? "",
        params: h?.params ?? [],
        headers: h?.headers ?? [],
        auth: h?.auth ?? { type: "none" },
        body: h?.body ?? { type: "none" },
        timeoutMs: h?.timeoutMs ?? settingsStore.value.defaultTimeoutMs,
        verifyTls: h?.verifyTls ?? settingsStore.value.defaultVerifyTls,
        followRedirects: h?.followRedirects ?? true,
        useCookieJar: h?.useCookieJar ?? true,
        scripts: {
          preRequest: doc.scripts?.preRequest ?? null,
          postResponse: doc.scripts?.postResponse ?? null,
        },
        examples,
        selectedExampleId: examples[0]?.id ?? null,
      };
    }

    if (doc.kind === "sse") {
      const base = makeBlankSseTab(doc.name);
      const h = doc.http;
      const s = doc.sse;
      return {
        ...base,
        relPath,
        dirty: relPath === null,
        method: h?.method ?? "GET",
        url: h?.url ?? "",
        params: h?.params ?? [],
        headers: h?.headers ?? [],
        auth: h?.auth ?? { type: "none" },
        body: h?.body ?? { type: "none" },
        verifyTls: h?.verifyTls ?? settingsStore.value.defaultVerifyTls,
        autoReconnect: s?.autoReconnect ?? true,
        retryMs: s?.retryMs ?? 3000,
        lastEventId: s?.lastEventId ?? "",
        scripts: {
          preRequest: doc.scripts?.preRequest ?? null,
          postResponse: doc.scripts?.postResponse ?? null,
        },
      };
    }

    const base = makeBlankWsTab(doc.name);
    const w = doc.ws;
    return {
      ...base,
      relPath,
      dirty: relPath === null,
      url: w?.url ?? "",
      headers: w?.headers ?? [],
      subprotocols: w?.subprotocols ?? [],
      auth: w?.auth ?? { type: "none" },
      verifyTls: w?.verifyTls ?? settingsStore.value.defaultVerifyTls,
      autoReconnect: w?.autoReconnect ?? false,
      reconnectDelayMs: w?.reconnectDelayMs ?? 3000,
      presets: w?.presets ?? [],
      scripts: {
        preRequest: doc.scripts?.preRequest ?? null,
        postResponse: doc.scripts?.postResponse ?? null,
      },
    };
  }

  openFromDocument(doc: RequestDocument): RequestTab {
    const tab = this.documentToTab(doc, null);
    this.tabs = [...this.tabs, tab];
    this.activeTabId = tab.id;
    return tab;
  }

  populateHttpTabFromDocument(tabId: string, doc: RequestDocument): void {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "http" || !doc.http) return;

    const h = doc.http;
    tab.method = h.method;
    tab.customMethodMode = !STANDARD_HTTP_METHODS.includes(h.method.toUpperCase());
    tab.url = h.url;
    tab.params = h.params ?? [];
    tab.headers = h.headers ?? [];
    tab.auth = h.auth ?? { type: "none" };
    tab.body = h.body ?? { type: "none" };
    tab.timeoutMs = h.timeoutMs ?? settingsStore.value.defaultTimeoutMs;
    tab.verifyTls = h.verifyTls ?? settingsStore.value.defaultVerifyTls;
    tab.followRedirects = h.followRedirects ?? true;
    tab.useCookieJar = h.useCookieJar ?? true;
    if (doc.scripts) {
      tab.scripts = {
        preRequest: doc.scripts.preRequest ?? null,
        postResponse: doc.scripts.postResponse ?? null,
      };
    }
    if (tab.title === "Untitled HTTP" && doc.name.trim()) {
      tab.title = doc.name.trim();
    }
    tab.dirty = true;
    tab.isPreview = false;
    tab.error = null;
  }

  async openWorkspaceRequest(
    relPath: string,
    exampleIndex?: number,
    options?: { preview?: boolean },
  ): Promise<void> {
    const preview = options?.preview ?? false;
    const existing = this.tabs.find((t) => t.relPath === relPath);
    if (existing) {
      this.activeTabId = existing.id;
      if (!preview && existing.isPreview) {
        existing.isPreview = false;
      }
      if (existing.kind === "http" && typeof exampleIndex === "number") {
        const targetExample = existing.examples[exampleIndex];
        if (targetExample) {
          existing.selectedExampleId = targetExample.id;
          existing.resSubTab = "examples";
        }
      }
      this.persistWorkspaceSession();
      return;
    }

    const root = workspaceStore.rootPath;
    if (!root) return;
    const doc = await loadRequestFile(root, relPath);
    const tab = this.documentToTab(doc, relPath);
    if (tab.kind === "http" && typeof exampleIndex === "number") {
      const targetExample = tab.examples[exampleIndex];
      if (targetExample) {
        tab.selectedExampleId = targetExample.id;
        tab.resSubTab = "examples";
      }
    }
    this.insertTab(tab, preview);
    this.persistWorkspaceSession();
  }

  openHistoryEntry(entry: HistoryEntry, options?: { preview?: boolean }): void {
    const preview = options?.preview ?? false;
    try {
      const parsed = JSON.parse(entry.requestSnapshotJson) as Record<string, unknown>;
      if (entry.kind === "http") {
        const spec = parsed as unknown as HttpRequestSpec;
        const method = spec.method ?? "GET";
        const tab: HttpTabState = {
          ...makeBlankHttpTab(spec.url || "History HTTP"),
          method,
          customMethodMode: !STANDARD_HTTP_METHODS.includes(method.toUpperCase()),
          url: spec.url ?? entry.url,
          params: spec.params ?? [],
          headers: spec.headers ?? [],
          auth: spec.auth ?? { type: "none" },
          body: spec.body ?? { type: "none" },
          timeoutMs: spec.timeoutMs ?? settingsStore.value.defaultTimeoutMs,
          verifyTls: spec.verifyTls ?? settingsStore.value.defaultVerifyTls,
          followRedirects: spec.followRedirects ?? true,
          useCookieJar: spec.useCookieJar ?? true,
          scripts: spec.scripts ?? { preRequest: null, postResponse: null },
        };
        this.insertTab(tab, preview);
      } else if (entry.kind === "sse") {
        const req = parsed as unknown as SseConnectRequest;
        const tab: SseTabState = {
          ...makeBlankSseTab(req.url || "History SSE"),
          method: req.method ?? "GET",
          url: req.url ?? entry.url,
          params: req.params ?? [],
          headers: req.headers ?? [],
          auth: req.auth ?? { type: "none" },
          body: req.body ?? { type: "none" },
          verifyTls: req.verifyTls ?? settingsStore.value.defaultVerifyTls,
          autoReconnect: req.autoReconnect ?? true,
          retryMs: req.retryMs ?? 3000,
          lastEventId: req.lastEventId ?? "",
          scripts: { preRequest: req.preRequestScript ?? null, postResponse: null },
        };
        this.insertTab(tab, preview);
      } else {
        const req = parsed as unknown as WsConnectRequest;
        const tab: WsTabState = {
          ...makeBlankWsTab(req.url || "History WS"),
          url: req.url ?? entry.url,
          headers: req.headers ?? [],
          subprotocols: req.subprotocols ?? [],
          auth: req.auth ?? { type: "none" },
          verifyTls: req.verifyTls ?? settingsStore.value.defaultVerifyTls,
          autoReconnect: req.autoReconnect ?? false,
          reconnectDelayMs: req.reconnectDelayMs ?? 3000,
          scripts: { preRequest: req.preRequestScript ?? null, postResponse: null },
        };
        this.insertTab(tab, preview);
      }
    } catch {
      const tab = this.createTab(entry.kind);
      tab.url = entry.url;
    }
  }

  private packScripts(scripts: ScriptConfig): ScriptConfig | null {
    const pre = scripts.preRequest?.trim() ? scripts.preRequest : null;
    const post = scripts.postResponse?.trim() ? scripts.postResponse : null;
    if (!pre && !post) return null;
    return { preRequest: pre, postResponse: post };
  }

  tabToDocument(tab: RequestTab, nameOverride?: string): RequestDocument {
    const name = nameOverride ?? tab.title;
    const scripts = this.packScripts($state.snapshot(tab.scripts));
    if (tab.kind === "http") {
      return {
        version: 1,
        kind: "http",
        name,
        http: {
          method: tab.method,
          url: tab.url,
          params: tab.params,
          headers: tab.headers,
          auth: tab.auth,
          body: tab.body,
          timeoutMs: tab.timeoutMs,
          verifyTls: tab.verifyTls,
          followRedirects: tab.followRedirects,
          useCookieJar: tab.useCookieJar,
        },
        sse: null,
        ws: null,
        scripts,
        examples: $state.snapshot(tab.examples),
      };
    }
    if (tab.kind === "sse") {
      return {
        version: 1,
        kind: "sse",
        name,
        http: {
          method: tab.method,
          url: tab.url,
          params: tab.params,
          headers: tab.headers,
          auth: tab.auth,
          body: tab.body,
          timeoutMs: settingsStore.value.defaultTimeoutMs,
          verifyTls: tab.verifyTls,
          followRedirects: true,
          useCookieJar: false,
        },
        sse: {
          autoReconnect: tab.autoReconnect,
          retryMs: tab.retryMs,
          lastEventId: tab.lastEventId.trim() || null,
        },
        ws: null,
        scripts,
      };
    }
    return {
      version: 1,
      kind: "ws",
      name,
      http: null,
      sse: null,
      ws: {
        url: tab.url,
        headers: tab.headers,
        subprotocols: tab.subprotocols,
        auth: tab.auth,
        verifyTls: tab.verifyTls,
        autoReconnect: tab.autoReconnect,
        reconnectDelayMs: tab.reconnectDelayMs,
        presets: $state.snapshot(tab.presets),
      },
      scripts,
    };
  }

  async saveTab(id: string, relPath?: string, displayName?: string): Promise<string | null> {
    const tab = this.tabs.find((t) => t.id === id);
    const root = workspaceStore.rootPath;
    if (!tab) return null;
    if (!root) {
      toastStore.error("Open or create a workspace before saving requests.");
      return null;
    }

    const targetPath = relPath ?? tab.relPath;
    if (!targetPath) {
      this.saveModalTabId = tab.id;
      return null;
    }

    const name = displayName?.trim() || tab.title;
    const doc = this.tabToDocument(tab, name);
    await saveRequestFile(root, targetPath, doc);
    const finalRelPath =
      targetPath.endsWith(".yaml") || targetPath.endsWith(".yml")
        ? targetPath
        : `${targetPath}.yaml`;
    tab.relPath = finalRelPath;
    tab.title = name;
    tab.dirty = false;
    this.persistWorkspaceSession();
    await workspaceStore.refreshTree();
    return finalRelPath;
  }

  async saveTabWithFeedback(id: string): Promise<void> {
    try {
      const savedPath = await this.saveTab(id);
      if (savedPath) {
        const title = this.tabs.find((t) => t.id === id)?.title ?? "request";
        toastStore.success(`Saved "${title}"`);
      }
    } catch (err) {
      toastStore.error(`Save failed: ${formatKiteError(err)}`);
    }
  }

  buildHttpRequestSpec(tab: HttpTabState, requestId = "export"): HttpRequestSpec {
    return {
      requestId,
      method: tab.method,
      url: tab.url,
      params: $state.snapshot(tab.params),
      headers: $state.snapshot(tab.headers),
      auth: $state.snapshot(tab.auth),
      body: $state.snapshot(tab.body),
      timeoutMs: tab.timeoutMs,
      verifyTls: tab.verifyTls,
      followRedirects: tab.followRedirects,
      proxy: $state.snapshot(settingsStore.value.proxy),
      useCookieJar: tab.useCookieJar,
      workspaceRoot: workspaceStore.rootPath,
      envSlug: environmentStore.activeSlug,
      scripts: this.packScripts($state.snapshot(tab.scripts)),
    };
  }

  async sendHttp(tabId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "http") return;

    if (tab.sending && tab.activeRequestId) {
      await cancelHttpRequest(tab.activeRequestId).catch(() => {});
      return;
    }

    const reqId = newId();
    tab.isPreview = false;
    tab.sending = true;
    tab.activeRequestId = reqId;
    tab.error = null;

    try {
      const resp = await sendHttpRequest(this.buildHttpRequestSpec(tab, reqId));
      tab.response = resp;
      void historyStore.refresh();
      if (tab.useCookieJar && resp.receivedCookies.length > 0) {
        void cookiesStore.refresh();
      }
      if (resp.scriptReport) {
        if (resp.scriptReport.envUpdatesCount > 0) {
          void environmentStore.loadForWorkspace(workspaceStore.rootPath);
          const n = resp.scriptReport.envUpdatesCount;
          toastStore.success(`Updated ${n} environment variable${n === 1 ? "" : "s"}`);
        }
        if (resp.scriptReport.error) {
          toastStore.error(`Script error: ${resp.scriptReport.error}`);
        } else {
          const warnOrErr = resp.scriptReport.console.find(
            (c) => c.level === "error" || c.level === "warn",
          );
          if (warnOrErr) {
            if (warnOrErr.level === "error") {
              toastStore.error(`Script console: ${warnOrErr.message}`);
            } else {
              toastStore.info(`Script warning: ${warnOrErr.message}`);
            }
          }
        }
      }
    } catch (err) {
      if (isUntrustedWorkspaceError(err)) {
        trustStore.promptTrust(
          "This HTTP request defines QuickJS scripts. Trust the workspace to execute them.",
          () => this.sendHttp(tabId),
        );
      }
      tab.error = formatKiteError(err);
    } finally {
      tab.sending = false;
      tab.activeRequestId = null;
    }
  }

  async loadFullHttpBody(tabId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "http" || !tab.response?.tempFilePath) return;

    tab.loadingFull = true;
    try {
      const fullText = await loadFullResponseFile(tab.response.tempFilePath);
      tab.response = {
        ...tab.response,
        bodyText: fullText,
        isTruncated: false,
        previewBytes: tab.response.sizeBytes,
      };
    } catch (err) {
      tab.error = formatKiteError(err);
    } finally {
      tab.loadingFull = false;
    }
  }

  async saveResponseExample(
    tabId: string,
    options: {
      name: string;
      includeHeaders: boolean;
      stripSetCookie: boolean;
    },
  ): Promise<{ savedToDisk: boolean; truncated: boolean } | null> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "http" || !tab.response) return null;
    if (tab.response.isBinary) {
      toastStore.error("Binary responses cannot be saved as YAML examples. Use Save File instead.");
      return null;
    }

    const trimmedName = options.name.trim();
    if (!trimmedName) return null;

    let body = tab.response.bodyText;
    let truncated = tab.response.isTruncated;
    if (body.length > MAX_EXAMPLE_BODY_BYTES) {
      body = body.slice(0, MAX_EXAMPLE_BODY_BYTES);
      truncated = true;
    }

    const headers = options.includeHeaders
      ? tab.response.headers
          .filter((h) => !options.stripSetCookie || h.key.toLowerCase() !== "set-cookie")
          .map((h) => ({ key: h.key, value: h.value }))
      : [];

    const example: ResponseExample = {
      id: newId(),
      name: trimmedName,
      status: tab.response.status,
      statusText: tab.response.statusText,
      headers,
      contentType: tab.response.contentType,
      body,
      createdAtMs: Date.now(),
    };

    tab.examples = [...tab.examples, example];
    tab.selectedExampleId = example.id;
    tab.resSubTab = "examples";

    if (tab.relPath && workspaceStore.rootPath) {
      await this.saveTab(tab.id);
      return { savedToDisk: true, truncated };
    }

    tab.dirty = true;
    return { savedToDisk: false, truncated };
  }

  async renameResponseExample(tabId: string, exampleId: string, newName: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "http") return;
    const trimmed = newName.trim();
    if (!trimmed) return;

    tab.examples = tab.examples.map((ex) =>
      ex.id === exampleId ? { ...ex, name: trimmed } : ex,
    );

    if (tab.relPath && workspaceStore.rootPath) {
      await this.saveTab(tab.id);
    } else {
      tab.dirty = true;
    }
  }

  async deleteResponseExample(tabId: string, exampleId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "http") return;

    tab.examples = tab.examples.filter((ex) => ex.id !== exampleId);
    if (tab.selectedExampleId === exampleId) {
      tab.selectedExampleId = tab.examples[0]?.id ?? null;
    }
    if (tab.examples.length === 0 && tab.resSubTab === "examples") {
      tab.resSubTab = "body";
    }

    if (tab.relPath && workspaceStore.rootPath) {
      await this.saveTab(tab.id);
    } else {
      tab.dirty = true;
    }
  }

  async toggleSseConnection(tabId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "sse") return;

    if (
      tab.status === "connecting" ||
      tab.status === "connected" ||
      tab.status === "reconnecting"
    ) {
      await sseDisconnect(tab.sessionId).catch(() => {});
      return;
    }

    tab.isPreview = false;
    tab.sessionId = newId();
    tab.status = "connecting";
    tab.statusDetail = "Connecting...";

    try {
      await sseConnect(
        {
          sessionId: tab.sessionId,
          method: tab.method,
          url: tab.url,
          params: $state.snapshot(tab.params),
          headers: $state.snapshot(tab.headers),
          auth: $state.snapshot(tab.auth),
          body: $state.snapshot(tab.body),
          verifyTls: tab.verifyTls,
          proxy: $state.snapshot(settingsStore.value.proxy),
          autoReconnect: tab.autoReconnect,
          retryMs: tab.retryMs,
          lastEventId: tab.lastEventId.trim() || null,
          workspaceRoot: workspaceStore.rootPath,
          envSlug: environmentStore.activeSlug,
          preRequestScript: tab.scripts.preRequest?.trim() ? tab.scripts.preRequest : null,
        },
        (ev) => this.handleSseEvent(tab.id, ev),
      );
      void historyStore.refresh();
      if (tab.scripts.preRequest?.trim()) {
        void environmentStore.loadForWorkspace(workspaceStore.rootPath);
      }
    } catch (err) {
      tab.status = "error";
      tab.statusDetail = formatKiteError(err);
      if (isUntrustedWorkspaceError(err)) {
        trustStore.promptTrust(
          "This SSE request defines a Pre-request script. Trust the workspace to execute it.",
          () => this.toggleSseConnection(tabId),
        );
      }
    }
  }

  private handleSseEvent(tabId: string, ev: SseStreamEvent): void {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "sse" || ev.sessionId !== tab.sessionId) return;

    let item: SseLogItem;
    switch (ev.type) {
      case "connected":
        tab.status = "connected";
        tab.statusDetail = `HTTP ${ev.status}`;
        item = {
          localId: newId(),
          kind: "connected",
          seq: null,
          id: null,
          event: "open",
          data: `Connected (HTTP ${ev.status})`,
          retry: null,
          timestampMs: ev.timestampMs,
        };
        break;
      case "event":
        item = {
          localId: newId(),
          kind: "event",
          seq: ev.seq,
          id: ev.id,
          event: ev.event,
          data: ev.data,
          retry: ev.retry,
          timestampMs: ev.timestampMs,
        };
        break;
      case "reconnecting":
        tab.status = "reconnecting";
        tab.statusDetail = `Attempt #${ev.attempt} in ${ev.delayMs}ms`;
        item = {
          localId: newId(),
          kind: "reconnecting",
          seq: null,
          id: ev.lastEventId,
          event: "reconnecting",
          data: `${ev.reason} (attempt #${ev.attempt}, delay ${ev.delayMs}ms)`,
          retry: ev.delayMs,
          timestampMs: ev.timestampMs,
        };
        break;
      case "error":
        tab.status = "error";
        tab.statusDetail = ev.message;
        item = {
          localId: newId(),
          kind: "error",
          seq: null,
          id: null,
          event: "error",
          data: ev.message,
          retry: null,
          timestampMs: ev.timestampMs,
        };
        break;
      case "closed":
        tab.status = "closed";
        tab.statusDetail = ev.reason;
        item = {
          localId: newId(),
          kind: "closed",
          seq: null,
          id: null,
          event: "closed",
          data: ev.reason,
          retry: null,
          timestampMs: ev.timestampMs,
        };
        break;
    }

    const res = pushBounded(tab.events, item);
    tab.events = res.next;
    tab.droppedCount += res.dropped;
  }

  async toggleWsConnection(tabId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;

    if (
      tab.status === "connecting" ||
      tab.status === "connected" ||
      tab.status === "reconnecting"
    ) {
      await wsDisconnect(tab.sessionId).catch(() => {});
      return;
    }

    tab.isPreview = false;
    tab.sessionId = newId();
    tab.status = "connecting";
    tab.negotiatedProtocol = null;
    tab.statusDetail = "Connecting...";

    try {
      await wsConnect(
        {
          sessionId: tab.sessionId,
          url: tab.url,
          headers: $state.snapshot(tab.headers),
          subprotocols: $state.snapshot(tab.subprotocols),
          auth: $state.snapshot(tab.auth),
          verifyTls: tab.verifyTls,
          autoReconnect: tab.autoReconnect,
          reconnectDelayMs: tab.reconnectDelayMs,
          workspaceRoot: workspaceStore.rootPath,
          envSlug: environmentStore.activeSlug,
          preRequestScript: tab.scripts.preRequest?.trim() ? tab.scripts.preRequest : null,
        },
        (ev) => this.handleWsEvent(tab.id, ev),
      );
      void historyStore.refresh();
      if (tab.scripts.preRequest?.trim()) {
        void environmentStore.loadForWorkspace(workspaceStore.rootPath);
      }
    } catch (err) {
      tab.status = "error";
      tab.statusDetail = formatKiteError(err);
      if (isUntrustedWorkspaceError(err)) {
        trustStore.promptTrust(
          "This WebSocket request defines a Pre-request script. Trust the workspace to execute it.",
          () => this.toggleWsConnection(tabId),
        );
      }
    }
  }

  async sendWsMessage(tabId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;
    try {
      await wsSend({
        sessionId: tab.sessionId,
        format: tab.composerFormat,
        payload: tab.composerPayload,
        workspaceRoot: workspaceStore.rootPath,
        envSlug: environmentStore.activeSlug,
      });
    } catch (err) {
      const res = pushBounded(tab.messages, {
        localId: newId(),
        kind: "error",
        seq: null,
        direction: "system",
        frameKind: "system",
        text: formatKiteError(err),
        binaryBase64: null,
        binaryHex: null,
        sizeBytes: 0,
        latencyMs: null,
        timestampMs: Date.now(),
      });
      tab.messages = res.next;
      tab.droppedCount += res.dropped;
    }
  }

  async pingWs(tabId: string): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;
    try {
      await wsPing(tab.sessionId);
    } catch (err) {
      tab.statusDetail = formatKiteError(err);
    }
  }

  saveWsPreset(tabId: string, presetName: string): void {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;
    const trimmed = presetName.trim();
    if (!trimmed) return;
    const nextPreset: WsPresetData = {
      name: trimmed,
      format: tab.composerFormat,
      payload: tab.composerPayload,
    };
    const existingIdx = tab.presets.findIndex((p) => p.name === trimmed);
    if (existingIdx >= 0) {
      tab.presets = tab.presets.map((p, i) => (i === existingIdx ? nextPreset : p));
    } else {
      tab.presets = [...tab.presets, nextPreset];
    }
    tab.dirty = true;
  }

  loadWsPreset(tabId: string, preset: WsPresetData): void {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;
    tab.composerFormat = preset.format;
    tab.composerPayload = preset.payload;
  }

  async sendWsPreset(tabId: string, preset: WsPresetData): Promise<void> {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;
    tab.composerFormat = preset.format;
    tab.composerPayload = preset.payload;
    await this.sendWsMessage(tabId);
  }

  deleteWsPreset(tabId: string, presetName: string): void {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws") return;
    tab.presets = tab.presets.filter((p) => p.name !== presetName);
    tab.dirty = true;
  }

  private handleWsEvent(tabId: string, ev: WsStreamEvent): void {
    const tab = this.tabs.find((t) => t.id === tabId);
    if (!tab || tab.kind !== "ws" || ev.sessionId !== tab.sessionId) return;

    let item: WsLogItem;
    switch (ev.type) {
      case "connected":
        tab.status = "connected";
        tab.negotiatedProtocol = ev.negotiatedProtocol;
        tab.statusDetail = ev.negotiatedProtocol
          ? `Connected (${ev.negotiatedProtocol})`
          : "Connected";
        item = {
          localId: newId(),
          kind: "connected",
          seq: null,
          direction: "system",
          frameKind: "system",
          text: `Connected to ${ev.url}${ev.negotiatedProtocol ? ` [protocol: ${ev.negotiatedProtocol}]` : ""}`,
          binaryBase64: null,
          binaryHex: null,
          sizeBytes: 0,
          latencyMs: null,
          timestampMs: ev.timestampMs,
        };
        break;
      case "message":
        item = {
          localId: newId(),
          kind: "message",
          seq: ev.seq,
          direction: ev.direction,
          frameKind: ev.kind,
          text: ev.text,
          binaryBase64: ev.binaryBase64,
          binaryHex: ev.binaryHex,
          sizeBytes: ev.sizeBytes,
          latencyMs: null,
          timestampMs: ev.timestampMs,
        };
        break;
      case "pong":
        tab.lastLatencyMs = ev.latencyMs;
        item = {
          localId: newId(),
          kind: "pong",
          seq: null,
          direction: "system",
          frameKind: "system",
          text:
            ev.latencyMs !== null
              ? `Pong received (${ev.latencyMs} ms)`
              : "Pong received",
          binaryBase64: null,
          binaryHex: ev.payloadHex || null,
          sizeBytes: 0,
          latencyMs: ev.latencyMs,
          timestampMs: ev.timestampMs,
        };
        break;
      case "reconnecting":
        tab.status = "reconnecting";
        tab.statusDetail = `Attempt #${ev.attempt} in ${ev.delayMs}ms`;
        item = {
          localId: newId(),
          kind: "reconnecting",
          seq: null,
          direction: "system",
          frameKind: "system",
          text: `${ev.reason} (reconnecting #${ev.attempt} in ${ev.delayMs}ms)`,
          binaryBase64: null,
          binaryHex: null,
          sizeBytes: 0,
          latencyMs: null,
          timestampMs: ev.timestampMs,
        };
        break;
      case "error":
        tab.status = "error";
        tab.statusDetail = ev.message;
        item = {
          localId: newId(),
          kind: "error",
          seq: null,
          direction: "system",
          frameKind: "system",
          text: ev.message,
          binaryBase64: null,
          binaryHex: null,
          sizeBytes: 0,
          latencyMs: null,
          timestampMs: ev.timestampMs,
        };
        break;
      case "closed":
        tab.status = "closed";
        tab.statusDetail = ev.code ? `Closed (${ev.code}): ${ev.reason}` : ev.reason;
        item = {
          localId: newId(),
          kind: "closed",
          seq: null,
          direction: "system",
          frameKind: "system",
          text: ev.code ? `Closed (${ev.code}): ${ev.reason}` : `Closed: ${ev.reason}`,
          binaryBase64: null,
          binaryHex: null,
          sizeBytes: 0,
          latencyMs: null,
          timestampMs: ev.timestampMs,
        };
        break;
    }

    const res = pushBounded(tab.messages, item);
    tab.messages = res.next;
    tab.droppedCount += res.dropped;
  }
}

export const tabsStore = new TabsStore();
