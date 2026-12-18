<script lang="ts">
  import { onMount } from "svelte";
  import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
  import { EditorState, Prec, RangeSetBuilder } from "@codemirror/state";
  import {
    Decoration,
    type DecorationSet,
    EditorView,
    hoverTooltip,
    keymap,
    placeholder as cmPlaceholder,
    tooltips,
    ViewPlugin,
    type ViewUpdate,
    WidgetType,
  } from "@codemirror/view";
  import { Lock } from "lucide-svelte";
  import { environmentStore } from "$lib/stores/environment.svelte";

  interface Props {
    value?: string;
    placeholder?: string;
    class?: string;
    paddingClass?: string;
    bordered?: boolean;
    focusBgClass?: string;
    dataKvId?: string;
    dataKvCol?: string;
    oninput?: () => void;
    onpaste?: (e: ClipboardEvent) => void;
    onkeydown?: (e: KeyboardEvent) => void;
  }

  let {
    value = $bindable<string>(""),
    placeholder = "",
    class: wrapperClass = "",
    paddingClass = "px-3",
    bordered = false,
    focusBgClass = "",
    dataKvId,
    dataKvCol,
    oninput,
    onpaste,
    onkeydown,
  }: Props = $props();

  const ENV_VAR_RE = /\{\{\s*([^{}\n]+?)\s*\}\}/g;

  type VarKind = "resolved" | "secret" | "unresolved";

  interface SuggestionItem {
    key: string;
    value: string;
    isSecret: boolean;
  }

  interface SuggestionContext {
    from: number;
    to: number;
    query: string;
    explicit: boolean;
  }

  class EnvChipWidget extends WidgetType {
    readonly key: string;
    readonly kind: VarKind;
    readonly from: number;
    readonly to: number;

    constructor(key: string, kind: VarKind, from: number, to: number) {
      super();
      this.key = key;
      this.kind = kind;
      this.from = from;
      this.to = to;
    }

    eq(other: EnvChipWidget): boolean {
      return (
        other.key === this.key &&
        other.kind === this.kind &&
        other.from === this.from &&
        other.to === this.to
      );
    }

    toDOM(view: EditorView): HTMLElement {
      const span = document.createElement("span");
      span.className = `env-chip env-chip-${this.kind}`;
      span.textContent = this.key;
      span.addEventListener("mousedown", (e) => {
        e.preventDefault();
        view.focus();
        const innerPos = Math.min(this.to - 2, this.from + 2 + this.key.length);
        view.dispatch({
          selection: { anchor: Math.max(this.from + 2, innerPos) },
        });
      });
      return span;
    }

    ignoreEvent(event: Event): boolean {
      return event.type === "mousedown";
    }
  }

  function isSelectionInsideToken(view: EditorView, start: number, end: number): boolean {
    if (!view.hasFocus) return false;
    for (const range of view.state.selection.ranges) {
      if (range.empty) {
        if (range.from > start && range.from < end) return true;
      } else {
        if (range.from < end && range.to > start) return true;
      }
    }
    return false;
  }

  function buildChipDecorations(view: EditorView): DecorationSet {
    const builder = new RangeSetBuilder<Decoration>();
    const varMap = environmentStore.variableMap;
    const docText = view.state.doc.toString();
    ENV_VAR_RE.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = ENV_VAR_RE.exec(docText)) !== null) {
      const start = match.index;
      const end = start + match[0].length;
      const key = match[1].trim();
      const entry = varMap[key];
      const kind: VarKind = !entry ? "unresolved" : entry.isSecret ? "secret" : "resolved";

      if (isSelectionInsideToken(view, start, end)) {
        builder.add(start, end, Decoration.mark({ class: `env-token env-token-${kind}` }));
      } else {
        builder.add(
          start,
          end,
          Decoration.replace({
            widget: new EnvChipWidget(key, kind, start, end),
          }),
        );
      }
    }
    return builder.finish();
  }

  let wrapperEl = $state<HTMLDivElement | null>(null);
  let editorHostEl = $state<HTMLDivElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);
  let view = $state<EditorView | null>(null);
  let syncingFromExternal = false;

  // Autocomplete suggestion popup state
  let suggestionOpen = $state<boolean>(false);
  let suggestionCtx = $state<SuggestionContext | null>(null);
  let selectedIndex = $state<number>(0);
  let popupLeft = $state<number>(0);
  let popupTop = $state<number>(0);
  let popupAbove = $state<boolean>(false);

  const horizontalPadPx = $derived(paddingClass === "px-2.5" ? "10px" : "12px");

  let allVariables = $derived.by<SuggestionItem[]>(() => {
    const map = environmentStore.variableMap;
    return Object.entries(map).map(([key, entry]) => ({
      key,
      value: entry.value,
      isSecret: entry.isSecret,
    }));
  });

  let filteredSuggestions = $derived.by<SuggestionItem[]>(() => {
    if (!suggestionOpen || !suggestionCtx) return [];
    const q = suggestionCtx.query.trim().toLowerCase();
    if (!q) return allVariables;
    const startsWith: SuggestionItem[] = [];
    const contains: SuggestionItem[] = [];
    for (const item of allVariables) {
      const lower = item.key.toLowerCase();
      if (lower.startsWith(q)) {
        startsWith.push(item);
      } else if (lower.includes(q)) {
        contains.push(item);
      }
    }
    return [...startsWith, ...contains];
  });

  $effect(() => {
    if (selectedIndex >= filteredSuggestions.length) {
      selectedIndex = 0;
    }
  });

  // Scroll highlighted option into view when navigating with arrow keys
  $effect(() => {
    if (!suggestionOpen || !listEl) return;
    const idx = selectedIndex;
    const opt = listEl.querySelector<HTMLElement>(`[data-opt-idx="${idx}"]`);
    opt?.scrollIntoView({ block: "nearest" });
  });

  function detectSuggestionContext(v: EditorView, explicit: boolean): SuggestionContext | null {
    const sel = v.state.selection.main;
    if (!sel.empty) return null;

    const pos = sel.head;
    const doc = v.state.doc.toString();
    const before = doc.slice(0, pos);
    const after = doc.slice(pos);

    // 1. Check for `{{` followed by partial variable name before cursor
    const braceMatch = before.match(/\{\{\s*([^{}\n]*)$/);
    if (braceMatch) {
      const from = pos - braceMatch[0].length;
      const closingMatch = after.match(/^\s*\}\}/);
      const to = pos + (closingMatch ? closingMatch[0].length : 0);
      return {
        from,
        to,
        query: braceMatch[1],
        explicit,
      };
    }

    // 2. If explicitly triggered (Ctrl+Space) or already open in explicit mode, match partial identifier
    if (explicit) {
      const wordMatch = before.match(/([A-Za-z0-9_.-]*)$/);
      const query = wordMatch ? wordMatch[1] : "";
      const from = pos - query.length;
      return {
        from,
        to: pos,
        query,
        explicit: true,
      };
    }

    return null;
  }

  function applyPopupCoords(anchorLeft: number) {
    if (!wrapperEl) return;
    const rect = wrapperEl.getBoundingClientRect();
    const popupWidth = 264;
    const estHeight = 200;
    popupLeft = Math.max(8, Math.min(anchorLeft, window.innerWidth - popupWidth - 8));
    if (rect.bottom + estHeight + 8 > window.innerHeight && rect.top > estHeight + 8) {
      popupTop = rect.top - 6;
      popupAbove = true;
    } else {
      popupTop = rect.bottom + 6;
      popupAbove = false;
    }
  }

  function updatePopupPosition(v: EditorView, anchorPos: number) {
    const coords = v.coordsAtPos(Math.min(anchorPos, v.state.doc.length));
    if (!coords) {
      requestAnimationFrame(() => {
        const retry = v.coordsAtPos(Math.min(anchorPos, v.state.doc.length));
        if (retry) {
          applyPopupCoords(retry.left);
        } else if (wrapperEl) {
          applyPopupCoords(wrapperEl.getBoundingClientRect().left);
        }
      });
      return;
    }
    applyPopupCoords(coords.left);
  }

  function openOrUpdateSuggestions(v: EditorView, explicit: boolean) {
    const ctx = detectSuggestionContext(v, explicit);
    if (!ctx) {
      suggestionOpen = false;
      suggestionCtx = null;
      return;
    }
    suggestionCtx = ctx;
    suggestionOpen = true;
    selectedIndex = 0;
    updatePopupPosition(v, ctx.from);
  }

  function closeSuggestions() {
    suggestionOpen = false;
    suggestionCtx = null;
  }

  function applySuggestion(item: SuggestionItem) {
    if (!view || !suggestionCtx) return;
    const insert = `{{${item.key}}}`;
    const { from, to } = suggestionCtx;
    closeSuggestions();
    view.focus();
    view.dispatch({
      changes: { from, to, insert },
      selection: { anchor: from + insert.length },
    });
  }

  function focusToEnd() {
    if (!view) return;
    view.focus();
    const len = view.state.doc.length;
    view.dispatch({ selection: { anchor: len } });
  }

  onMount(() => {
    if (!editorHostEl) return;

    const singleLineFilter = EditorState.transactionFilter.of((tr) => {
      if (!tr.docChanged) return tr;
      if (tr.newDoc.lines <= 1) return tr;
      const flattened = tr.newDoc.toString().replace(/\r?\n/g, " ");
      return [
        tr,
        {
          changes: { from: 0, to: tr.newDoc.length, insert: flattened },
          selection: { anchor: Math.min(tr.newSelection.main.head, flattened.length) },
        },
      ];
    });

    const chipPlugin = ViewPlugin.fromClass(
      class {
        decorations: DecorationSet;
        constructor(v: EditorView) {
          this.decorations = buildChipDecorations(v);
        }
        update(update: ViewUpdate) {
          if (
            update.docChanged ||
            update.selectionSet ||
            update.focusChanged ||
            update.transactions.length > 0
          ) {
            this.decorations = buildChipDecorations(update.view);
          }
        }
      },
      {
        decorations: (v) => v.decorations,
      },
    );

    const varHover = hoverTooltip((v, pos) => {
      if (suggestionOpen) return null;
      const text = v.state.doc.toString();
      ENV_VAR_RE.lastIndex = 0;
      let match: RegExpExecArray | null;
      while ((match = ENV_VAR_RE.exec(text)) !== null) {
        const start = match.index;
        const end = start + match[0].length;
        if (pos >= start && pos <= end) {
          const key = match[1].trim();
          const entry = environmentStore.variableMap[key];
          const envLabel = environmentStore.activeEnv?.name ?? null;
          return {
            pos: start,
            end,
            above: true,
            create() {
              const dom = document.createElement("div");
              dom.className = "cm-env-tooltip";

              const header = document.createElement("div");
              header.className = "cm-env-tooltip-header";
              const nameEl = document.createElement("span");
              nameEl.className = "cm-env-tooltip-name";
              nameEl.textContent = `{{${key}}}`;
              header.appendChild(nameEl);

              if (envLabel) {
                const badge = document.createElement("span");
                badge.className = "cm-env-tooltip-badge";
                badge.textContent = envLabel;
                header.appendChild(badge);
              }
              dom.appendChild(header);

              const body = document.createElement("div");
              body.className = "cm-env-tooltip-value";
              if (!entry) {
                body.classList.add("is-missing");
                body.textContent = envLabel
                  ? `Not defined in "${envLabel}"`
                  : "No active environment selected";
              } else if (entry.isSecret) {
                body.classList.add("is-secret");
                body.textContent = entry.value ? "•••••••• (secret)" : "(empty secret)";
              } else {
                body.textContent = entry.value || "(empty string)";
              }
              dom.appendChild(body);

              return { dom };
            },
          };
        }
      }
      return null;
    });

    // Highest-precedence keymap so ArrowUp/ArrowDown/Enter/Tab/Escape/Ctrl+Space
    // intercept BEFORE CodeMirror's default cursor movement or newline commands
    const suggestionKeymap = Prec.highest(
      keymap.of([
        {
          key: "Ctrl-Space",
          run: (v) => {
            openOrUpdateSuggestions(v, true);
            return true;
          },
        },
        {
          key: "ArrowDown",
          run: () => {
            if (!suggestionOpen || filteredSuggestions.length === 0) return false;
            selectedIndex = (selectedIndex + 1) % filteredSuggestions.length;
            return true;
          },
        },
        {
          key: "ArrowUp",
          run: () => {
            if (!suggestionOpen || filteredSuggestions.length === 0) return false;
            selectedIndex =
              (selectedIndex - 1 + filteredSuggestions.length) % filteredSuggestions.length;
            return true;
          },
        },
        {
          key: "Tab",
          run: () => {
            if (!suggestionOpen || filteredSuggestions.length === 0) return false;
            const chosen = filteredSuggestions[selectedIndex] ?? filteredSuggestions[0];
            if (chosen) applySuggestion(chosen);
            return true;
          },
        },
        {
          key: "Escape",
          run: () => {
            if (!suggestionOpen) return false;
            closeSuggestions();
            return true;
          },
        },
        {
          key: "Enter",
          run: () => {
            if (!suggestionOpen || filteredSuggestions.length === 0) return false;
            const chosen = filteredSuggestions[selectedIndex] ?? filteredSuggestions[0];
            if (chosen) applySuggestion(chosen);
            return true;
          },
        },
      ]),
    );

    const preventNewlineKeymap = keymap.of([
      {
        key: "Enter",
        run: () => true,
      },
    ]);

    const domHandlers = EditorView.domEventHandlers({
      paste(event) {
        onpaste?.(event);
        return event.defaultPrevented;
      },
      keydown(event) {
        onkeydown?.(event);
        return event.defaultPrevented;
      },
      blur() {
        closeSuggestions();
        return false;
      },
    });

    const theme = EditorView.theme({
      "&": {
        height: "100%",
        width: "100%",
        backgroundColor: "transparent",
        fontSize: "12px",
        fontFamily: "var(--font-mono)",
      },
      "&.cm-focused": {
        outline: "none",
      },
      ".cm-scroller": {
        height: "100%",
        overflowX: "auto",
        overflowY: "hidden",
        scrollbarWidth: "none",
        display: "flex",
        alignItems: "center",
        fontFamily: "var(--font-mono)",
        lineHeight: "1.4",
      },
      ".cm-scroller::-webkit-scrollbar": {
        display: "none",
      },
      ".cm-content": {
        minHeight: "auto",
        padding: `0 ${horizontalPadPx}`,
        caretColor: "var(--text-primary)",
        color: "var(--text-primary)",
        minWidth: "100%",
      },
      ".cm-line": {
        padding: "0",
      },
      ".cm-placeholder": {
        color: "var(--text-muted)",
        opacity: "0.75",
      },
      ".cm-cursor, .cm-dropCursor": {
        borderLeftColor: "var(--text-primary)",
      },
      ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": {
        backgroundColor: "color-mix(in srgb, var(--accent) 28%, transparent)",
      },
    });

    const state = EditorState.create({
      doc: value,
      extensions: [
        history(),
        suggestionKeymap,
        domHandlers,
        preventNewlineKeymap,
        keymap.of([...defaultKeymap, ...historyKeymap]),
        singleLineFilter,
        tooltips({ parent: document.body }),
        chipPlugin,
        varHover,
        theme,
        ...(placeholder ? [cmPlaceholder(placeholder)] : []),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !syncingFromExternal) {
            const next = update.state.doc.toString();
            if (next !== value) {
              value = next;
              oninput?.();
            }
          }

          if (update.focusChanged && !update.view.hasFocus) {
            closeSuggestions();
            return;
          }

          if (
            (update.docChanged || update.selectionSet) &&
            update.view.hasFocus &&
            !syncingFromExternal
          ) {
            const keepExplicit = Boolean(suggestionOpen && suggestionCtx?.explicit);
            const ctx = detectSuggestionContext(update.view, keepExplicit);
            if (ctx) {
              suggestionCtx = ctx;
              suggestionOpen = true;
              updatePopupPosition(update.view, ctx.from);
            } else if (suggestionOpen) {
              closeSuggestions();
            }
          }
        }),
      ],
    });

    const editorView = new EditorView({
      state,
      parent: editorHostEl,
    });
    view = editorView;

    const handleFocusEnd = () => focusToEnd();
    wrapperEl?.addEventListener("kite:focus-end", handleFocusEnd);

    return () => {
      wrapperEl?.removeEventListener("kite:focus-end", handleFocusEnd);
      editorView.destroy();
      view = null;
    };
  });

  // Sync external value changes (e.g. switching tabs, cURL paste) into CodeMirror
  $effect(() => {
    const nextVal = value;
    if (!view) return;
    const current = view.state.doc.toString();
    if (nextVal !== current) {
      syncingFromExternal = true;
      view.dispatch({
        changes: { from: 0, to: current.length, insert: nextVal },
      });
      syncingFromExternal = false;
    }
  });

  // Re-evaluate chip colors/states whenever the active environment or its variables change
  $effect(() => {
    void environmentStore.variableMap;
    void environmentStore.activeSlug;
    if (view) {
      view.dispatch({});
    }
  });
