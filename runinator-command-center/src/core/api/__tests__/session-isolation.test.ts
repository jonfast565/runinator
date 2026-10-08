import { describe, expect, it, vi } from "vitest";
import { createHttpRuntime } from "../httpRuntime";
import { createCommandSession, type CommandRuntime } from "../runtime";
import { createCommandCenterApi, type LoginResult } from "../commandCenterApi";
import { createAuthService } from "../../services/auth";
import { createAppService } from "../../services/app";
import type { AuthStorage } from "../../platform/types";

function storage(): AuthStorage {
  const values = new Map<string, string>();
  return {
    get: (key) => values.get(key) ?? null,
    set: (key, value) => {
      values.set(key, value);
    },
    remove: (key) => {
      values.delete(key);
    },
  };
}

describe("independent application sessions", () => {
  it("keeps tokens and endpoints local to each HTTP runtime", async () => {
    const firstFetch = vi.fn<typeof fetch>().mockResolvedValue(new Response("{}"));
    const secondFetch = vi.fn<typeof fetch>().mockResolvedValue(new Response("{}"));
    const first = createHttpRuntime({ apiBaseUrl: () => "https://first.test", fetch: firstFetch });
    const second = createHttpRuntime({
      apiBaseUrl: () => "https://second.test",
      fetch: secondFetch,
    });
    first.setHttpAuthToken("first-token");
    second.setHttpAuthToken("second-token");
    await first.invokeViaHttp("auth_config");
    await second.invokeViaHttp("auth_config");
    expect(firstFetch.mock.calls[0][0]).toContain("first.test");
    expect(secondFetch.mock.calls[0][0]).toContain("second.test");
    expect(firstFetch.mock.calls[0][1]?.headers).toMatchObject({
      authorization: "Bearer first-token",
    });
    expect(secondFetch.mock.calls[0][1]?.headers).toMatchObject({
      authorization: "Bearer second-token",
    });
  });
  it("resetting another auth service preserves this session's recovery handler", async () => {
    let recovered = false;
    const runtime: CommandRuntime = {
      isTauri: () => false,
      apiBaseUrl: () => "",
      wsBaseUrl: () => "",
      async invoke<T>() {
        if (!recovered) {
          throw new Error("401 unauthorized");
        }

        return "ok" as T;
      },
    };
    const first = createCommandSession(() => runtime),
      second = createCommandSession(() => runtime);
    const firstApi = createCommandCenterApi({ session: first }),
      secondApi = createCommandCenterApi({ session: second });
    firstApi.setUnauthorizedHandler(async () => {
      recovered = true;
      return true;
    });
    createAuthService(secondApi, { storage: storage() }).resetForTests();
    await expect(first.command("fetch_workflows")).resolves.toBe("ok");
  });
  it("injects auth storage and timers without platform globals", async () => {
    const local = storage(),
      other = storage();
    const timers = { setTimeout: vi.fn(() => 1), clearTimeout: vi.fn() };
    const api = createCommandCenterApi();
    const service = createAuthService(
      {
        ...api,
        login: async () =>
          ({
            access_token: "access",
            refresh_token: "refresh",
            expires_in: 60,
            assignments: [],
            effective_actions: [],
            user: {},
          }) as LoginResult,
        setAccessToken: async () => {},
      },
      { storage: local, timers },
    );
    expect(await service.signIn("owner", "password")).toBe(true);
    expect(local.get("runinator.auth.access")).toBe("access");
    expect(other.get("runinator.auth.access")).toBeNull();
    expect(timers.setTimeout).toHaveBeenCalled();
    service.resetForTests();
    expect(timers.clearTimeout).toHaveBeenCalledWith(1);
    createAppService(undefined, undefined, timers).pushToast("success", "saved");
    expect(timers.setTimeout).toHaveBeenCalledTimes(2);
  });
});
