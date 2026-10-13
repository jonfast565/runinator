import { describe, expect, it } from "vitest";
import type { CodePackage, PackageCatalogEntry, ProviderMetadata } from "../../domain/models";
import { unifiedPackageCatalog, exportContract } from "../package-catalog";
const pkg: CodePackage = {
  id: "p",
  name: "http",
  namespace: "runinator.builtin",
  latest_version: 2,
  created_at: "",
  updated_at: "",
};
const provider: ProviderMetadata = {
  name: "http",
  metadata: { credential_scopes: ["api.read"], execution_profile: "subprocess" },
  actions: [
    {
      function_name: "get",
      description: "Fetch resource",
      parameters: [{ name: "url", type: { type: "string" }, required: true, secret: false }],
      results: [{ name: "body", type: { type: "string" } }],
      credential_scopes: ["api.read"],
      authentication: { required: true, alternatives: [{ kind: "local_machine" }] },
    },
  ],
};
const entry: PackageCatalogEntry = {
  package_id: "p",
  package_name: "http",
  namespace: "runinator.builtin",
  version_id: "v2",
  version: 2,
  export_id: "e",
  export_name: "get",
  artifact_digest: "sha256:abc",
  provider,
  aliases: ["latest"],
};
describe("unified callable catalog", () => {
  it("deduplicates authoring and canonical providers while preserving runtime intrinsics", () => {
    const canonical = { ...provider, name: "packages.runinator.builtin.http" };
    const intrinsic = { ...provider, name: "std" };
    const items = unifiedPackageCatalog([pkg], [entry], [provider, canonical, intrinsic]);
    expect(items.map((item) => item.title)).toEqual(["http", "std"]);
    expect(items[0].package?.id).toBe("p");
    expect(items[1].package).toBeNull();
  });
  it("preserves unmatched intrinsic actions on a provider that also owns package exports", () => {
    const mixed = {
      ...provider,
      actions: [...provider.actions, { ...provider.actions[0], function_name: "intrinsic" }],
    };
    const items = unifiedPackageCatalog([pkg], [entry], [mixed]);
    expect(
      items.find((item) => !item.package)?.provider?.actions.map((action) => action.function_name),
    ).toEqual(["intrinsic"]);
  });
  it("searches credentials, schemas, descriptions and historical versions", () => {
    const older = {
      ...entry,
      version: 1,
      export_name: "old_export",
      provider: null,
      input: [{ name: "historical_input", type: { type: "string" } }],
    } as PackageCatalogEntry;

    for (const query of [
      "API.READ",
      "url",
      "body",
      "fetch resource",
      "local_machine",
      "historical_input",
    ]) {
      expect(
        unifiedPackageCatalog([pkg], [entry, older], [provider], query).some(
          (item) => item.package?.id === "p",
        ),
      ).toBe(true);
    }
  });
  it("uses the version-specific authentication contract", () => {
    expect(exportContract(entry).authentication).toEqual(provider.actions[0].authentication);
    expect(
      exportContract({
        ...entry,
        provider: null,
        input: [{ name: "value", type: { type: "string" } }],
      }).parameters[0],
    ).toMatchObject({ required: false, secret: false });
  });
  it("keeps an unpromoted package visible", () => {
    expect(
      unifiedPackageCatalog([{ ...pkg, latest_version: null }], [entry], []).at(0)?.package?.id,
    ).toBe("p");
  });
});
