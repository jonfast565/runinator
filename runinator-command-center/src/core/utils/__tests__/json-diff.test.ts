import { describe, expect, it } from "vitest";
import { diffJson } from "../json-diff";
import { evaluatePointer } from "../json-pointer";

describe("JSON diffs", () => {
  it("ignores key order and omitted optional fields", () => {
    expect(diffJson({ first: 1, second: 2, optional: undefined }, { second: 2, first: 1 })).toEqual(
      [],
    );
  });

  it("reports nested changes, additions, removals, and array order", () => {
    expect(diffJson({ array: [1, 2], removed: true }, { array: [2, 1], added: null })).toEqual([
      { path: "array[0]", pointer: "/array/0", kind: "changed", before: 1, after: 2 },
      { path: "array[1]", pointer: "/array/1", kind: "changed", before: 2, after: 1 },
      { path: "removed", pointer: "/removed", kind: "removed", before: true, after: undefined },
      { path: "added", pointer: "/added", kind: "added", before: undefined, after: null },
    ]);
    expect(diffJson(null, [])[0]).toMatchObject({ path: "", pointer: "", kind: "changed" });
  });

  it("gives ambiguous display paths distinct pointer identities", () => {
    const before = { "a.b": 1, a: { b: 2 }, "slash/~": [1] };
    const after = { "a.b": 3, a: { b: 4 }, "slash/~": [2] };
    const rows = diffJson(before, after);
    expect(rows.map((row) => row.pointer)).toEqual(["/a.b", "/a/b", "/slash~1~0/0"]);
    expect(new Set(rows.map((row) => row.pointer)).size).toBe(rows.length);

    for (const row of rows) {
      expect(evaluatePointer(before, row.pointer).value).toEqual(row.before);
      expect(evaluatePointer(after, row.pointer).value).toEqual(row.after);
    }
  });
});
