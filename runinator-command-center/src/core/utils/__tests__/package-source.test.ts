import { describe, expect, it } from "vitest";
import type { JsonValue } from "../../domain/json";
import {
  createPackageSourceDraft,
  isDependencyFile,
  packageFileLanguage,
  packageSourceChanges,
  packageSourcePublication,
  removeSourceFile,
  renameSourceFile,
  sourceFile,
  sourceManifest,
  sourceRuntime,
  updateSourceFile,
  updateSourceRuntime,
  updateSourceText,
} from "../package-source";
import { readZipEntries } from "../zip";

import {
  sourcePackage,
  sourceVersion,
  sourceManifestFixture,
  sourceEntries,
} from "./fixtures/package-source";

describe("published source drafts", () => {
  it("edits function packages without introducing a provider contract", async () => {
    const manifest = { ...sourceManifestFixture, provider: undefined };
    const entries = sourceEntries().map((entry) =>
      entry.name === "runinator-package.json"
        ? { ...entry, content: new TextEncoder().encode(JSON.stringify(manifest)) }
        : entry,
    );
    const draft = updateSourceText(
      createPackageSourceDraft(sourcePackage, sourceVersion, entries),
      "actions.py",
      "updated",
    );
    expect((await packageSourcePublication(draft, null)).manifest.provider).toBeUndefined();
  });
  it("rebuilds deterministic complete archives without changing untouched source or binary assets", async () => {
    const original = createPackageSourceDraft(sourcePackage, sourceVersion, sourceEntries());
    const edited = updateSourceText(original, "actions.py", "def answer(): return 2\n");
    expect(packageSourceChanges(edited)).toEqual([{ name: "actions.py", kind: "changed" }]);
    const first = await packageSourcePublication(edited, null);
    const second = await packageSourcePublication(edited, null);
    expect(new Uint8Array(first.archive)).toEqual(new Uint8Array(second.archive));
    const files = await readZipEntries(first.archive);
    expect(files.map((file) => file.name)).toEqual([
      "actions.py",
      "assets/raw.bin",
      "requirements.lock",
      "runinator-package.json",
    ]);
    expect(files.find((file) => file.name === "assets/raw.bin")?.content).toEqual(
      sourceEntries()[3].content,
    );
    expect(first.manifest.provider).toEqual(sourceManifestFixture.provider);
    expect(first.manifest.alias).toBeNull();
    expect(
      JSON.parse(
        new TextDecoder().decode(
          files.find((file) => file.name === "runinator-package.json")?.content,
        ),
      ),
    ).toEqual(first.manifest);
    expect(original.files.find((file) => file.name === "actions.py")?.text).toContain("return 1");
  });
  it("tracks file creation, replacement, rename and deletion while protecting the manifest", () => {
    let draft = createPackageSourceDraft(sourcePackage, sourceVersion, sourceEntries());
    draft = updateSourceFile(
      draft,
      sourceFile("src/new.rs", new TextEncoder().encode("fn main() {}")),
    );
    draft = renameSourceFile(draft, "actions.py", "src/actions.py");
    draft = removeSourceFile(draft, "requirements.lock");
    expect(packageSourceChanges(draft)).toEqual([
      { name: "actions.py", kind: "removed" },
      { name: "requirements.lock", kind: "removed" },
      { name: "src/actions.py", kind: "added" },
      { name: "src/new.rs", kind: "added" },
    ]);
    expect(() => removeSourceFile(draft, "runinator-package.json")).toThrow("cannot be removed");
    expect(() => renameSourceFile(draft, "runinator-package.json", "else.json")).toThrow(
      "cannot be renamed",
    );
    expect(() => updateSourceText(draft, "assets/raw.bin", "text")).toThrow("binary");
    expect(() => updateSourceText(draft, "src", "collision")).toThrow("conflicts");
  });
  it("keeps invalid intermediate runtime input editable and blocks publishing it", async () => {
    let draft = createPackageSourceDraft(sourcePackage, sourceVersion, sourceEntries());
    draft = updateSourceRuntime(draft, { ...sourceManifestFixture.runtime, prepare: [[""]] });
    expect(sourceRuntime(draft).prepare).toEqual([[""]]);
    await expect(packageSourcePublication(draft, null)).rejects.toThrow("executable");
    draft = updateSourceRuntime(draft, {
      runtime: "custom",
      execution: "container",
      image: "tools:1",
      prepare: [["build", "argument with spaces", "{environment}"]],
      command: ["{environment}/run", "{handler}"],
    });
    const publication = await packageSourcePublication(draft, "production");
    expect(publication.manifest.runtime.prepare).toEqual([
      ["build", "argument with spaces", "{environment}"],
    ]);
    expect(publication.manifest.alias).toBe("production");
    expect(publication.manifest.provider).toEqual(sourceManifestFixture.provider);
  });
  it("uses the stored canonical manifest and rejects identity changes or malformed archives", () => {
    const version = {
      ...sourceVersion,
      manifest: JSON.parse(
        JSON.stringify({ ...sourceManifestFixture, description: "Canonical" }),
      ) as JsonValue,
    };
    const draft = createPackageSourceDraft(sourcePackage, version, sourceEntries());
    expect(sourceManifest(draft).description).toBe("Canonical");
    const renamed = updateSourceText(
      draft,
      "runinator-package.json",
      JSON.stringify({ ...sourceManifestFixture, name: "other" }),
    );
    expect(() => sourceManifest(renamed)).toThrow("name and namespace");
    expect(() =>
      createPackageSourceDraft(sourcePackage, { ...version, package_id: "other" }, sourceEntries()),
    ).toThrow("another package");
    expect(() =>
      createPackageSourceDraft(sourcePackage, sourceVersion, sourceEntries().slice(1)),
    ).toThrow("at its root");
    expect(() =>
      createPackageSourceDraft(sourcePackage, sourceVersion, [
        ...sourceEntries(),
        sourceEntries()[1],
      ]),
    ).toThrow("duplicate");
  });
  it.each(["../escape.py", "/absolute", "a//b", "a/./b", "C:drive.py", "a\\b", "bad\0name"])(
    "rejects unsafe file path %s",
    (name) => {
      expect(() => sourceFile(name, new Uint8Array())).toThrow("relative file path");
    },
  );
  it("recognizes dependency files and source languages without limiting custom runtime files", () => {
    for (const name of [
      "requirements.lock",
      "Cargo.toml",
      "Cargo.lock",
      "nested/go.mod",
      "package-lock.json",
      "uv.lock",
      "project.csproj",
    ]) {
      expect(isDependencyFile(name)).toBe(true);
    }

    expect(isDependencyFile("actions.py")).toBe(false);
    expect(packageFileLanguage("actions.py")).toBe("python");
    expect(packageFileLanguage("src/main.rs")).toBe("rust");
    expect(packageFileLanguage("runinator-package.json")).toBe("json");
    expect(packageFileLanguage("requirements.lock")).toBe("text");
  });
});
