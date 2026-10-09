export function formatFileSize(bytes: number): string {
  if (bytes < 1024) {
    return `${String(bytes)} B`;
  }

  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }

  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatDate(value?: string | null): string {
  if (!value) {
    return "-";
  }

  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

export function pretty(value: unknown): string {
  return jsonText(value ?? {}, 2) ?? "{}";
}

function jsonText(value: unknown, space?: number): string | undefined {
  const encoded: unknown = JSON.stringify(value, null, space);
  return typeof encoded === "string" ? encoded : undefined;
}

export function safePretty(value: unknown): string {
  try {
    return pretty(value);
  } catch {
    return "{}";
  }
}

// extract a human-readable message from an unknown thrown value.
export function errorMessage(err: unknown): string {
  if (err instanceof Error) {
    return err.message;
  }

  if (typeof err === "string") {
    return err;
  }

  if (err && typeof err === "object" && "message" in err) {
    const message = err.message;
    return typeof message === "string" ? message : String(message);
  }

  return String(err);
}

// normalize a run/node error for display: unwrap common json envelopes and trim noise.
export function formatErrorMessage(raw: unknown): string {
  if (raw === null || raw === undefined) {
    return "";
  }

  const message = extractErrorText(raw);

  if (typeof raw !== "string" && message) {
    return message.trim();
  }

  let text: string;

  try {
    text = typeof raw === "string" ? raw : (jsonText(raw) ?? errorMessage(raw));
  } catch {
    text = errorMessage(raw);
  }

  text = text.trim();

  if (!text) {
    return "";
  }

  const looksJson =
    (text.startsWith("{") && text.endsWith("}")) || (text.startsWith("[") && text.endsWith("]"));

  if (looksJson) {
    try {
      const parsed: unknown = JSON.parse(text);
      const extracted = extractErrorText(parsed);
      return extracted ? extracted.trim() : pretty(parsed);
    } catch {
      // not valid json after all; fall back to the raw text.
    }
  }

  return text;
}

// pull a human message out of an error envelope like {"error":"...","message":"..."}.
function extractErrorText(value: unknown, seen = new WeakSet()): string {
  if (typeof value === "string") {
    return value;
  }

  if (value && typeof value === "object") {
    if (seen.has(value)) {
      return "";
    }

    seen.add(value);

    for (const key of ["message", "error", "detail", "reason", "description"]) {
      const candidate = (value as Record<string, unknown>)[key];

      if (typeof candidate === "string" && candidate.trim()) {
        return candidate;
      }

      if (!(candidate && typeof candidate === "object")) {
        continue;
      }

      const nested = extractErrorText(candidate, seen);

      if (nested) {
        return nested;
      }
    }
  }

  return "";
}

export function titleLabel(value: string): string {
  return value.replaceAll("_", " ").replace(/\b\w/g, (character) => character.toUpperCase());
}
