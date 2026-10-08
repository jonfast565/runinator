import { describe, expect, it } from "vitest";
import { reactive } from "vue";
import {
  canonicalJson,
  jsonValuesEqual,
  cloneJson,
  parseObject,
  parseRequiredObject,
} from "../json";

describe("json utils", () => {
  it("parses JSON objects", () => {
    expect(parseRequiredObject('{"a":1}')).toEqual({ a: 1 });
  });

  it("rejects arrays as required objects", () => {
    expect(parseRequiredObject("[]")).toBeNull();
  });

  it("falls back for invalid JSON", () => {
    expect(parseObject("{", { fallback: true })).toEqual({ fallback: true });
  });

  it("clones reactive JSON-compatible values", () => {
    const source = reactive({ definition: { nodes: [{ id: "start" }] } });
    const cloned = cloneJson(source);
    expect(cloned).toEqual({ definition: { nodes: [{ id: "start" }] } });
    expect(cloned).not.toBe(source);
  });
});

describe("canonical JSON comparisons", () => {
  it("normalizes nested object keys and retains array order", () => {
    expect(
      jsonValuesEqual({ z: [{ b: 2, a: 1 }], a: true }, { a: true, z: [{ a: 1, b: 2 }] }),
    ).toBe(true);
    expect(jsonValuesEqual([1, 2], [2, 1])).toBe(false);
    expect(jsonValuesEqual({ x: 1 }, { y: 1 })).toBe(false);
  });

  it("matches JSON serialization of omitted optional fields and array holes", () => {
    expect(canonicalJson({ optional: undefined, present: null })).toBe('{"present":null}');
    expect(jsonValuesEqual({ optional: undefined }, {})).toBe(true);
    expect(jsonValuesEqual([undefined], [null])).toBe(true);
    expect(jsonValuesEqual(null, undefined)).toBe(false);
  });
});
