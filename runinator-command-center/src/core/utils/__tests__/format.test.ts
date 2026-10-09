import { expect, it } from "vitest";
import { formatErrorMessage, safePretty } from "../format";

it("formats native errors and serialized envelopes through the same message extraction", () => {
  expect(formatErrorMessage(new Error("failed"))).toBe("failed");
  expect(formatErrorMessage('{"error":{"detail":" failed "}}')).toBe("failed");
  expect(formatErrorMessage({ error: { detail: " failed " } })).toBe("failed");
});

it("handles thrown values that cannot be serialized as JSON", () => {
  const cyclic: Record<string, unknown> = {};
  cyclic.error = cyclic;
  expect(formatErrorMessage(cyclic)).toBe("[object Object]");
  cyclic.detail = "failed";
  expect(formatErrorMessage(cyclic)).toBe("failed");
  expect(formatErrorMessage(10n)).toBe("10");
  expect(formatErrorMessage(Symbol("failure"))).toBe("Symbol(failure)");
  expect(formatErrorMessage(() => "failure")).toContain("failure");
});

it("keeps generic JSON display and empty values compatible", () => {
  expect(formatErrorMessage({ code: 42 })).toBe('{\n  "code": 42\n}');
  expect(formatErrorMessage(null)).toBe("");
  expect(formatErrorMessage(undefined)).toBe("");
  expect(safePretty(Symbol("unsupported"))).toBe("{}");
  expect(safePretty(() => "unsupported")).toBe("{}");
});
