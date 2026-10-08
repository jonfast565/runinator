import type { JsonRecord, JsonValue } from "../domain/json";
import { isJsonObject } from "../domain/json";

export function parseObject(text: string, fallback: JsonRecord): JsonRecord {
  try {
    const value: JsonValue = JSON.parse(text || "{}") as JsonValue;
    return isJsonObject(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

export function parseRequiredObject(text: string): JsonRecord | null {
  try {
    const value: JsonValue = JSON.parse(text || "{}") as JsonValue;

    if (isJsonObject(value)) {
      return value;
    }
  } catch {
    // surfaced by caller.
  }

  return null;
}

export function parseRequiredJson(text: string): JsonValue | null {
  try {
    return JSON.parse(text || "null") as JsonValue;
  } catch {
    // surfaced by caller.
  }

  return null;
}

export function cloneJson<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

/** Stable serialization of JSON-compatible editor values, preserving array order. */
export function canonicalJson(value: unknown): string {
  return JSON.stringify(sortJsonKeys(value));
}

export function jsonValuesEqual(left: unknown, right: unknown): boolean {
  return canonicalJson(left) === canonicalJson(right);
}

function sortJsonKeys(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(sortJsonKeys);
  }

  if (value && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value)
        .sort(([left], [right]) => left.localeCompare(right))
        .map(([key, item]) => [key, sortJsonKeys(item)]),
    );
  }

  return value;
}
