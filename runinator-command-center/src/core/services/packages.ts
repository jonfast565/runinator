import { createZip, readZipEntries } from "../utils/zip";
import { errorMessage } from "../utils/format";
import { defaultApi, type PackagesApi } from "../api/ports/packages";

import type {
  PackageCatalogEntry,
  PackageWorkerPreparation,
  PackageManifest,
  CodePackage,
  PackageDetail,
  PackageVersion,
} from "../domain/models";
import { publishRequest, qualifiedPackageName, validateManifest } from "../domain/models";
import { createStore } from "./event-bus";
import type { AppService } from "./app";
import type { ConfirmContext } from "./operation-context";

/// what a publish uploads: an already-built archive and the manifest that describes it.
export interface PackagePublish {
  manifest: PackageManifest;
  archive: ArrayBuffer;
  /// an alias to move instead of the manifest's, or `null` to move none.
  alias?: string | null;
}

export interface PackagesState {
  packages: CodePackage[];
  selectedPackage: PackageDetail | null;
  // every published export of every version, which is what a workflow author browses.
  catalog: PackageCatalogEntry[];
  preparations: PackageWorkerPreparation[];
  preparationError: string | null;
  refreshError: string | null;
  detailError: string | null;
}

export function createPackagesService(
  app: AppService,
  api: PackagesApi = defaultApi,
  onCatalogRefreshed?: () => Promise<void>,
) {
  let refreshRevision = 0;
  let selectionRevision = 0;
  let preparationRevision = 0;
  let scopeRevision = 0;
  const store = createStore<PackagesState>({
    packages: [],
    selectedPackage: null,
    catalog: [],
    preparations: [],
    preparationError: null,
    refreshError: null,
    detailError: null,
  });

  const service = {
    ...store,
    async refreshPackages() {
      const revision = ++refreshRevision;
      const selectionAtStart = selectionRevision;
      const [packageResult, catalogResult] = await Promise.allSettled([
        app.runOperation("Refreshing packages", api.fetchPackages),
        app.runOperation("Refreshing package catalog", api.fetchPackageCatalog),
      ]);
      const previous = store.getState();
      const packages =
        packageResult.status === "fulfilled" ? packageResult.value : previous.packages;
      const catalog = catalogResult.status === "fulfilled" ? catalogResult.value : previous.catalog;
      const failure = [packageResult, catalogResult].find((result) => result.status === "rejected");
      const refreshError = failure?.status === "rejected" ? errorMessage(failure.reason) : null;

      if (revision !== refreshRevision) {
        return;
      }

      const selectedId = store.getState().selectedPackage?.id;
      store.setState((state) => ({ ...state, packages, catalog, refreshError }));

      if (catalogResult.status === "fulfilled") {
        await onCatalogRefreshed?.();
      }

      if (revision !== refreshRevision || selectionAtStart !== selectionRevision) {
        return;
      }

      // keep the selection pointed at the same package across a refresh, so publishing does not
      // move what the reader is looking at.
      const stillThere = packages.find((pkg) => pkg.id === selectedId) ?? packages.at(0);

      if (stillThere) {
        await service.selectPackage(stillThere);
        return;
      }

      await service.selectPackage(null);
    },
    async selectPackage(pkg: CodePackage | null) {
      const revision = ++selectionRevision;
      preparationRevision += 1;
      store.setState((state) => ({
        ...state,
        selectedPackage: null,
        preparations: [],
        preparationError: null,
        detailError: null,
      }));

      if (!pkg) {
        store.setState((state) => ({ ...state, selectedPackage: null }));
        return;
      }

      try {
        const detail = await app.runOperation("Loading code package", () =>
          api.fetchPackage(qualifiedPackageName(pkg)),
        );

        if (revision !== selectionRevision) {
          return;
        }

        store.setState((state) => ({ ...state, selectedPackage: detail, detailError: null }));
      } catch (error) {
        if (revision !== selectionRevision) {
          return;
        }

        store.setState((state) => ({ ...state, detailError: errorMessage(error) }));
      }
    },
    // publishing from an archive the operator built. `runinatorctl packages publish` archives a
    // directory itself, deterministically; a browser has no working tree to archive, so the zip
    // arrives already made and is addressed by the digest of exactly those bytes.
    async publish({ manifest, archive, alias }: PackagePublish): Promise<PackageVersion | null> {
      const scope = scopeRevision;

      function requirePublishScope() {
        if (scope !== scopeRevision) {
          throw new Error("The package scope changed. Reopen the package before publishing.");
        }
      }

      if (manifest.runtime.runtime.startsWith("python")) {
        const entries = await readZipEntries(archive);
        requirePublishScope();
        const decoder = new TextDecoder("utf-8", { fatal: true });
        const sources = Object.fromEntries(
          entries
            .filter(
              (entry) => entry.name.endsWith(".py") && !entry.name.startsWith("runinator_sdk/"),
            )
            .map((entry) => [entry.name, decoder.decode(entry.content)]),
        );
        const regenerated = await app.runOperation("Regenerating Python schemas", () =>
          api.regeneratePackageSchema({ manifest, sources }),
        );
        requirePublishScope();
        manifest = regenerated.manifest;
        const files = new Map(
          entries
            .filter(
              (entry) =>
                !entry.name.split("/").includes("__pycache__") &&
                !entry.name.endsWith(".pyc") &&
                !entry.name.endsWith(".pyo"),
            )
            .map((entry) => [entry.name, entry.content as string | Uint8Array]),
        );
        files.set("runinator-package.json", `${JSON.stringify(manifest, null, 2)}\n`);

        for (const [name, content] of Object.entries(regenerated.sdk_sources)) {
          files.set(name, content);
        }

        archive = await createZip(
          [...files]
            .sort(([a], [b]) => a.localeCompare(b))
            .map(([name, content]) => ({ name, content })),
          { deterministic: true },
        ).arrayBuffer();
        requirePublishScope();
      }

      validateManifest(manifest);
      const digest = await archiveDigest(archive);
      requirePublishScope();
      const request = publishRequest(manifest, digest);

      if (alias !== undefined) {
        request.alias = alias;
      }

      const published = await app.runOperation(
        `Publishing ${qualifiedPackageName(manifest)}`,
        async () => {
          // the server keeps the bytes only if it does not already hold that digest, so republishing
          // unchanged code is a no-op rather than a second copy.
          await api.uploadPackageArtifact(digest, archive);
          requirePublishScope();
          return api.publishPackageVersion(request);
        },
      );
      requirePublishScope();
      app.setStatus(
        `Published ${qualifiedPackageName(manifest)} version ${String(published.version)}`,
      );
      await service.refreshPackages();
      return published;
    },
    async restore(packageName: string) {
      await app.runOperation("Restoring code package", () => api.restorePackage(packageName));
      app.setStatus(`Restored ${packageName}`);
      await service.refreshPackages();
    },
    async refreshPreparations() {
      const pkg = store.getState().selectedPackage;

      if (!pkg) {
        return;
      }

      const revision = ++preparationRevision;
      const selection = selectionRevision;

      try {
        const preparations = await api.fetchPackagePreparations(qualifiedPackageName(pkg));

        if (revision !== preparationRevision || selection !== selectionRevision) {
          return;
        }

        store.setState((state) => ({ ...state, preparations, preparationError: null }));
      } catch (error) {
        if (revision !== preparationRevision || selection !== selectionRevision) {
          return;
        }

        store.setState((state) => ({ ...state, preparationError: errorMessage(error) }));
      }
    },
    clearPackages() {
      scopeRevision += 1;
      refreshRevision += 1;
      selectionRevision += 1;
      preparationRevision += 1;
      store.setState(() => ({
        packages: [],
        selectedPackage: null,
        catalog: [],
        preparations: [],
        preparationError: null,
        refreshError: null,
        detailError: null,
      }));
    },
    // promotion is the one mutable act on a published package: it changes what *new* calls resolve
    // to and nothing else, because a compiled workflow recorded the version it was built against.
    async promote(alias: string, version: number) {
      const pkg = store.getState().selectedPackage;

      if (!pkg) {
        app.setError("No code package selected");
        return;
      }

      const response = await app.runOperation(`Moving ${alias}`, () =>
        api.setPackageAlias(qualifiedPackageName(pkg), alias, version),
      );
      app.setStatus(`Alias ${alias} now points at version ${String(version)}`);
      await service.refreshPackages();
      return response;
    },
    async removeAlias(alias: string, confirm: ConfirmContext) {
      const pkg = store.getState().selectedPackage;

      if (!pkg) {
        app.setError("No code package selected");
        return;
      }

      if (!confirm.confirm(`Delete the alias "${alias}"? The version it names is untouched.`)) {
        return;
      }

      await app
        .runOperation("Deleting alias", () =>
          api.deletePackageAlias(qualifiedPackageName(pkg), alias),
        )
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      await service.refreshPackages();
    },
    async removeSelected(confirm: ConfirmContext) {
      const pkg = store.getState().selectedPackage;

      if (!pkg) {
        app.setError("No code package selected");
        return;
      }

      const name = qualifiedPackageName(pkg);

      // archiving hides authoring while retaining immutable versions used by pinned workflows.
      if (
        !confirm.confirm(
          `Archive "${name}"? It will disappear from the authoring catalog; existing pinned workflows retain their versions.`,
        )
      ) {
        return;
      }

      await app
        .runOperation("Deleting code package", () => api.deletePackage(name))
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      await service.refreshPackages();
    },
  };

  return service;
}

export type PackagesService = ReturnType<typeof createPackagesService>;

/// `sha256:<hex>` of the archive, which is the address the platform stores it under.
///
/// computed here rather than taken from the caller: a digest that did not come from these exact
/// bytes would publish a version pinned to something else entirely.
export async function archiveDigest(archive: ArrayBuffer): Promise<string> {
  const hashed = await crypto.subtle.digest("SHA-256", archive);
  const hex = [...new Uint8Array(hashed)]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("");
  return `sha256:${hex}`;
}
