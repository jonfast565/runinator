import { describe, expect, it } from "vitest";
import { terminalUpdate } from "../terminal-update";

describe("terminalUpdate", () => {
  it("appends only the new tail when the screen grows", () => {
    expect(terminalUpdate("› 2+2", "› 2+2\r\n4")).toBe("\r\n4");
  });

  it("redraws behind an in-band reset when earlier text changes", () => {
    const busy = "banner\r\n\r\n› running… Ctrl+C stops";
    const done = "banner\r\n\r\n› 2+2\r\n4\r\n\r\n› ";

    // the reset travels in the write stream, so output still queued from the busy prompt is
    // cleared with the rest of the screen instead of surviving above the redraw.
    expect(terminalUpdate(busy, done)).toBe(`\x1bc${done}`);
  });

  it("writes nothing when the screen is unchanged", () => {
    expect(terminalUpdate("same", "same")).toBe("");
  });
});
