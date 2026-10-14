import { describe, expect, it, vi } from "vitest";
import type { invoke } from "@tauri-apps/api/core";
import { createTauriCommandRuntime } from "../command-runtime";
import { createHttpRuntime } from "../../../../core/api/httpRuntime";
import { createCommandSession } from "../../../../core/api/runtime";
import { createCommandCenterApi } from "../../../../core/api/commandCenterApi";

function setup(desktop = true) {
  const fetch = vi
    .fn<typeof globalThis.fetch>()
    .mockImplementation(() => Promise.resolve(new Response("{}")));
  const native = vi
    .fn<typeof invoke>()
    .mockResolvedValue({ service_url: "https://service.test/api/" });
  const http = createHttpRuntime({ fetch, apiBaseUrl: () => "https://service.test/api" });
  const runtime = createTauriCommandRuntime(
    async <T>(name: string, args?: Record<string, unknown>) => (await native(name, args)) as T,
    http,
    () => desktop,
  );
  const session = createCommandSession(() => runtime);
  const api = createCommandCenterApi({ session, http });
  return { fetch, native, http, runtime, session, api };
}

describe("shared desktop and web service transport", () => {
  it.each([true, false])(
    "uses the same HTTP commands and binary bodies (desktop=%s)",
    async (desktop) => {
      const { fetch, native, runtime, api } = setup(desktop);
      await api.setAccessToken("shared-token");
      await Promise.all([
        runtime.invoke("fetch_pipelines"),
        runtime.invoke("compile_rexrap", { source: "workflow sample {}", enabled: true }),
      ]);
      const bytes = new Uint8Array([0, 255, 128]).buffer;
      await api.uploadPackageArtifact("sha256:abc", bytes);
      fetch.mockResolvedValueOnce(new Response(bytes));
      expect(new Uint8Array(await api.downloadPackageArtifact("sha256:abc"))).toEqual(
        new Uint8Array(bytes),
      );
      expect(fetch.mock.calls.map(([url]) => url)).toEqual([
        "https://service.test/api/pipelines",
        "https://service.test/api/rexrap/compile",
        "https://service.test/api/package_artifacts/sha256%3Aabc",
        "https://service.test/api/package_artifacts/sha256%3Aabc/content",
      ]);
      expect(fetch.mock.calls[2][1]?.body).toBe(bytes);
      expect(fetch.mock.calls[2][1]?.headers).toMatchObject({
        authorization: "Bearer shared-token",
      });
      expect(native.mock.calls.map(([name]) => name)).toEqual(
        desktop ? ["get_service_status"] : [],
      );
    },
  );

  it("uses discovery updates for HTTP, downloads, and WebSocket base URLs", async () => {
    const { runtime, fetch, api, native } = setup();
    runtime.setServiceUrl("https://new.test/runinator/");
    await runtime.invoke("fetch_pipelines");
    await api.downloadWorkflowFileContent("file-1");
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([
      "https://new.test/runinator/pipelines",
      "https://new.test/runinator/workflow_files/file-1/content",
    ]);
    expect(runtime.wsBaseUrl()).toBe("https://new.test/runinator");
    expect(native).not.toHaveBeenCalled();
    runtime.setServiceUrl(null);
    await expect(runtime.invoke("fetch_pipelines")).rejects.toMatchObject({ name: "NetworkError" });
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("discards an initial discovery response superseded by a service URL event", async () => {
    const { native, runtime, fetch } = setup();
    let finish!: (value: unknown) => void;
    native.mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    const loading = runtime.invoke("fetch_pipelines");
    runtime.setServiceUrl("https://new.test");
    finish({ service_url: "https://old.test" });
    await loading;
    expect(fetch.mock.calls[0][0]).toBe("https://new.test/pipelines");
  });

  it("rejects a response from an endpoint that discovery has replaced", async () => {
    const { runtime, fetch } = setup();
    runtime.setServiceUrl("https://old.test");
    let finish!: (response: Response) => void;
    fetch.mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    const request = runtime.invoke("fetch_pipelines");
    runtime.setServiceUrl("https://new.test");
    finish(new Response("[]"));
    await expect(request).rejects.toThrow("connection changed");
    expect(fetch).toHaveBeenCalledOnce();
  });

  it("renews authentication for direct downloads through the shared error handler", async () => {
    const { api, runtime, session, fetch } = setup();
    runtime.setServiceUrl("https://service.test");
    await api.setAccessToken("expired");
    fetch.mockResolvedValueOnce(new Response("expired", { status: 401 }));
    fetch.mockResolvedValueOnce(new Response(new Uint8Array([0, 255])));
    const recover = vi.fn(async () => {
      await api.setAccessToken("renewed");
      return true;
    });
    session.setUnauthorizedHandler(recover);
    const blob = await api.downloadWorkflowFileContent("file-1");
    expect(new Uint8Array(await blob.arrayBuffer())).toEqual(new Uint8Array([0, 255]));
    expect(recover).toHaveBeenCalledOnce();
    expect(fetch.mock.calls[1][1]?.headers).toMatchObject({ authorization: "Bearer renewed" });
  });

  it("never retries a failed mutation over IPC", async () => {
    const { runtime, session, fetch, native } = setup();
    runtime.setServiceUrl("https://service.test");
    fetch.mockRejectedValueOnce(new TypeError("Failed to fetch"));
    await expect(
      session.command("install_starter_pack", { key: "hello-world" }),
    ).rejects.toMatchObject({ name: "NetworkError" });
    expect(fetch).toHaveBeenCalledOnce();
    expect(native).not.toHaveBeenCalled();
    await expect(runtime.invoke("unknown_command")).rejects.toThrow("Unknown service command");
    expect(native).not.toHaveBeenCalled();
  });

  it("prepares local files over IPC, then publishes using the shared HTTP upload", async () => {
    const { api, native, runtime, fetch } = setup();
    runtime.setServiceUrl("https://service.test");
    native.mockResolvedValueOnce({ path: "/pack", files: [], bytes: [0, 255] });
    await api.applyDevPack("/pack", true);
    expect(native).toHaveBeenCalledExactlyOnceWith("prepare_dev_pack", {
      path: "/pack",
      skipSettings: true,
    });
    expect(fetch.mock.calls[0][0]).toBe("https://service.test/packs/import?overwrite=true");
    expect(new Uint8Array(fetch.mock.calls[0][1]?.body as ArrayBuffer)).toEqual(
      new Uint8Array([0, 255]),
    );
  });

  it("supports pipeline trigger editing in both clients", async () => {
    const { api, runtime, fetch } = setup();
    runtime.setServiceUrl("https://service.test");
    await api.fetchPipelineTriggers("pipeline-1");
    await runtime.invoke("save_pipeline_trigger", {
      creating: true,
      trigger: { pipeline_id: "pipeline-1" },
    });
    await runtime.invoke("save_pipeline_trigger", {
      creating: false,
      trigger: { id: "trigger-1" },
    });
    await api.deletePipelineTrigger("trigger-1");
    expect(fetch.mock.calls.map(([url, init]) => [init?.method, url])).toEqual([
      ["GET", "https://service.test/pipelines/pipeline-1/triggers"],
      ["POST", "https://service.test/pipelines/pipeline-1/triggers"],
      ["PATCH", "https://service.test/pipeline_triggers/trigger-1"],
      ["DELETE", "https://service.test/pipeline_triggers/trigger-1"],
    ]);
  });
});
