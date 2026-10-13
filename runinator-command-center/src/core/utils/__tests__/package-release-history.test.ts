import { describe, expect, it } from "vitest";
import type { PackageAlias, PackageCatalogEntry, PackageVersion } from "../../domain/models";
import { packageReleaseHistory } from "../package-release-history";
const versions: PackageVersion[] = [1, 2].map((version) => ({
  id: `v${String(version)}`,
  package_id: "p",
  version,
  runtime: { runtime: "python" },
  artifact_digest: `digest-${String(version)}`,
  created_at: `date-${String(version)}`,
}));
describe("package release history", () => {
  it("compares immutable releases, aliases and exports without mixing package or version identities", () => {
    const aliases = [{ id: "a", name: "latest", version_id: "v1", version: 1 }] as PackageAlias[];
    const exports = [
      { version_id: "v1", package_id: "p", export_name: "old" },
      { version_id: "v2", package_id: "p", export_name: "new" },
      { version_id: "v2", package_id: "other", export_name: "foreign" },
    ] as PackageCatalogEntry[];
    const history = packageReleaseHistory(versions, aliases, exports);
    expect(
      history.map((row) => [
        row.version.version,
        row.aliases,
        row.exports.map((entry) => entry.export_name),
        row.version.artifact_digest,
      ]),
    ).toEqual([
      [2, [], ["new"], "digest-2"],
      [1, ["latest"], ["old"], "digest-1"],
    ]);
    expect(versions.map((version) => version.version)).toEqual([1, 2]);
  });
});
