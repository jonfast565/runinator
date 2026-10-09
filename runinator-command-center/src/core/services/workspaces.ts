import { defaultServiceTimers, type ServiceTimers } from "./service-timers";
import { defaultApi, type WorkspacesApi } from "../api/ports/workspaces";

import type {
  DurableWorkspace,
  WorkspaceSnapshot,
  WorkspaceDirectory,
  WorkspaceDiff,
  WorkspaceTransfer,
} from "../domain/models/workspaces";
import { createDirectoryLoader, emptyDirectories } from "./workspace-directories";
import { createStore } from "./event-bus";

export function createWorkspacesService(
  api: WorkspacesApi = defaultApi,
  timers: ServiceTimers = defaultServiceTimers,
) {
  const store = createStore({
    items: [] as DurableWorkspace[],
    selected: null as DurableWorkspace | null,
    versions: [] as WorkspaceSnapshot[],
    pinnedSnapshot: null as WorkspaceSnapshot | null,
    directory: null as WorkspaceDirectory | null,
    directories: emptyDirectories(),
    results: null as WorkspaceDirectory | null,
    preview: "",
    diff: null as WorkspaceDiff | null,
    transfer: null as WorkspaceTransfer | null,
  });
  const directories = createDirectoryLoader(api, (directories, path) => {
    store.setState((current) => ({
      ...current,
      directories,
      directory: directories[path] ?? null,
    }));
  });
  let listGeneration = 0;
  let detailGeneration = 0;
  let resultsGeneration = 0;
  let previewGeneration = 0;
  let diffGeneration = 0;
  let activeVersion = "";

  function activate(workspace: string, version: number) {
    const next = `${workspace}:${String(version)}`;

    if (next === activeVersion) {
      return;
    }

    activeVersion = next;
    const snapshot =
      store.getState().versions.find((item) => item.version === version) ??
      (store.getState().pinnedSnapshot?.version === version
        ? store.getState().pinnedSnapshot
        : null);
    directories.reset(snapshot?.revision_id ?? "");
    resultsGeneration++;
    previewGeneration++;
    diffGeneration++;
    store.setState((current) => ({
      ...current,
      directory: null,
      results: null,
      preview: "",
      diff: null,
    }));
  }

  async function waitForTransfer(
    job: WorkspaceTransfer,
    generation: number,
    label: string,
  ): Promise<WorkspaceTransfer | null> {
    while (generation === detailGeneration) {
      store.setState((current) => ({ ...current, transfer: job }));

      if (job.state === "ready") {
        return job;
      }

      if (["failed", "cancelled"].includes(job.state)) {
        throw new Error(job.error ?? `${label} ${job.state}`);
      }

      await new Promise<void>((resolve) => timers.setTimeout(resolve, 1500));

      if (generation !== detailGeneration) {
        return null;
      }

      job = await api.fetchWorkspaceTransfer(job.id);
    }

    return null;
  }

  return {
    ...store,
    async refresh(offset = 0) {
      directories.reset();
      const token = ++listGeneration;
      const items = await api.fetchDurableWorkspaces(offset).catch((error: unknown) => {
        if (token === listGeneration) {
          throw error;
        }

        return null;
      });

      if (items === null) {
        return;
      }

      if (token === listGeneration) {
        store.setState((current) => ({ ...current, items }));
      }
    },
    async select(selected: DurableWorkspace | null, offset = 0, pinned: number | null = null) {
      activeVersion = "";
      directories.reset();
      const token = ++detailGeneration;
      diffGeneration++;
      resultsGeneration++;
      previewGeneration++;
      store.setState((current) => ({
        ...current,
        selected,
        versions: [],
        pinnedSnapshot: null,
        directory: null,
        results: null,
        preview: "",
        diff: null,
      }));

      if (!selected) {
        return;
      }

      const versions = await api
        .fetchWorkspaceVersions(selected.id, offset)
        .catch((error: unknown) => {
          if (token === detailGeneration) {
            throw error;
          }

          return null;
        });

      if (versions === null) {
        return;
      }

      let pinnedSnapshot: WorkspaceSnapshot | null = null;

      if (pinned !== null && !versions.some((snapshot) => snapshot.version === pinned)) {
        pinnedSnapshot = await api
          .fetchWorkspaceSnapshot(selected.id, pinned)
          .catch((error: unknown) => {
            if (token === detailGeneration) {
              throw error;
            }

            return null;
          });
      }

      if (token === detailGeneration) {
        store.setState((current) => ({ ...current, versions, pinnedSnapshot }));
      }
    },
    async browse(
      workspace: string,
      version: number,
      path = "",
      cursor: string | null = null,
      results = false,
    ) {
      activate(workspace, version);

      if (!results) {
        return directories.load(workspace, version, path);
      }

      const token = ++resultsGeneration;
      previewGeneration++;
      store.setState((current) => ({
        ...current,
        results: null,
        preview: "",
      }));
      const page = await api
        .fetchWorkspaceDirectory(workspace, version, path, cursor, results)
        .catch((error: unknown) => {
          if (token === resultsGeneration) {
            throw error;
          }

          return null;
        });

      if (page === null) {
        return;
      }

      if (token === resultsGeneration) {
        store.setState((current) => ({ ...current, results: page }));
      }
    },
    async expandDirectory(workspace: string, version: number, path: string) {
      activate(workspace, version);
      return directories.load(workspace, version, path, true);
    },
    collapseDirectory(path: string) {
      directories.collapse(path);
    },
    async compare(workspace: string, before: number, after: number, cursor: string | null = null) {
      activate(workspace, after);
      const token = ++diffGeneration;
      store.setState((current) => ({ ...current, diff: null }));
      const diff = await api
        .fetchWorkspaceDiff(workspace, before, after, cursor)
        .catch((error: unknown) => {
          if (token === diffGeneration) {
            throw error;
          }

          return null;
        });

      if (diff === null) {
        return;
      }

      if (token === diffGeneration) {
        store.setState((current) => ({ ...current, diff }));
      }
    },
    async previewFile(workspace: string, version: number, path: string, result = false) {
      activate(workspace, version);
      const token = ++previewGeneration;
      store.setState((current) => ({ ...current, preview: "" }));
      const preview = await api
        .previewWorkspaceFile(workspace, version, path, result)
        .catch((error: unknown) => {
          if (token === previewGeneration) {
            throw error;
          }

          return null;
        });

      if (preview === null) {
        return;
      }

      if (token === previewGeneration) {
        store.setState((current) => ({ ...current, preview }));
      }
    },
    clearPreview() {
      previewGeneration++;
      store.setState((current) => ({ ...current, preview: "" }));
    },
    async remove(id: string, version: number | null = null) {
      await api.deleteDurableWorkspace(id, version);
      directories.reset();
    },
    async download(workspace: string, version: number, path: string | null = null, result = false) {
      if (path !== null) {
        return api.downloadWorkspaceVersion(workspace, version, path, result);
      }

      const generation = detailGeneration;
      const job = await waitForTransfer(
        await api.createWorkspaceTransfer(workspace, version),
        generation,
        "Export",
      );
      return job ? api.downloadWorkspaceVersion(workspace, version, null, false, job.id) : null;
    },
    async importArchive(key: string, file: File | null) {
      const generation = detailGeneration;
      const job = await api.importWorkspaceArchive(key, file);

      if (!job) {
        return;
      }

      await waitForTransfer(job, generation, "Import");
    },
    async cancelTransfer() {
      const job = store.getState().transfer;

      if (job) {
        await api.cancelWorkspaceTransfer(job.id);
      }
    },
    clear() {
      activeVersion = "";
      directories.reset();
      listGeneration++;
      detailGeneration++;
      diffGeneration++;
      resultsGeneration++;
      previewGeneration++;
      store.setState(() => ({
        items: [],
        selected: null,
        versions: [],
        pinnedSnapshot: null,
        directory: null,
        directories: emptyDirectories(),
        results: null,
        preview: "",
        diff: null,
        transfer: null,
      }));
    },
  };
}
