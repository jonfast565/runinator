import { afterEach, expect, it, vi } from "vitest";
import { downloadBlob, downloadUrl, pickFileFromBrowser } from "../files";
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

function surface() {
  const element = Object.assign(new EventTarget(), {
    remove: vi.fn(),
    click: vi.fn(),
    style: {},
    files: [] as File[],
  });
  const window = new EventTarget();
  vi.stubGlobal("document", { createElement: () => element, body: { appendChild: vi.fn() } });
  vi.stubGlobal("window", window);
  return { element, window };
}

it("removes download anchors even when click fails", () => {
  const { element } = surface();
  element.click.mockImplementation(() => {
    throw new Error("blocked");
  });
  expect(() => {
    downloadUrl("report", "blob:report");
  }).toThrow("blocked");
  expect(element.remove).toHaveBeenCalledOnce();
});
it("releases blob URLs after dispatching the download", () => {
  vi.useFakeTimers();
  surface();
  const revoke = vi.fn();
  vi.stubGlobal("URL", { createObjectURL: () => "blob:report", revokeObjectURL: revoke });
  downloadBlob("report", new Blob(["report"]));
  expect(revoke).not.toHaveBeenCalled();
  vi.runAllTimers();
  expect(revoke).toHaveBeenCalledWith("blob:report");
});
it("settles native cancellation and removes fallback listeners", async () => {
  vi.useFakeTimers();
  const { element, window } = surface();
  const removeListener = vi.spyOn(window, "removeEventListener");
  const result = pickFileFromBrowser();
  element.dispatchEvent(new Event("cancel"));
  expect(await result).toBeNull();
  expect(removeListener).toHaveBeenCalledWith("focus", expect.any(Function));
  window.dispatchEvent(new Event("focus"));
  vi.runAllTimers();
  expect(element.remove).toHaveBeenCalledOnce();
});
it("selection wins over a pending focus fallback and cleans up once", async () => {
  vi.useFakeTimers();
  const { element, window } = surface();
  const selected = { name: "report" } as File;
  const result = pickFileFromBrowser();
  window.dispatchEvent(new Event("focus"));
  element.files = [selected];
  element.dispatchEvent(new Event("change"));
  expect(await result).toBe(selected);
  vi.runAllTimers();
  expect(element.remove).toHaveBeenCalledOnce();
});
