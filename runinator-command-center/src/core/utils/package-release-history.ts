import type { PackageAlias, PackageCatalogEntry, PackageVersion } from "../domain/models";
export interface PackageReleaseHistory {
  version: PackageVersion;
  aliases: string[];
  exports: PackageCatalogEntry[];
}

export function packageReleaseHistory(
  versions: PackageVersion[],
  aliases: PackageAlias[],
  exports: PackageCatalogEntry[],
): PackageReleaseHistory[] {
  return [...versions]
    .sort((left, right) => right.version - left.version)
    .map((version) => ({
      version,
      aliases: aliases
        .filter((alias) => alias.version_id === version.id)
        .map((alias) => alias.name)
        .sort(),
      exports: exports
        .filter(
          (entry) => entry.version_id === version.id && entry.package_id === version.package_id,
        )
        .sort((left, right) => left.export_name.localeCompare(right.export_name)),
    }));
}
