import { describe, expect, it, vi } from "vitest";
import { createPackageSourceService } from "../package-source";
import { archiveDigest } from "../packages";
import { createZip, readZipEntries } from "../../utils/zip";
import {
  sourceEntries,
  sourceManifestFixture,
  sourcePackage,
  sourceVersion,
} from "../../utils/__tests__/fixtures/package-source";
import type { PackageVersion } from "../../domain/models";

async function setup() {
  const archive = await createZip(sourceEntries(), { deterministic: true }).arrayBuffer();
  const version = { ...sourceVersion, artifact_digest: await archiveDigest(archive) };
  const api = { downloadPackageArtifact: vi.fn().mockResolvedValue(archive) };
  const publish = vi.fn().mockResolvedValue({ ...version, id: "v2", version: 2 });
  return { archive, version, api, publish, service: createPackageSourceService(publish, api) };
}

describe("package source lifecycle", () => {
  it("loads exact immutable bytes, publishes edited source, runtime and dependencies together", async () => {
    const { service, version, api, publish } = await setup();
    await service.open(sourcePackage, version);
    expect(api.downloadPackageArtifact).toHaveBeenCalledWith(version.artifact_digest);
    service.setText("actions.py", "def answer(): return 2\n");
    service.setText("requirements.lock", "new-library==2 --hash=sha256:def\n");
    service.setRuntime({
      ...sourceManifestFixture.runtime,
      prepare: [["installer", "{package}/requirements.lock"]],
    });
    const result = await service.publish(null);
    expect(result?.version).toBe(2);
    const request = publish.mock.calls[0][0];
    const files = await readZipEntries(request.archive);
    expect(
      new TextDecoder().decode(files.find((file) => file.name === "actions.py")?.content),
    ).toContain("return 2");
    expect(
      new TextDecoder().decode(files.find((file) => file.name === "requirements.lock")?.content),
    ).toContain("new-library");
    expect(request.manifest.runtime.prepare).toEqual([
      ["installer", "{package}/requirements.lock"],
    ]);
    expect(request.manifest.provider).toEqual(sourceManifestFixture.provider);
    expect(request.alias).toBeNull();
    expect(files.find((file) => file.name === "assets/raw.bin")?.content).toEqual(
      sourceEntries()[3].content,
    );
  });
  it("preserves a draft after publication fails so retry does not lose edits", async () => {
    const { service, version, publish } = await setup();
    await service.open(sourcePackage, version);
    service.setText("actions.py", "modified");
    publish.mockRejectedValueOnce(new Error("server unavailable"));
    expect(await service.publish("production")).toBeNull();
    expect(service.getState().error).toBe("server unavailable");
    expect(service.getState().draft?.files.find((file) => file.name === "actions.py")?.text).toBe(
      "modified",
    );
    expect((await service.publish("production"))?.version).toBe(2);
  });
  it("rejects a corrupt download and discards a source read after scope disposal", async () => {
    const { service, version, api, archive } = await setup();
    await service.open(sourcePackage, { ...version, artifact_digest: "sha256:wrong" });
    expect(service.getState().draft).toBeNull();
    expect(service.getState().error).toContain("digest");
    let resolve!: (archive: ArrayBuffer) => void;
    api.downloadPackageArtifact.mockImplementationOnce(
      () =>
        new Promise((done) => {
          resolve = done;
        }),
    );
    const loading = service.open(sourcePackage, version);
    service.clear();
    resolve(archive);
    await loading;
    expect(service.getState()).toEqual({
      draft: null,
      error: null,
      loading: false,
      publishing: false,
    });
  });
  it("ignores a superseded load and the completion of a disposed publication", async () => {
    const { service, version, api, archive, publish } = await setup();
    let load!: (archive: ArrayBuffer) => void;
    api.downloadPackageArtifact.mockImplementationOnce(
      () =>
        new Promise((done) => {
          load = done;
        }),
    );
    const oldLoad = service.open(sourcePackage, version);
    await service.open(sourcePackage, { ...version, id: "new", version: 3 });
    load(archive);
    await oldLoad;
    expect(service.getState().draft?.base.version).toBe(3);
    let finish!: (version: PackageVersion) => void;
    publish.mockImplementationOnce(
      () =>
        new Promise((done) => {
          finish = done;
        }),
    );
    const publishing = service.publish(null);
    await vi.waitFor(() => {
      expect(publish).toHaveBeenCalledOnce();
    });
    const snapshot = service
      .getState()
      .draft?.files.find((file) => file.name === "actions.py")?.text;
    service.setText("actions.py", "cannot change a publishing snapshot");
    expect(service.getState().draft?.files.find((file) => file.name === "actions.py")?.text).toBe(
      snapshot,
    );
    service.clear();
    finish({ ...version, version: 4 });
    expect(await publishing).toBeNull();
    expect(service.getState().draft).toBeNull();
  });
  it("does not publish invalid manifests or apply only part of a file upload", async () => {
    const { service, version, publish } = await setup();
    await service.open(sourcePackage, version);
    service.putFiles([
      { name: "new.py", content: new Uint8Array() },
      { name: "../unsafe", content: new Uint8Array() },
    ]);
    expect(service.getState().draft?.files.some((file) => file.name === "new.py")).toBe(false);
    service.setText("runinator-package.json", "invalid");
    expect(await service.publish(null)).toBeNull();
    expect(publish).not.toHaveBeenCalled();
    expect(service.getState().draft).not.toBeNull();
  });
});
