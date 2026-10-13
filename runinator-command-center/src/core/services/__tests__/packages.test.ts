import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPackagesService } from "../packages";
import { packageCallPath, shortDigest } from "../../domain/models";
import type {
  PackageCatalogEntry,
  CodePackage,
  PackageDetail,
  PackageWorkerPreparation,
} from "../../domain/models";
import type { AppService } from "../app";

import type { PackagesApi } from "../../api/ports/packages";

const api = {
  regeneratePackageSchema: vi.fn<PackagesApi["regeneratePackageSchema"]>(),
  downloadPackageArtifact: vi.fn<PackagesApi["downloadPackageArtifact"]>(),
  fetchPackagePreparations: vi.fn<PackagesApi["fetchPackagePreparations"]>(),
  fetchPackages: vi.fn<PackagesApi["fetchPackages"]>(),
  fetchPackage: vi.fn<PackagesApi["fetchPackage"]>(),
  fetchPackageCatalog: vi.fn<PackagesApi["fetchPackageCatalog"]>(),
  deletePackage: vi.fn<PackagesApi["deletePackage"]>(),
  restorePackage: vi.fn<PackagesApi["restorePackage"]>(),
  setPackageAlias: vi.fn<PackagesApi["setPackageAlias"]>(),
  deletePackageAlias: vi.fn<PackagesApi["deletePackageAlias"]>(),
  publishPackageVersion: vi.fn<PackagesApi["publishPackageVersion"]>(),
  uploadPackageArtifact: vi.fn<PackagesApi["uploadPackageArtifact"]>(),
} satisfies PackagesApi;
const { fetchPackages, fetchPackage, fetchPackageCatalog, setPackageAlias } = api;

import { createZip, readZipEntries } from "../../utils/zip";
import {
  sourceEntries,
  sourceManifestFixture,
} from "../../utils/__tests__/fixtures/package-source";

const digest = `sha256:${"a".repeat(64)}`;

function pkg(overrides: Partial<CodePackage> = {}): CodePackage {
  return {
    id: "package-1",
    org_id: null,
    namespace: null,
    name: "image-tools",
    description: "image utilities",
    latest_version: 3,
    created_at: "2026-08-16T00:00:00Z",
    updated_at: "2026-08-16T00:00:00Z",
    ...overrides,
  };
}

function entry(version: number): PackageCatalogEntry {
  return {
    package_id: "package-1",
    package_name: "image-tools",
    namespace: null,
    version_id: `version-${String(version)}`,
    version,
    export_id: `export-${String(version)}`,
    export_name: "resize",
    artifact_digest: digest,
    aliases: version === 3 ? ["latest"] : [],
  };
}

// a minimal app stub: runOperation passes the call through so rejections reach the service.
const messages: string[] = [];
const app = {
  runOperation: <T>(_label: string, run: () => Promise<T>) => run(),
  setError: (message: string) => {
    messages.push(message);
  },
  setStatus: (message: string) => {
    messages.push(message);
  },
} as unknown as AppService;

