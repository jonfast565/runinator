import { expect, it, vi } from "vitest";
import { delay } from "../wait";
it("does not install a timer for an already aborted command", async () => {
  vi.useFakeTimers();
  const controller = new AbortController();
  controller.abort();
  await delay(60_000, controller.signal);
  expect(vi.getTimerCount()).toBe(0);
  vi.useRealTimers();
});
it("removes its timer when a waiting command is stopped", async () => {
  vi.useFakeTimers();
  const controller = new AbortController();
  const pending = delay(60_000, controller.signal);
  controller.abort();
  await pending;
  expect(vi.getTimerCount()).toBe(0);
  vi.useRealTimers();
});
