import type {
  ActionMetadata,
  CodePackage,
  PackageCatalogEntry,
  ProviderMetadata,
} from "../domain/models";
import { qualifiedPackageName } from "../domain/models";
import { searchProviderCatalog } from "./provider-catalog";

export interface PackageCatalogItem {
  id: string;
  title: string;
  package: CodePackage | null;
  provider: ProviderMetadata | null;
  exports: PackageCatalogEntry[];
}

export function exportContract(entry: PackageCatalogEntry): ActionMetadata {
  return (
    entry.provider?.actions.find((action) => action.function_name === entry.export_name) ?? {
      function_name: entry.export_name,
      description: entry.description,
      parameters: (entry.input ?? []).map((parameter) => ({
        ...parameter,
        required: parameter.required ?? false,
        secret: parameter.secret ?? false,
      })),
      results: entry.output ?? [],
      credential_scopes: [],
    }
  );
}

export function unifiedPackageCatalog(
  packages: CodePackage[],
  catalog: PackageCatalogEntry[],
  providers: ProviderMetadata[],
  query = "",
): PackageCatalogItem[] {
  const covered = new Set<string>();
  const items = packages.map((pkg): PackageCatalogItem => {
    const exports = catalog.filter((entry) => entry.package_id === pkg.id);

    for (const entry of exports) {
      covered.add(`packages.${qualifiedPackageName(pkg)}.${entry.export_name}`);

      if (entry.provider) {
        covered.add(`${entry.provider.name}.${entry.export_name}`);
      }
    }

    const current = exports.find((entry) => entry.version === pkg.latest_version);
    const provider = current?.provider ?? null;
    return {
      id: pkg.id,
      title: provider?.name ?? qualifiedPackageName(pkg),
      package: pkg,
      provider,
      exports,
    };
  });

  for (const provider of providers) {
    const actions = provider.actions.filter(
      (action) => !covered.has(`${provider.name}.${action.function_name}`),
    );

    if (!actions.length) {
      continue;
    }

    items.push({
      id: `runtime:${provider.name}`,
      title: provider.name,
      package: null,
      provider: { ...provider, actions },
      exports: [],
    });
  }

  const needle = query.trim().toLocaleLowerCase();
  return items
    .filter((item) => {
      if (!needle) {
        return true;
      }

      const contracts = item.exports.map((entry) => ({
        name:
          entry.provider?.name ??
          `packages.${qualifiedPackageName({ namespace: entry.namespace, name: entry.package_name })}`,
        actions: [exportContract(entry)],
        metadata: entry.provider?.metadata ?? { credential_scopes: [] },
      }));
      return (
        [
          item.title,
          item.package ? qualifiedPackageName(item.package) : "",
          item.package?.description ?? "",
        ].some((text) => text.toLocaleLowerCase().includes(needle)) ||
        searchProviderCatalog([...contracts, ...(item.provider ? [item.provider] : [])], needle)
          .length > 0
      );
    })
    .sort((left, right) => left.title.localeCompare(right.title));
}