describe("packages service", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    api.regeneratePackageSchema.mockResolvedValue({
      manifest: sourceManifestFixture,
      sdk_sources: {},
    });
    vi.mocked(fetchPackages).mockResolvedValue([pkg()]);
    vi.mocked(fetchPackageCatalog).mockResolvedValue([entry(1), entry(3), entry(2)]);
    vi.mocked(fetchPackage).mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
  });

  it("refreshes editor contracts after a successful catalog update", async () => {
    const refreshContracts = vi.fn().mockResolvedValue(undefined);
    const service = createPackagesService(app, api, refreshContracts);
    await service.refreshPackages();
    expect(refreshContracts).toHaveBeenCalledOnce();
    fetchPackageCatalog.mockRejectedValueOnce(new Error("offline"));
    await service.refreshPackages();
    expect(refreshContracts).toHaveBeenCalledOnce();
  });

  it("does not reload old selections if the scope clears during an editor metadata refresh", async () => {
    let finish!: () => void;
    const refreshContracts = () =>
      new Promise<void>((resolve) => {
        finish = resolve;
      });
    const service = createPackagesService(app, api, refreshContracts);
    const pending = service.refreshPackages();
    await vi.waitFor(() => {
      expect(finish).toBeTypeOf("function");
    });
    service.clearPackages();
    finish();
    await pending;
    expect(fetchPackage).not.toHaveBeenCalled();
    expect(service.getState().catalog).toEqual([]);
  });

  it("does not upload a source release after the endpoint or organization scope changes", async () => {
    const service = createPackagesService(app, api);
    const archive = await createZip(sourceEntries()).arrayBuffer();
    const publishing = service.publish({
      manifest: sourceManifestFixture,
      archive,
    });
    service.clearPackages();
    await expect(publishing).rejects.toThrow("scope changed");
    expect(api.uploadPackageArtifact).not.toHaveBeenCalled();
    expect(api.publishPackageVersion).not.toHaveBeenCalled();
  });

  it("does not publish metadata in a new scope when an earlier source upload finishes", async () => {
    let finish!: () => void;
    api.uploadPackageArtifact.mockImplementationOnce(
      () =>
        new Promise((done) => {
          finish = () => {
            done({
              digest: "",
              size_bytes: 1,
              media_type: "application/zip",
              uri: "",
              created_at: "",
            });
          };
        }),
    );
    const service = createPackagesService(app, api);
    const archive = await createZip(sourceEntries()).arrayBuffer();
    const publishing = service.publish({
      manifest: sourceManifestFixture,
      archive,
    });
    await vi.waitFor(() => {
      expect(api.uploadPackageArtifact).toHaveBeenCalledOnce();
    });
    service.clearPackages();
    finish();
    await expect(publishing).rejects.toThrow("scope changed");
    expect(api.publishPackageVersion).not.toHaveBeenCalled();
  });

  it("publishes regenerated Python contracts and matching SDK while preserving binary files", async () => {
    const manifest = structuredClone(sourceManifestFixture);
    manifest.exports[0].output = [{ name: "result", type: { type: "integer" } }];
    manifest.provider!.actions[0].results = manifest.exports[0].output;
    api.regeneratePackageSchema.mockResolvedValueOnce({
      manifest,
      sdk_sources: { "runinator_sdk/__init__.py": "trusted SDK" },
    });
    api.publishPackageVersion.mockResolvedValueOnce({
      id: "v",
      package_id: "p",
      version: 2,
      artifact_digest: digest,
      runtime: manifest.runtime,
      created_at: "",
    });
    const service = createPackagesService(app, api);
    await service.publish({
      manifest: sourceManifestFixture,
      archive: await createZip([
        ...sourceEntries(),
        { name: "__pycache__/actions.cpython-314.pyc", content: new Uint8Array([1, 2, 3]) },
      ]).arrayBuffer(),
      alias: null,
    });
    expect(api.regeneratePackageSchema.mock.calls[0][0].sources["actions.py"]).toContain(
      "def answer",
    );
    const entries = await readZipEntries(api.uploadPackageArtifact.mock.calls[0][1]);
    expect(entries.some((entry) => entry.name.endsWith(".pyc"))).toBe(false);
    expect(entries.find((entry) => entry.name === "assets/raw.bin")?.content).toEqual(
      new Uint8Array([0, 255, 128, 13]),
    );
    expect(
      new TextDecoder().decode(
        entries.find((entry) => entry.name === "runinator_sdk/__init__.py")!.content,
      ),
    ).toBe("trusted SDK");
    expect(
      JSON.parse(
        new TextDecoder().decode(
          entries.find((entry) => entry.name === "runinator-package.json")!.content,
        ),
      ),
    ).toEqual(manifest);
    expect(api.publishPackageVersion.mock.calls[0][0].manifest).toEqual(manifest);
    expect(api.publishPackageVersion.mock.calls[0][0].alias).toBeNull();
  });

  it.each(["rust", "javascript", "bash", "go", "csharp"])(
    "regenerates %s before hashing and uploading",
    async (runtime) => {
      const manifest = structuredClone(sourceManifestFixture);
      manifest.runtime.runtime = runtime;
      manifest.exports[0].output = [{ name: "value", type: { type: "boolean" } }];
      manifest.provider!.actions[0].results = manifest.exports[0].output;
      api.regeneratePackageSchema.mockResolvedValueOnce({ manifest, sdk_sources: {} });
      api.publishPackageVersion.mockResolvedValueOnce({
        id: "v",
        package_id: "p",
        version: 2,
        artifact_digest: digest,
        runtime: manifest.runtime,
        created_at: "",
      });
      const source = '// @runinator {"name":"answer","input":{},"output":{"value":"boolean"}}';
      await createPackagesService(app, api).publish({
        manifest,
        archive: await createZip([
          { name: "runinator-api.source", content: source },
          { name: "source/unused.rs", content: "unrelated dependency" },
          { name: "assets/raw.bin", content: new Uint8Array([0, 255]) },
        ]).arrayBuffer(),
      });
      expect(api.regeneratePackageSchema.mock.calls[0][0].sources).toEqual({
        "runinator-api.source": source,
      });
      const entries = await readZipEntries(api.uploadPackageArtifact.mock.calls[0][1]);
      expect(entries.find((entry) => entry.name === "assets/raw.bin")?.content).toEqual(
        new Uint8Array([0, 255]),
      );
      expect(entries.some((entry) => entry.name.startsWith("runinator_sdk/"))).toBe(false);
      expect(api.publishPackageVersion.mock.calls[0][0].manifest).toEqual(manifest);
    },
  );

  it("discards schemas that finish after the server or organization changes", async () => {
    let finish!: () => void;
    api.regeneratePackageSchema.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = () => {
            resolve({ manifest: sourceManifestFixture, sdk_sources: {} });
          };
        }),
    );
    const service = createPackagesService(app, api);
    const archive = await createZip(sourceEntries()).arrayBuffer();
    const publishing = service.publish({ manifest: sourceManifestFixture, archive });
    await vi.waitFor(() => {
      expect(finish).toBeTypeOf("function");
    });
    service.clearPackages();
    finish();
    await expect(publishing).rejects.toThrow("scope changed");
    expect(api.uploadPackageArtifact).not.toHaveBeenCalled();
    expect(api.publishPackageVersion).not.toHaveBeenCalled();
  });

  it("does not upload or publish when schema regeneration fails", async () => {
    api.regeneratePackageSchema.mockRejectedValueOnce(new Error("requires a return annotation"));
    const service = createPackagesService(app, api);
    await expect(
      service.publish({
        manifest: sourceManifestFixture,
        archive: await createZip(sourceEntries()).arrayBuffer(),
      }),
    ).rejects.toThrow("return annotation");
    expect(api.uploadPackageArtifact).not.toHaveBeenCalled();
    expect(api.publishPackageVersion).not.toHaveBeenCalled();
  });

  it("keeps the selection on the same package across a refresh", async () => {
    // publishing should not move what the reader is looking at.
    const service = createPackagesService(app, api);
    await service.refreshPackages();
    expect(service.getState().selectedPackage?.id).toBe("package-1");

    vi.mocked(fetchPackages).mockResolvedValue([pkg({ id: "package-2", name: "other" }), pkg()]);
    vi.mocked(fetchPackage).mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
    await service.refreshPackages();

    expect(service.getState().selectedPackage?.id).toBe("package-1");
  });

  it("promotes an alias to a named version", async () => {
    const service = createPackagesService(app, api);
    await service.refreshPackages();
    await service.promote("production", 2);

    // the package is addressed by its qualified name, which is what the endpoint path expects.
    expect(vi.mocked(setPackageAlias)).toHaveBeenCalledWith("image-tools", "production", 2);
  });

  it("keeps injected service instances isolated", async () => {
    const secondApi = {
      ...api,
      fetchPackages: vi.fn<PackagesApi["fetchPackages"]>().mockResolvedValue([]),
      fetchPackageCatalog: vi.fn<PackagesApi["fetchPackageCatalog"]>().mockResolvedValue([]),
    };
    const first = createPackagesService(app, api);
    const second = createPackagesService(app, secondApi);
    await Promise.all([first.refreshPackages(), second.refreshPackages()]);
    expect(first.getState().packages).toHaveLength(1);
    expect(second.getState().packages).toEqual([]);
    expect(secondApi.fetchPackages).toHaveBeenCalledOnce();
  });

  it("discards a list response after clearing the organization scope", async () => {
    let resolve!: (packages: CodePackage[]) => void;
    fetchPackages.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createPackagesService(app, api);
    const refresh = service.refreshPackages();
    service.clearPackages();
    resolve([pkg()]);
    await refresh;
    expect(service.getState()).toEqual({
      packages: [],
      catalog: [],
      selectedPackage: null,
      preparations: [],
      preparationError: null,
      refreshError: null,
      detailError: null,
    });
    expect(fetchPackage).not.toHaveBeenCalled();
  });

  it("keeps the latest package selection when detail responses arrive out of order", async () => {
    let resolve!: (detail: PackageDetail) => void;
    fetchPackage.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createPackagesService(app, api);
    const first = service.selectPackage(pkg({ id: "old" }));
    await service.selectPackage(pkg());
    resolve({ ...pkg({ id: "old" }), versions: [], aliases: [] });
    await first;
    expect(service.getState().selectedPackage?.id).toBe("package-1");
  });

  it("does not replace a selection made while the package list is loading", async () => {
    let resolve!: (packages: CodePackage[]) => void;
    fetchPackages.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createPackagesService(app, api);
    const refresh = service.refreshPackages();
    await service.selectPackage(pkg());
    resolve([pkg()]);
    await refresh;
    expect(fetchPackage).toHaveBeenCalledOnce();
    expect(service.getState().selectedPackage?.id).toBe("package-1");
  });

  it("does not restore cleared selection from a late detail response", async () => {
    let resolve!: (detail: PackageDetail) => void;
    fetchPackage.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createPackagesService(app, api);
    const selection = service.selectPackage(pkg());
    service.clearPackages();
    resolve({ ...pkg(), versions: [], aliases: [] });
    await selection;
    expect(service.getState().selectedPackage).toBeNull();
  });
});

