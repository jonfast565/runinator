import { describe, expect, it, vi } from "vitest";
import { createCommandSession, type CommandRuntime } from "../runtime";

function runtime(
  invoke: (name: string, args?: Record<string, unknown>) => Promise<unknown>,
): CommandRuntime {
  return {
    async invoke<T>(name: string, args?: Record<string, unknown>) {
      return (await invoke(name, args)) as T;
    },
    isTauri: () => true,
    apiBaseUrl: () => "",
    wsBaseUrl: () => "",
  };
}

describe("shared request failures", () => {
  it.each(["fetch_pipelines", "fetch_packages", "fetch_workflows", "fetch_notifications"])(
    "normalizes native connection failures for %s without retrying the request",
    async (command) => {
      const cause = "error sending request for url (http://127.0.0.1:8080/pipelines)";
      const invoke = vi.fn<CommandRuntime["invoke"]>().mockRejectedValue(cause);
      const session = createCommandSession(() => runtime(invoke));
      await expect(session.command(command)).rejects.toMatchObject({
        name: "NetworkError",
        message: "Cannot reach Runinator. Check the service connection.",
        cause,
      });
      expect(invoke).toHaveBeenCalledTimes(1);
    },
  );

  it("preserves validation, authorization, and programming errors", async () => {
    for (const error of [
      new Error("HTTP 403: forbidden"),
      new Error("invalid pipeline graph"),
      new TypeError("Cannot read properties of undefined"),
    ]) {
      const session = createCommandSession(() => runtime(vi.fn().mockRejectedValue(error)));
      await expect(session.command("fetch_pipelines")).rejects.toBe(error);
    }
  });

  it("normalizes a connection failure after session renewal too", async () => {
    const invoke = vi
      .fn<CommandRuntime["invoke"]>()
      .mockRejectedValueOnce(new Error("401 unauthorized"))
      .mockRejectedValueOnce(new TypeError("Failed to fetch"));
    const session = createCommandSession(() => runtime(invoke));
    session.setUnauthorizedHandler(async () => true);
    await expect(session.command("fetch_pipelines")).rejects.toMatchObject({
      name: "NetworkError",
    });
    expect(invoke).toHaveBeenCalledTimes(2);
  });
});
