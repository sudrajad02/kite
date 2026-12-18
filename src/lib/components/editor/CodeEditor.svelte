<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { Compartment, EditorState, type Extension } from "@codemirror/state";
  import {
    drawSelection,
    EditorView,
    highlightActiveLine,
    highlightActiveLineGutter,
    keymap,
    lineNumbers,
    placeholder as cmPlaceholder,
  } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
  import {
    bracketMatching,
    foldGutter,
    HighlightStyle,
    syntaxHighlighting,
  } from "@codemirror/language";
  import { tags } from "@lezer/highlight";
  import { searchKeymap, highlightSelectionMatches } from "@codemirror/search";
  import { json } from "@codemirror/lang-json";
  import { xml } from "@codemirror/lang-xml";
  import { html } from "@codemirror/lang-html";
  import { javascript } from "@codemirror/lang-javascript";
  import { oneDark } from "@codemirror/theme-one-dark";
  import { environmentStore } from "$lib/stores/environment.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { createEnvVariableExtension } from "./envVariableExtension";

  type Lang = "json" | "xml" | "html" | "javascript" | "text";

  interface Props {
    value: string;
    language?: Lang;
    readOnly?: boolean;
    wordWrap?: boolean;
    bare?: boolean;
    placeholder?: string;
    onchange?: (next: string) => void;
  }

  let {
    value = $bindable(""),
    language = "text",
    readOnly = false,
    wordWrap = true,
    bare = false,
    placeholder = "",
    onchange,
  }: Props = $props();

  let containerEl = $state<HTMLDivElement | null>(null);
  let view: EditorView | null = null;
  let internalUpdate = false;

  const langCompartment = new Compartment();
  const themeCompartment = new Compartment();
  const fontCompartment = new Compartment();
  const readOnlyCompartment = new Compartment();
  const wrapCompartment = new Compartment();
  const placeholderCompartment = new Compartment();
  const envVarCompartment = new Compartment();

  function getFontExtension(sizePx: number): Extension {
    const gutterSize = Math.max(10, sizePx - 2);
    return EditorView.theme({
      "&": {
        fontSize: `${sizePx}px`,
      },
      ".cm-lineNumbers .cm-gutterElement": {
        fontSize: `${gutterSize}px`,
      },
    });
  }

  function getLangExtension(lang: Lang): Extension {
    switch (lang) {
      case "json":
        return json();
      case "xml":
        return xml();
      case "html":
        return html();
      case "javascript":
        return javascript();
      default:
        return [];
    }
  }

  const baseLayoutTheme = EditorView.theme({
    "&": {
      backgroundColor: "var(--bg-surface)",
      height: "100%",
      flex: "1 1 0%",
      minHeight: "0",
    },
    "&.cm-focused": {
      outline: "none",
    },
    ".cm-scroller": {
      fontFamily: "var(--font-mono)",
      lineHeight: "1.55",
      overflow: "auto",
    },
    ".cm-content": {
      padding: "8px 0",
      minHeight: "100%",
    },
    ".cm-line": {
      position: "relative",
      padding: "0 2px 0 6px",
    },
    ".cm-placeholder": {
      display: "block",
      position: "absolute",
      top: "0",
      left: "6px",
      maxWidth: "calc(100% - 8px)",
      margin: "0",
      color: "var(--text-muted)",
      opacity: "0.7",
      pointerEvents: "none",
      userSelect: "none",
    },
    ".cm-gutters": {
      backgroundColor: "var(--bg-surface)",
      color: "var(--text-muted)",
      borderRight: "1px solid var(--border-subtle)",
      paddingRight: "2px",
      minHeight: "100%",
    },
    ".cm-lineNumbers .cm-gutterElement": {
      minWidth: "34px",
      paddingLeft: "8px",
      paddingRight: "6px",
    },
    ".cm-activeLineGutter": {
      backgroundColor: "var(--bg-hover)",
    },
  });

  const lightTheme = EditorView.theme({
    "&": {
      color: "var(--text-primary)",
    },
    ".cm-cursor, .cm-dropCursor": {
      borderLeftColor: "var(--text-primary)",
    },
    ".cm-activeLineGutter": {
      color: "var(--text-secondary)",
    },
    ".cm-activeLine": {
      backgroundColor: "rgba(2, 132, 199, 0.05)",
    },
  });

  const lightHighlightStyle = HighlightStyle.define([
    {
      tag: [tags.propertyName, tags.definition(tags.propertyName), tags.attributeName],
      color: "#0550ae",
    },
    {
      tag: [tags.string, tags.attributeValue, tags.deleted],
      color: "#b42318",
    },
    {
      tag: [tags.number, tags.integer, tags.float, tags.literal, tags.inserted],
      color: "#0f766e",
    },
    {
      tag: [tags.bool, tags.atom, tags.null, tags.keyword],
      color: "#7c3aed",
    },
    {
      tag: [tags.regexp, tags.escape, tags.special(tags.string)],
      color: "#c2410c",
    },
    {
      tag: [tags.function(tags.variableName), tags.labelName],
      color: "#6d28d9",
    },
    {
      tag: [tags.definition(tags.variableName)],
      color: "#0369a1",
    },
    {
      tag: [tags.local(tags.variableName), tags.special(tags.variableName), tags.macroName],
      color: "#1d4ed8",
    },
    {
      tag: [tags.typeName, tags.className, tags.namespace, tags.tagName],
      color: "#0f766e",
    },
    {
      tag: [tags.punctuation, tags.separator, tags.bracket],
      color: "#64748b",
    },
    {
      tag: [tags.operator],
      color: "#475569",
    },
    {
      tag: [tags.comment, tags.meta],
      color: "#64748b",
      fontStyle: "italic",
    },
    {
      tag: tags.link,
      textDecoration: "underline",
      color: "#0369a1",
    },
    {
      tag: tags.heading,
      fontWeight: "bold",
      color: "#0550ae",
    },
    { tag: tags.emphasis, fontStyle: "italic" },
    { tag: tags.strong, fontWeight: "bold" },
    { tag: tags.strikethrough, textDecoration: "line-through" },
    { tag: tags.invalid, color: "#dc2626" },
  ]);

  function getThemeExtension(isDark: boolean): Extension {
    return isDark
      ? [oneDark, baseLayoutTheme]
      : [syntaxHighlighting(lightHighlightStyle), baseLayoutTheme, lightTheme];
  }

  onMount(() => {
    if (!containerEl) return;

    const state = EditorState.create({
      doc: value,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightActiveLine(),
        drawSelection(),
        history(),
        foldGutter(),
        bracketMatching(),
        highlightSelectionMatches(),
        keymap.of([
          ...defaultKeymap.filter((b) => b.key !== "Mod-Enter"),
          ...historyKeymap,
          ...searchKeymap,
        ]),
        langCompartment.of(getLangExtension(language)),
        themeCompartment.of(getThemeExtension(settingsStore.resolvedTheme === "dark")),
        fontCompartment.of(getFontExtension(settingsStore.fontSize)),
        readOnlyCompartment.of([
          EditorState.readOnly.of(readOnly),
          EditorView.editable.of(!readOnly),
        ]),
        wrapCompartment.of(wordWrap ? EditorView.lineWrapping : []),
        placeholderCompartment.of(placeholder ? cmPlaceholder(placeholder) : []),
        envVarCompartment.of(
          createEnvVariableExtension(
            () => environmentStore.variableMap,
            () => environmentStore.activeEnv?.name ?? null,
          ),
        ),
        EditorView.updateListener.of((update) => {
          if (update.docChanged && !internalUpdate) {
            const next = update.state.doc.toString();
            value = next;
            onchange?.(next);
          }
        }),
      ],
    });

    view = new EditorView({
      state,
      parent: containerEl,
    });
  });

  $effect(() => {
    const nextVal = value;
    if (!view) return;
    const current = view.state.doc.toString();
    if (nextVal !== current) {
      internalUpdate = true;
      view.dispatch({
        changes: { from: 0, to: current.length, insert: nextVal },
      });
      internalUpdate = false;
    }
  });

  $effect(() => {
    if (!view) return;
    view.dispatch({
      effects: langCompartment.reconfigure(getLangExtension(language)),
    });
  });

  $effect(() => {
    const isDark = settingsStore.resolvedTheme === "dark";
    if (!view) return;
    view.dispatch({
      effects: themeCompartment.reconfigure(getThemeExtension(isDark)),
    });
  });

  $effect(() => {
    const size = settingsStore.fontSize;
    if (!view) return;
    view.dispatch({
      effects: fontCompartment.reconfigure(getFontExtension(size)),
    });
  });

  $effect(() => {
    if (!view) return;
    view.dispatch({
      effects: readOnlyCompartment.reconfigure([
        EditorState.readOnly.of(readOnly),
        EditorView.editable.of(!readOnly),
      ]),
    });
  });

  $effect(() => {
    if (!view) return;
    view.dispatch({
      effects: wrapCompartment.reconfigure(wordWrap ? EditorView.lineWrapping : []),
    });
  });

  $effect(() => {
    const _vars = environmentStore.variableMap;
    const _slug = environmentStore.activeSlug;
    if (!view) return;
    void _vars;
    void _slug;
    view.dispatch({
      effects: envVarCompartment.reconfigure(
        createEnvVariableExtension(
          () => environmentStore.variableMap,
          () => environmentStore.activeEnv?.name ?? null,
        ),
      ),
    });
  });

  onDestroy(() => {
    view?.destroy();
    view = null;
  });
</script>

<div
  bind:this={containerEl}
  class="flex h-full min-h-0 w-full flex-1 flex-col overflow-hidden bg-[var(--bg-surface)] {bare
    ? ''
    : 'rounded-md border border-[var(--border-subtle)]'}"
></div>