describe("function display helpers", () => {
  it("renders the dotted call an author writes", () => {
    expect(packageCallPath(entry(3))).toBe("packages.image-tools.resize");
    expect(packageCallPath({ ...entry(3), namespace: "media" })).toBe(
      "packages.media.image-tools.resize",
    );
  });

  it("shortens a digest to something a table can show", () => {
    // a full sha-256 is 71 characters and tells a reader nothing the first few do not.
    expect(shortDigest(digest)).toBe("aaaaaaaaaaaa");
    expect(shortDigest(digest).length).toBe(12);
  });
});

describe("package preparation reads", () => {
  it("discards a status response when the package selection changes", async () => {
    let resolve!: (records: PackageWorkerPreparation[]) => void;
    api.fetchPackage.mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
    api.fetchPackagePreparations.mockImplementationOnce(
      () =>
        new Promise((done) => {
          resolve = done;
        }),
    );
    const service = createPackagesService(app, api);
    await service.selectPackage(pkg());
    const pending = service.refreshPreparations();
    await service.selectPackage(null);
    resolve([workerPreparation("old-worker")]);
    await pending;
    expect(service.getState().preparations).toEqual([]);
    expect(service.getState().selectedPackage).toBeNull();
  });
  it("preserves successful catalog data when refresh fails", async () => {
    api.fetchPackages.mockResolvedValue([pkg()]);
    api.fetchPackageCatalog.mockResolvedValue([entry(3)]);
    api.fetchPackage.mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
    const service = createPackagesService(app, api);
    await service.refreshPackages();
    api.fetchPackageCatalog.mockRejectedValueOnce(new Error("unavailable"));
    await service.refreshPackages();
    expect(service.getState().catalog).toHaveLength(1);
    expect(service.getState().refreshError).toBe("unavailable");
  });
});

