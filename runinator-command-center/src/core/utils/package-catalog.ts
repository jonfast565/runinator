import type {
  ActionMetadata,
  CodePackage,
  PackageCatalogEntry,
  ProviderMetadata,
} from "../domain/models";
import { qualifiedPackageName } from "../domain/models";
import { searchProviderCatalog, summarizeProviderCatalog } from "./provider-catalog";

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

    const preferredVersion =
      pkg.latest_version ??
      [...exports].sort((left, right) => right.version - left.version).at(0)?.version;
    const current = exports.find((entry) => entry.version === preferredVersion);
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

    if (
      !actions.length &&
      (provider.actions.length ||
        items.some(
          (item) =>
            item.package &&
            (item.title === provider.name ||
              `packages.${qualifiedPackageName(item.package)}` === provider.name),
        ))
    ) {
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

  return searchPackageCatalog(
    items.sort((left, right) => left.title.localeCompare(right.title)),
    query,
  ).map((match) => match.item);
}

export interface PackageCallable {
  id: string;
  action: ActionMetadata;
  provider: ProviderMetadata;
  entry: PackageCatalogEntry | null;
  version: number | null;
}
export interface PackageCatalogMatch {
  item: PackageCatalogItem;
  callables: PackageCallable[];
}

export function preferredPackageVersion(item: PackageCatalogItem): number | null {
  return (
    item.package?.latest_version ??
    [...item.exports].sort((left, right) => right.version - left.version).at(0)?.version ??
    null
  );
}

export function packageCallables(
  item: PackageCatalogItem,
  version = preferredPackageVersion(item),
): PackageCallable[] {
  if (!item.package) {
    return (item.provider?.actions ?? []).map((action) => ({
      id: `${item.id}.${action.function_name}`,
      action,
      provider: item.provider ?? {
        name: item.title,
        actions: [],
        metadata: { credential_scopes: [] },
      },
      entry: null,
      version: null,
    }));
  }

  return item.exports
    .filter((entry) => version === null || entry.version === version)
    .map((entry) => ({
      id: entry.export_id,
      action: exportContract(entry),
      provider: entry.provider ?? {
        name: `packages.${qualifiedPackageName({ namespace: entry.namespace, name: entry.package_name })}`,
        actions: [],
        metadata: { credential_scopes: [] },
      },
      entry,
      version: entry.version,
    }));
}

export function packageVersionProvider(
  item: PackageCatalogItem,
  version = preferredPackageVersion(item),
): ProviderMetadata {
  const callables = packageCallables(item, version);
  const provider = callables.at(0)?.provider ?? item.provider;
  return {
    name: provider?.name ?? item.title,
    metadata: provider?.metadata ?? { credential_scopes: [] },
    actions: callables.map((callable) => callable.action),
  };
}

export function searchPackageCatalog(
  items: PackageCatalogItem[],
  query: string,
): PackageCatalogMatch[] {
  const needle = query.trim().toLocaleLowerCase();
  return items.flatMap((item) => {
    if (!needle) {
      return [{ item, callables: packageCallables(item) }];
    }

    const packageMatches = [
      item.title,
      item.package ? qualifiedPackageName(item.package) : "",
      item.package?.description ?? "",
    ].some((text) => text.toLocaleLowerCase().includes(needle));
    const preferred = preferredPackageVersion(item);
    const callables = packageCallables(item, null)
      .filter(
        (callable) =>
          packageMatches ||
          [
            `${callable.provider.name}.${callable.action.function_name}`,
            item.package
              ? `packages.${qualifiedPackageName(item.package)}.${callable.action.function_name}`
              : "",
          ].some((reference) => reference.toLocaleLowerCase().includes(needle)) ||
          searchProviderCatalog([{ ...callable.provider, actions: [callable.action] }], needle)
            .length > 0,
      )
      .sort(
        (left, right) =>
          Number(right.version === preferred) - Number(left.version === preferred) ||
          (right.version ?? 0) - (left.version ?? 0) ||
          left.action.function_name.localeCompare(right.action.function_name),
      );
    const metadataMatches =
      item.provider &&
      searchProviderCatalog([{ ...item.provider, actions: [] }], needle).length > 0;
    return packageMatches || callables.length || metadataMatches ? [{ item, callables }] : [];
  });
}

export function summarizePackageCatalog(matches: PackageCatalogMatch[]) {
  const providers = matches.flatMap((match) =>
    match.callables.length
      ? match.callables.map((callable) => ({ ...callable.provider, actions: [callable.action] }))
      : match.item.provider
        ? [match.item.provider]
        : [],
  );
  const summary = summarizeProviderCatalog(providers);
  return {
    packages: matches.filter((match) => match.item.package).length,
    versionedPackages: matches.filter(
      (match) =>
        match.item.package &&
        (match.item.package.latest_version != null || match.item.exports.length > 0),
    ).length,
    callables: summary.actions,
    credentialScopes: summary.credentialScopes,
  };
}

export function resolvePackageFocus(
  items: PackageCatalogItem[],
  provider: string,
  action = "",
): { item: PackageCatalogItem; callable: PackageCallable | null } | null {
  for (const item of items) {
    const preferred = preferredPackageVersion(item);
    const callables = packageCallables(item, null).sort(
      (left, right) =>
        Number(right.version === preferred) - Number(left.version === preferred) ||
        (right.version ?? 0) - (left.version ?? 0),
    );
    const callable = callables.find(
      (callable) =>
        (!action || callable.action.function_name === action) &&
        (callable.provider.name === provider ||
          (item.package && `packages.${qualifiedPackageName(item.package)}` === provider)),
    );

    if (callable) {
      return { item, callable: action ? callable : null };
    }

    if (
      !action &&
      (item.title === provider ||
        item.provider?.name === provider ||
        (item.package && `packages.${qualifiedPackageName(item.package)}` === provider))
    ) {
      return { item, callable: null };
    }
  }

  return null;
}
