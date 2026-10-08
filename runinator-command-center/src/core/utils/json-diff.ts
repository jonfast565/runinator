import { isJsonRecord } from "../domain/json";
import { jsonValuesEqual } from "./json";
import { appendJsonPointer } from "./json-pointer";

export type JsonDiffKind = "added" | "removed" | "changed";

export interface JsonDiffRow {
  path: string;
  pointer: string;
  kind: JsonDiffKind;
  before: unknown;
  after: unknown;
}

export function diffJson(before: unknown, after: unknown): JsonDiffRow[] {
  const rows: JsonDiffRow[] = [];
  walk("", "", before, after, rows);
  return rows;
}

function walk(path: string, pointer: string, before: unknown, after: unknown, rows: JsonDiffRow[]) {
  if (jsonValuesEqual(before, after)) {
    return;
  }

  if (isJsonRecord(before) && isJsonRecord(after)) {
    for (const key of new Set([...Object.keys(before), ...Object.keys(after)])) {
      walk(
        path ? `${path}.${key}` : key,
        appendJsonPointer(pointer, key),
        before[key],
        after[key],
        rows,
      );
    }

    return;
  }

  if (Array.isArray(before) && Array.isArray(after)) {
    for (let index = 0; index < Math.max(before.length, after.length); index++) {
      walk(
        `${path}[${String(index)}]`,
        appendJsonPointer(pointer, String(index)),
        before[index],
        after[index],
        rows,
      );
    }

    return;
  }

  const kind = before === undefined ? "added" : after === undefined ? "removed" : "changed";
  rows.push({ path, pointer, kind, before, after });
}
