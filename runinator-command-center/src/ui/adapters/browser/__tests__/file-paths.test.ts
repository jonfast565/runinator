import { describe, expect, it } from "vitest";
import { relativeFilePath, workflowUploadSelectionError } from "../files";
const file = (path: string) => ({ name: "fallback.txt", webkitRelativePath: path });
describe("workflow file selections", () => {
  it("preserves nested paths and normalizes browser separators", () => {
    expect(relativeFilePath(file("/folder\\nested.txt"))).toBe("folder/nested.txt");
    expect(relativeFilePath(file(""))).toBe("fallback.txt");
    expect(workflowUploadSelectionError([file("folder/nested.txt")])).toBe("");
  });
  it("rejects traversal instead of silently renaming the upload", () => {
    for (const path of ["a/../b", "a/./b", "a//b", "a/", "x".repeat(513)]) {
      expect(workflowUploadSelectionError([file(path)])).toContain("valid relative path");
    }

    expect(relativeFilePath(file("a/../b"))).toBe("a/../b");
  });
  it("detects paths that collide after separator normalization", () => {
    expect(workflowUploadSelectionError([file("a/b"), file("a\\b")])).toContain("duplicate");
  });
});
