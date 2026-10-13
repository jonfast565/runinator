import { describe, expect, it, vi } from "vitest";
import { createHttpRuntime } from "../httpRuntime";

function transport() {
  const fetch = vi
    .fn<typeof globalThis.fetch>()
    .mockImplementation(() => Promise.resolve(new Response("{}")));
  return {
    fetch,
    runtime: createHttpRuntime({ fetch, apiBaseUrl: () => "https://service.test/api" }),
  };
}

describe("code package HTTP contract", () => {
  it("loads version contracts through the scoped REXRAP metadata endpoint", async () => {
    const { fetch, runtime } = transport();
    await runtime.invokeViaHttp("fetch_rexrap_package_versions");
    expect(fetch.mock.calls[0][0]).toBe("https://service.test/api/rexrap/package-versions");
  });
  it("downloads authenticated source as bytes and conceals inaccessible archives", async () => {
    const bytes = new Uint8Array([0, 0xff, 0x80]);
    const fetch = vi.fn<typeof globalThis.fetch>().mockResolvedValueOnce(new Response(bytes));
    const runtime = createHttpRuntime({ fetch, apiBaseUrl: () => "https://service.test/api" });
    await runtime.invokeViaHttp("set_access_token", { token: "source-viewer" });
    const content = await runtime.invokeViaHttp<ArrayBuffer>("download_package_artifact", {
      digest: "sha256:abc",
    });
    expect(new Uint8Array(content)).toEqual(bytes);
    expect(fetch.mock.calls[0][0]).toBe(
      "https://service.test/api/package_artifacts/sha256%3Aabc/content",
    );
    expect(fetch.mock.calls[0][1]?.headers).toEqual({ authorization: "Bearer source-viewer" });
    fetch.mockResolvedValueOnce(new Response("artifact not found", { status: 404 }));
    await expect(
      runtime.invokeViaHttp("download_package_artifact", { digest: "sha256:abc" }),
    ).rejects.toThrow("404");
  });
  it("uses neutral catalog and artifact endpoints", async () => {
    const { fetch, runtime } = transport();
    await runtime.invokeViaHttp("fetch_packages");
    await runtime.invokeViaHttp("fetch_package_catalog");
    await runtime.invokeViaHttp("upload_package_artifact", {
      digest: "sha256:abc",
      bytes: new ArrayBuffer(3),
    });
    expect(fetch.mock.calls.map((call) => call[0])).toEqual([
      "https://service.test/api/packages",
      "https://service.test/api/packages/catalog",
      "https://service.test/api/package_artifacts/sha256%3Aabc",
    ]);
    expect(fetch.mock.calls[2][1]?.body).toBeInstanceOf(ArrayBuffer);
  });

  it("forwards the whole canonical provider/runtime manifest on publish", async () => {
    const { fetch, runtime } = transport();
    const request = {
      package: { name: "test", namespace: "demo" },
      runtime: {
        runtime: "custom",
        execution: "host",
        prepare: [["build", "{environment}"]],
        command: ["{environment}/call"],
      },
      manifest: { provider: { name: "custom_provider" } },
      exports: [],
      artifact_digest: "sha256:abc",
    };
    await runtime.invokeViaHttp("publish_package_version", { request });
    expect(fetch.mock.calls[0][0]).toBe("https://service.test/api/packages");
    expect(fetch.mock.calls[0][1]?.body).toBe(JSON.stringify(request));
  });

  it("rejects ambiguous release selectors before a request", async () => {
    const { fetch, runtime } = transport();
    await expect(
      runtime.invokeViaHttp("invoke_package", {
        packageName: "demo.test",
        exportName: "call",
        input: {},
        alias: "production",
        version: 2,
      }),
    ).rejects.toThrow("never both");
    expect(fetch).not.toHaveBeenCalled();
  });

  it("escapes each invocation path and alias segment", async () => {
    const { fetch, runtime } = transport();
    await runtime.invokeViaHttp("invoke_package", {
      packageName: "demo.test",
      exportName: "call/path",
      input: { value: 2 },
      alias: "prod+stage",
    });
    expect(fetch.mock.calls[0][0]).toBe(
      "https://service.test/api/packages/demo.test/call%2Fpath/invocations?alias=prod%2Bstage",
    );
    expect(fetch.mock.calls[0][1]?.body).toBe(JSON.stringify({ value: 2 }));
  });
});

it("uses the package-scoped worker preparation endpoint", async () => {
  const { fetch, runtime } = transport();
  await runtime.invokeViaHttp("fetch_package_preparations", { packageName: "demo.test/path" });
  expect(fetch.mock.calls[0][0]).toBe(
    "https://service.test/api/packages/demo.test%2Fpath/preparations",
  );
});
