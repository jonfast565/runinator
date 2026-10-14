import { describe, expect, it } from "vitest";
import { isNetworkError } from "../app";

describe("native and browser transport errors", () => {
  it.each([
    "error sending request for url (http://127.0.0.1:8080/pipelines)",
    new Error("error sending request for url (http://127.0.0.1:8080/pipelines)"),
    new Error("tcp connect error: Connection refused"),
    new TypeError("Failed to fetch"),
  ])("recognizes an unavailable backend: %s", (error) => {
    expect(isNetworkError(error)).toBe(true);
  });

  it.each(["HTTP 403: forbidden", "pipeline not found", "invalid pipeline graph"])(
    "preserves application errors: %s",
    (error) => {
      expect(isNetworkError(new Error(error))).toBe(false);
    },
  );
});
