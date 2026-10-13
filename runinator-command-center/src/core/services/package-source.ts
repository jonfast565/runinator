import type { PackagesApi } from "../api/ports/packages";
import { defaultApi } from "../api/ports/packages";
import type { CodePackage, PackageRuntimeSpec, PackageVersion } from "../domain/models";
import { validatePackageAlias } from "../domain/models";
import {
  createPackageSourceDraft,
  packageSourcePublication,
  removeSourceFile,
  renameSourceFile,
  sourceFile,
  updateSourceFile,
  updateSourceRuntime,
  updateSourceText,
  type PackageSourceDraft,
} from "../utils/package-source";
import { readZipEntries } from "../utils/zip";
import { errorMessage } from "../utils/format";
import { createStore } from "./event-bus";
import { archiveDigest, type PackagePublish } from "./packages";

export interface PackageSourceState {
  draft: PackageSourceDraft | null;
  loading: boolean;
  publishing: boolean;
  error: string | null;
}

export function createPackageSourceService(
  publish: (request: PackagePublish) => Promise<PackageVersion | null>,
  api: Pick<PackagesApi, "downloadPackageArtifact"> = defaultApi,
) {
  let revision = 0;
  const initial: PackageSourceState = {
    draft: null,
    loading: false,
    publishing: false,
    error: null,
  };
  const store = createStore<PackageSourceState>(initial);

  function edit(update: (draft: PackageSourceDraft) => PackageSourceDraft) {
    const state = store.getState();

    if (!state.draft || state.publishing) {
      return;
    }

    try {
      const draft = update(state.draft);
      store.setState((current) => ({ ...current, draft, error: null }));
    } catch (cause) {
      store.setState((current) => ({ ...current, error: errorMessage(cause) }));
    }
  }

  return {
    ...store,
    async open(pkg: CodePackage, version: PackageVersion) {
      const generation = ++revision;
      store.setState(() => ({ ...initial, loading: true }));

      try {
        const archive = await api.downloadPackageArtifact(version.artifact_digest);

        if (generation !== revision) {
          return;
        }

        const digest = await archiveDigest(archive);

        if (generation !== revision) {
          return;
        }

        if (digest !== version.artifact_digest) {
          throw new Error("The downloaded source does not match the published artifact digest.");
        }

        const entries = await readZipEntries(archive);

        if (generation !== revision) {
          return;
        }

        const draft = createPackageSourceDraft(pkg, version, entries);
        store.setState(() => ({ ...initial, draft }));
      } catch (cause) {
        if (generation === revision) {
          store.setState(() => ({ ...initial, error: errorMessage(cause) }));
        }
      }
    },
    setText: (name: string, text: string) => {
      edit((draft) => updateSourceText(draft, name, text));
    },
    setRuntime: (runtime: PackageRuntimeSpec) => {
      edit((draft) => updateSourceRuntime(draft, runtime));
    },
    putFiles(files: { name: string; content: Uint8Array }[]) {
      edit((draft) =>
        files.reduce(
          (current, file) => updateSourceFile(current, sourceFile(file.name, file.content)),
          draft,
        ),
      );
    },
    addFile(name: string) {
      edit((draft) => {
        if (draft.files.some((file) => file.name === name)) {
          throw new Error("A file already exists at that path.");
        }

        return updateSourceText(draft, name, "");
      });
    },
    removeFile: (name: string) => {
      edit((draft) => removeSourceFile(draft, name));
    },
    renameFile: (name: string, next: string) => {
      edit((draft) => renameSourceFile(draft, name, next));
    },
    setError(error: string) {
      store.setState((state) => ({ ...state, error }));
    },
    async publish(alias: string | null) {
      const state = store.getState();

      if (!state.draft || state.loading || state.publishing) {
        return null;
      }

      const generation = revision;
      store.setState((current) => ({ ...current, publishing: true, error: null }));

      try {
        if (alias !== null) {
          validatePackageAlias(alias);
        }

        const request = await packageSourcePublication(state.draft, alias);

        if (generation !== revision) {
          return null;
        }

        const published = await publish(request);

        if (generation !== revision) {
          return null;
        }

        store.setState((current) => ({ ...current, publishing: false }));
        return published;
      } catch (cause) {
        if (generation === revision) {
          store.setState((current) => ({
            ...current,
            publishing: false,
            error: errorMessage(cause),
          }));
        }

        return null;
      }
    },
    clear() {
      revision += 1;
      store.setState(() => initial);
    },
  };
}
