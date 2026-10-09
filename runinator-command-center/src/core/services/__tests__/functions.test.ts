import { beforeEach, describe, expect, it, vi } from "vitest";
import { createFunctionsService } from "../functions";
import { functionCallPath, shortDigest } from "../../domain/models";
import type {
  FunctionCatalogEntry,
  FunctionPackage,
  FunctionPackageDetail,
} from "../../domain/models";
import type { AppService } from "../app";

import type { FunctionsApi } from "../../api/ports/functions";

const api = {
  fetchFunctionPackages: vi.fn<FunctionsApi["fetchFunctionPackages"]>(),
  fetchFunctionPackage: vi.fn<FunctionsApi["fetchFunctionPackage"]>(),
  fetchFunctionCatalog: vi.fn<FunctionsApi["fetchFunctionCatalog"]>(),
  deleteFunctionPackage: vi.fn<FunctionsApi["deleteFunctionPackage"]>(),
  restoreFunctionPackage: vi.fn<FunctionsApi["restoreFunctionPackage"]>(),
  setFunctionAlias: vi.fn<FunctionsApi["setFunctionAlias"]>(),
  deleteFunctionAlias: vi.fn<FunctionsApi["deleteFunctionAlias"]>(),
  publishFunctionVersion: vi.fn<FunctionsApi["publishFunctionVersion"]>(),
  uploadFunctionArtifact: vi.fn<FunctionsApi["uploadFunctionArtifact"]>(),
} satisfies FunctionsApi;
const { fetchFunctionPackages, fetchFunctionPackage, fetchFunctionCatalog, setFunctionAlias } = api;

const digest = `sha256:${"a".repeat(64)}`;

function pkg(overrides: Partial<FunctionPackage> = {}): FunctionPackage {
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

function entry(version: number): FunctionCatalogEntry {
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

describe("functions service", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(fetchFunctionPackages).mockResolvedValue([pkg()]);
    vi.mocked(fetchFunctionCatalog).mockResolvedValue([entry(1), entry(3), entry(2)]);
    vi.mocked(fetchFunctionPackage).mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
  });

  it("lists a package's exports newest version first", async () => {
    // a reader tracing which version a workflow pinned needs the older ones too, so this reads the
    // catalog rather than the package's `exports` — which only carries the default alias's.
    const service = createFunctionsService(app, api);
    await service.refreshPackages();

    const versions = service.exportsForPackage("package-1").map((item) => item.version);
    expect(versions).toEqual([3, 2, 1]);
  });

  it("keeps the selection on the same package across a refresh", async () => {
    // publishing should not move what the reader is looking at.
    const service = createFunctionsService(app, api);
    await service.refreshPackages();
    expect(service.getState().selectedPackage?.id).toBe("package-1");

    vi.mocked(fetchFunctionPackages).mockResolvedValue([
      pkg({ id: "package-2", name: "other" }),
      pkg(),
    ]);
    vi.mocked(fetchFunctionPackage).mockResolvedValue({ ...pkg(), versions: [], aliases: [] });
    await service.refreshPackages();

    expect(service.getState().selectedPackage?.id).toBe("package-1");
  });

  it("promotes an alias to a named version", async () => {
    const service = createFunctionsService(app, api);
    await service.refreshPackages();
    await service.promote("production", 2);

    // the package is addressed by its qualified name, which is what the endpoint path expects.
    expect(vi.mocked(setFunctionAlias)).toHaveBeenCalledWith("image-tools", "production", 2);
  });

  it("keeps injected service instances isolated", async () => {
    const secondApi = {
      ...api,
      fetchFunctionPackages: vi.fn<FunctionsApi["fetchFunctionPackages"]>().mockResolvedValue([]),
      fetchFunctionCatalog: vi.fn<FunctionsApi["fetchFunctionCatalog"]>().mockResolvedValue([]),
    };
    const first = createFunctionsService(app, api);
    const second = createFunctionsService(app, secondApi);
    await Promise.all([first.refreshPackages(), second.refreshPackages()]);
    expect(first.getState().packages).toHaveLength(1);
    expect(second.getState().packages).toEqual([]);
    expect(secondApi.fetchFunctionPackages).toHaveBeenCalledOnce();
  });

  it("filters packages by qualified name", async () => {
    const service = createFunctionsService(app, api);
    vi.mocked(fetchFunctionPackages).mockResolvedValue([
      pkg(),
      pkg({ id: "package-2", namespace: "media", name: "video-tools", description: null }),
    ]);
    await service.refreshPackages();

    expect(service.filteredPackages("media").map((item) => item.id)).toEqual(["package-2"]);
    expect(service.filteredPackages("image").map((item) => item.id)).toEqual(["package-1"]);
  });

  it("discards a list response after clearing the organization scope", async () => {
    let resolve!: (packages: FunctionPackage[]) => void;
    fetchFunctionPackages.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createFunctionsService(app, api);
    const refresh = service.refreshPackages();
    service.clearFunctions();
    resolve([pkg()]);
    await refresh;
    expect(service.getState()).toEqual({ packages: [], catalog: [], selectedPackage: null });
    expect(fetchFunctionPackage).not.toHaveBeenCalled();
  });

  it("keeps the latest package selection when detail responses arrive out of order", async () => {
    let resolve!: (detail: FunctionPackageDetail) => void;
    fetchFunctionPackage.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createFunctionsService(app, api);
    const first = service.selectPackage(pkg({ id: "old" }));
    await service.selectPackage(pkg());
    resolve({ ...pkg({ id: "old" }), versions: [], aliases: [] });
    await first;
    expect(service.getState().selectedPackage?.id).toBe("package-1");
  });

  it("does not replace a selection made while the package list is loading", async () => {
    let resolve!: (packages: FunctionPackage[]) => void;
    fetchFunctionPackages.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createFunctionsService(app, api);
    const refresh = service.refreshPackages();
    await service.selectPackage(pkg());
    resolve([pkg()]);
    await refresh;
    expect(fetchFunctionPackage).toHaveBeenCalledOnce();
    expect(service.getState().selectedPackage?.id).toBe("package-1");
  });

  it("does not restore cleared selection from a late detail response", async () => {
    let resolve!: (detail: FunctionPackageDetail) => void;
    fetchFunctionPackage.mockImplementationOnce(() => new Promise((done) => (resolve = done)));
    const service = createFunctionsService(app, api);
    const selection = service.selectPackage(pkg());
    service.clearFunctions();
    resolve({ ...pkg(), versions: [], aliases: [] });
    await selection;
    expect(service.getState().selectedPackage).toBeNull();
  });
});

describe("function display helpers", () => {
  it("renders the dotted call an author writes", () => {
    expect(functionCallPath(entry(3))).toBe("functions.image-tools.resize");
    expect(functionCallPath({ ...entry(3), namespace: "media" })).toBe(
      "functions.media.image-tools.resize",
    );
  });

  it("shortens a digest to something a table can show", () => {
    // a full sha-256 is 71 characters and tells a reader nothing the first few do not.
    expect(shortDigest(digest)).toBe("aaaaaaaaaaaa");
    expect(shortDigest(digest).length).toBe(12);
  });
});