function workerPreparation(worker: string): PackageWorkerPreparation {
  return {
    replica_id: worker,
    runtime_id: worker,
    worker_name: worker,
    last_heartbeat_at: "2026-10-13T00:00:00Z",
    stale: false,
    observation: {
      binding: {
        package_id: "package-1",
        version_id: "version-3",
        version: 3,
        export_id: "export-3",
        export_name: "resize",
        artifact_digest: digest,
      },
      cache_identity: "cache",
      state: "ready",
      started_at: "2026-10-13T00:00:00Z",
      updated_at: "2026-10-13T00:00:00Z",
      duration_millis: 1,
      cache_hit: false,
      error_code: null,
    },
  };
}

it("discards superseded status responses and retains successful observations on failure", async () => {
  api.fetchPackage.mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
  let resolve!: (records: PackageWorkerPreparation[]) => void;
  api.fetchPackagePreparations.mockImplementationOnce(
    () =>
      new Promise((done) => {
        resolve = done;
      }),
  );
  api.fetchPackagePreparations.mockResolvedValueOnce([workerPreparation("new-worker")]);
  const service = createPackagesService(app, api);
  await service.selectPackage(pkg());
  const first = service.refreshPreparations();
  await service.refreshPreparations();
  resolve([workerPreparation("old-worker")]);
  await first;
  expect(service.getState().preparations[0].worker_name).toBe("new-worker");
  api.fetchPackagePreparations.mockRejectedValueOnce(new Error("offline"));
  await service.refreshPreparations();
  expect(service.getState().preparations[0].worker_name).toBe("new-worker");
  expect(service.getState().preparationError).toBe("offline");
});
