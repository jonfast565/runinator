import { describe, expect, it } from "vitest";
import type { CodePackage, PackageCatalogEntry, ProviderMetadata } from "../../domain/models";
import { parseManifest, qualifiedPackageName } from "../../domain/models";
import { packageCallables, resolvePackageFocus, unifiedPackageCatalog } from "../package-catalog";

// Use the shipped contracts so catalog tests notice a removed or renamed baseline package.
const manifests = Object.values(
  import.meta.glob<string>("../../../../../packages/builtin/*/runinator-package.json", {
    eager: true,
    query: "?raw",
    import: "default",
  }),
).map(parseManifest);
const packages: CodePackage[] = manifests.map((manifest) => ({
  id: qualifiedPackageName(manifest),
  name: manifest.name,
  namespace: manifest.namespace,
  description: manifest.description,
  latest_version: 1,
  created_at: "",
  updated_at: "",
}));
const catalog: PackageCatalogEntry[] = manifests.flatMap((manifest) => {
  const packageId = qualifiedPackageName(manifest);
  const provider: ProviderMetadata | null = manifest.provider
    ? {
        ...manifest.provider,
        metadata: manifest.provider.metadata ?? { credential_scopes: [] },
      }
    : null;

  return manifest.exports.map((entry) => ({
    package_id: packageId,
    package_name: manifest.name,
    namespace: manifest.namespace,
    version_id: `${packageId}@1`,
    version: 1,
    export_id: `${packageId}@1.${entry.name}`,
    export_name: entry.name,
    artifact_digest: "sha256:baseline",
    description: entry.description,
    input: entry.input,
    output: entry.output,
    aliases: ["latest"],
    provider,
  }));
});
const providers: ProviderMetadata[] = manifests.flatMap((manifest) => {
  const entries = catalog.filter((entry) => entry.package_id === qualifiedPackageName(manifest));
  const authoring = entries[0]?.provider;

  return authoring
    ? [authoring, { ...authoring, name: `packages.${qualifiedPackageName(manifest)}` }]
    : [];
});
const items = unifiedPackageCatalog(packages, catalog, providers);

describe("shipped provider packages", () => {
  it.each([
    ["approval", "approval"],
    ["aws", "aws"],
    ["db", "db"],
    ["email", "email"],
    ["git", "git"],
    ["github", "github"],
    ["github-cli", "github_cli"],
    ["http", "http"],
    ["jira", "jira"],
    ["slack", "slack"],
  ])("shows %s as an editable Python package with its %s contract", (name, provider) => {
    const manifest = manifests.find((manifest) => manifest.name === name);
    expect(manifest?.runtime).toMatchObject({ runtime: "python3.14.7", execution: "host" });
    const matching = items.filter((item) => item.title === provider);
    expect(matching).toHaveLength(1);
    const item = matching[0];
    expect(item.package).toMatchObject({ namespace: "runinator.builtin", name });
    expect(packageCallables(item).map((callable) => callable.action)).toEqual(
      manifest?.exports.map((entry) =>
        manifest.provider?.actions.find((action) => action.function_name === entry.name),
      ),
    );

    for (const entry of manifest?.exports ?? []) {
      for (const identity of [provider, `packages.runinator.builtin.${name}`]) {
        const focus = resolvePackageFocus(items, identity, entry.name);
        expect(focus?.item.package?.id).toBe(item.package?.id);
        expect(focus?.callable?.entry?.export_name).toBe(entry.name);
      }
    }
  });

  it("keeps retained Rust providers as source packages without duplicate runtime entries", () => {
    for (const name of ["ai-command", "console", "local", "std", "workspace"]) {
      const manifest = manifests.find((manifest) => manifest.name === name);
      expect(manifest?.runtime.runtime).toBe("rust1.98.1");
      const item = items.find((item) => item.package?.name === name);
      expect(item?.exports.length).toBe(manifest?.exports.length);
    }

    expect(items).toHaveLength(manifests.length);
    expect(items.every((item) => item.package !== null)).toBe(true);
  });
});
