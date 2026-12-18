export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || Number.isNaN(bytes)) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function formatDuration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || Number.isNaN(ms)) return "—";
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(2)} s`;
}

export function formatTime(timestampMs: number): string {
  const d = new Date(timestampMs);
  return d.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

export function formatRelativeTime(timestampMs: number): string {
  const diff = Date.now() - timestampMs;
  if (diff < 60_000) return "just now";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m ago`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h ago`;
  return new Date(timestampMs).toLocaleDateString();
}

export function slugifyFilename(name: string): string {
  return (
    name
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "") || "request"
  );
}

export function tryPrettyJson(text: string): { formatted: string; valid: boolean } {
  try {
    const parsed = JSON.parse(text);
    return { formatted: JSON.stringify(parsed, null, 2), valid: true };
  } catch {
    return { formatted: text, valid: false };
  }
}

export function detectCodeLanguage(
  contentType: string | null | undefined,
  body: string,
): "json" | "xml" | "html" | "javascript" | "text" {
  const ct = (contentType ?? "").toLowerCase();
  if (ct.includes("json")) return "json";
  if (ct.includes("html")) return "html";
  if (ct.includes("xml") || ct.includes("svg")) return "xml";
  if (ct.includes("javascript") || ct.includes("ecmascript")) return "javascript";

  const trimmed = body.trimStart();
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
    try {
      JSON.parse(body);
      return "json";
    } catch {
      // fall through
    }
  }
  if (trimmed.startsWith("<!DOCTYPE html") || trimmed.startsWith("<html")) return "html";
  if (trimmed.startsWith("<")) return "xml";
  return "text";
}

export function methodBadgeColor(method: string | null | undefined): string {
  const m = (method ?? "").toUpperCase();
  switch (m) {
    case "GET":
      return "text-emerald-600 dark:text-emerald-400";
    case "POST":
      return "text-amber-600 dark:text-amber-400";
    case "PUT":
      return "text-sky-600 dark:text-sky-400";
    case "PATCH":
      return "text-violet-600 dark:text-violet-400";
    case "DELETE":
      return "text-rose-600 dark:text-rose-400";
    case "HEAD":
    case "OPTIONS":
      return "text-slate-600 dark:text-slate-400";
    case "SSE":
      return "text-cyan-600 dark:text-cyan-400";
    case "WS":
      return "text-purple-600 dark:text-purple-400";
    default:
      return "text-indigo-600 dark:text-indigo-400";
  }
}

export function statusColorClass(status: number): string {
  if (status >= 200 && status < 300) return "bg-[var(--success-soft)] text-[var(--success)]";
  if (status >= 300 && status < 400) return "bg-[var(--accent-soft)] text-[var(--accent)]";
  if (status >= 400 && status < 500) return "bg-[var(--warning-soft)] text-[var(--warning)]";
  return "bg-[var(--danger-soft)] text-[var(--danger)]";
}

export function newId(): string {
  return crypto.randomUUID();
}

export function deriveTabDisplayTitle(
  title: string,
  relPath: string | null,
  url: string,
): string {
  if (relPath || !title.startsWith("Untitled ")) {
    return title;
  }
  const trimmed = url.trim();
  if (!trimmed) return title;
  const cleaned = trimmed.replace(/^https?:\/\//i, "").replace(/^wss?:\/\//i, "");
  return cleaned || title;
}
