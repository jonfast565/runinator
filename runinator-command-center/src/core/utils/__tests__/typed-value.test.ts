import { describe, expect, it } from "vitest";
import type { RuninatorType } from "../../domain/models";
import {
  buildInputSkeleton,
  validateJsonValueType as validateInput,
} from "../../workflow/editor-defaults";
import {
  defaultValueForType,
  describeType,
  matchesType,
  selectedUnionVariantIndex,
  validateJsonValueType,
} from "../typed-value";

const record: RuninatorType = {
  type: "struct",
  fields: { count: { ty: { type: "integer" }, required: true } },
};

describe("shared typed values", () => {
  it("distinguishes incomplete editor shapes from validated values", () => {
    const array: RuninatorType = { type: "array", items: record };
    expect(matchesType([{ count: "wrong" }], array)).toBe(false);
    expect(matchesType([{ count: "wrong" }], array, { depth: "shallow" })).toBe(true);
    expect(validateJsonValueType([{ count: "wrong" }], array, "Input")).toBe(
      "Input[0].count must be an integer",
    );
    expect(validateJsonValueType({}, record, "Input")).toBe("Input.count is required");
    expect(validateJsonValueType({ count: 1, extra: true }, record, "Input")).toBe(
      "Input.extra is not allowed",
    );
    expect(selectedUnionVariantIndex({}, [{ type: "string" }, record])).toBe(1);
  });

  it("uses the same descriptor shape for matching and workflow input validation", () => {
    const file: RuninatorType = { type: "file" };
    const partial = { id: "file-1", path: "output.txt" };
    const complete = {
      ...partial,
      name: "output.txt",
      mime_type: "text/plain",
      size_bytes: 1,
      sha256: "a".repeat(64),
    };
    expect(matchesType(partial, file)).toBe(false);
    expect(validateInput(partial, file, "File")).toBe("File must be a file descriptor");
    expect(matchesType(complete, file)).toBe(true);
    expect(validateInput(complete, file, "File")).toBe("");
    expect(matchesType({ ...complete, size_bytes: -1 }, file)).toBe(false);
  });

  it("accepts expressions during editing while literal matching stays strict", () => {
    const expression = { $ref: { params: ["count"] } };
    expect(validateJsonValueType(expression, { type: "integer" }, "Count")).toBe("");
    expect(matchesType(expression, { type: "integer" })).toBe(false);
    expect(
      validateJsonValueType(4, { type: "range", base: { type: "integer" }, min: 5 }, "Count"),
    ).toBe("Count must be at least 5");
  });

  it("keeps skeleton population and compact display choices explicit", () => {
    expect(defaultValueForType(record)).toEqual({});
    expect(buildInputSkeleton(record)).toEqual({ count: 0 });
    expect(describeType(record)).toBe("{ count: integer }");
    expect(describeType(record, 0, { maxStructFields: 0 })).toBe("struct");
    const array: RuninatorType = { type: "array", items: { type: "string" } };
    expect(describeType(array)).toBe("string[]");
    expect(describeType(array, 0, { arrayStyle: "generic" })).toBe("array<string>");
  });
});

it("matches object-valued enum choices independently of insertion order", () => {
  const ty: RuninatorType = { type: "enum", values: [{ first: 1, nested: { a: true, b: false } }] };
  const reordered = { nested: { b: false, a: true }, first: 1 };
  expect(matchesType(reordered, ty)).toBe(true);
  expect(validateJsonValueType(reordered, ty, "Choice")).toBe("");
  expect(matchesType({ ...reordered, first: 2 }, ty)).toBe(false);
});
