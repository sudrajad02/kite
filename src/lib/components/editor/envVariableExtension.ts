import type { Extension } from "@codemirror/state";
import { RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  hoverTooltip,
  tooltips,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import type { ResolvedVarEntry } from "$lib/stores/environment.svelte";

const ENV_VAR_REGEX = /\{\{\s*([^{}\n]+?)\s*\}\}/g;

const resolvedDeco = Decoration.mark({ class: "cm-env-var-resolved" });
const secretDeco = Decoration.mark({ class: "cm-env-var-secret" });
const unresolvedDeco = Decoration.mark({ class: "cm-env-var-unresolved" });

function buildEnvDecorations(
  view: EditorView,
  varMap: Record<string, ResolvedVarEntry>,
): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const { from, to } of view.visibleRanges) {
    const slice = view.state.doc.sliceString(from, to);
    ENV_VAR_REGEX.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = ENV_VAR_REGEX.exec(slice)) !== null) {
      const start = from + match.index;
      const end = start + match[0].length;
      const key = match[1].trim();
      const entry = varMap[key];
      const deco = !entry
        ? unresolvedDeco
        : entry.isSecret
          ? secretDeco
          : resolvedDeco;
      builder.add(start, end, deco);
    }
  }
  return builder.finish();
}

export function createEnvVariableExtension(
  getVarMap: () => Record<string, ResolvedVarEntry>,
  getEnvLabel: () => string | null,
): Extension {
  const plugin = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = buildEnvDecorations(view, getVarMap());
      }
      update(update: ViewUpdate) {
        if (update.docChanged || update.viewportChanged || update.transactions.length > 0) {
          this.decorations = buildEnvDecorations(update.view, getVarMap());
        }
      }
    },
    {
      decorations: (v) => v.decorations,
    },
  );

  const tooltip = hoverTooltip((view, pos) => {
    const line = view.state.doc.lineAt(pos);
    const offset = pos - line.from;
    ENV_VAR_REGEX.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = ENV_VAR_REGEX.exec(line.text)) !== null) {
      const start = match.index;
      const end = start + match[0].length;
      if (offset >= start && offset <= end) {
        const key = match[1].trim();
        const entry = getVarMap()[key];
        const envLabel = getEnvLabel();
        return {
          pos: line.from + start,
          end: line.from + end,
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

  return [
    tooltips({ parent: document.body }),
    plugin,
    tooltip,
  ];
}