</script>

<div
  bind:this={wrapperEl}
  data-kv-id={dataKvId}
  data-kv-col={dataKvCol}
  class="env-var-input relative flex min-w-0 items-center overflow-hidden {bordered
    ? 'rounded-[6px] border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] transition-colors focus-within:border-[var(--accent)]'
    : ''} {focusBgClass} {wrapperClass}"
>
  <div bind:this={editorHostEl} class="h-full w-full min-w-0"></div>
</div>

{#if suggestionOpen}
  <div
    role="listbox"
    aria-label="Environment variable suggestions"
    style="left: {popupLeft}px; top: {popupTop}px; {popupAbove ? 'transform: translateY(-100%);' : ''}"
    class="fixed z-50 w-[264px] overflow-hidden rounded-lg border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[var(--shadow-modal)]"
  >
    <div class="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/60 px-2.5 py-1 text-[10px] font-medium text-[var(--text-muted)]">
      <span class="uppercase tracking-wider">Env Variables</span>
      {#if environmentStore.activeEnv}
        <span class="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] ring-1 ring-[var(--border-subtle)]">
          {environmentStore.activeEnv.name}
        </span>
      {:else}
        <span class="text-[var(--warning)]">No active env</span>
      {/if}
    </div>

    {#if filteredSuggestions.length === 0}
      <div class="px-2.5 py-2 text-[11px] text-[var(--text-muted)]">
        {#if !environmentStore.activeEnv}
          Select or create an environment first.
        {:else if allVariables.length === 0}
          No variables in "{environmentStore.activeEnv.name}".
        {:else}
          No match for "{suggestionCtx?.query}".
        {/if}
      </div>
    {:else}
      <div bind:this={listEl} class="max-h-48 overflow-y-auto p-1">
        {#each filteredSuggestions as item, idx (item.key)}
          <button
            type="button"
            role="option"
            data-opt-idx={idx}
            aria-selected={idx === selectedIndex}
            onmousedown={(e) => {
              e.preventDefault();
              applySuggestion(item);
            }}
            onmouseenter={() => (selectedIndex = idx)}
            class="flex w-full items-center justify-between gap-2 rounded-md px-2 py-1 text-left transition-colors {idx === selectedIndex
              ? 'bg-[var(--accent-soft)] text-[var(--text-primary)]'
              : 'hover:bg-[var(--bg-hover)]'}"
          >
            <span class="flex min-w-0 items-center gap-1.5 font-mono-code text-[11.5px] font-medium {item.isSecret
              ? 'text-[var(--purple)]'
              : 'text-[var(--accent)]'}">
              {#if item.isSecret}
                <Lock size={10} class="shrink-0" />
              {/if}
              <span class="truncate">{item.key}</span>
            </span>
            <span class="max-w-[128px] truncate font-mono-code text-[10.5px] text-[var(--text-muted)]">
              {item.isSecret ? "••••••••" : item.value || "(empty)"}
            </span>
          </button>
        {/each}
      </div>
    {/if}

    <div class="flex items-center justify-between border-t border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/40 px-2.5 py-1 text-[10px] text-[var(--text-muted)]">
      <span>↑↓ pilih · Enter/Tab</span>
      <span>Esc tutup</span>
    </div>
  </div>
{/if}
