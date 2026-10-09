import { expect, it } from "vitest";
import { boundedIndex } from "../selection";
it("bounds empty, unselected and edge movements", () => {
  expect(boundedIndex(-1, 1, 0)).toBe(-1);
  expect(boundedIndex(-1, 1, 3)).toBe(0);
  expect(boundedIndex(-1, -1, 3)).toBe(2);
  expect(boundedIndex(2, 1, 3)).toBe(2);
  expect(boundedIndex(0, -1, 3)).toBe(0);
});
