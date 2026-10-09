import { errorMessage } from "../utils/format";
import { delay } from "../console/wait";
import { defaultServiceTimers, type ServiceTimers } from "./service-timers";
import { defaultApi, type ConsoleSessionsApi } from "../api/ports/console-sessions";

import type { ConsoleCell, ConsoleSession, ConsoleSessionDetail } from "../domain/models";
import { isCellPending } from "../domain/models";
import { createStore } from "./event-bus";
import type { AppService } from "./app";
import type { ConfirmContext } from "./operation-context";

export interface ConsoleState {
  sessions: ConsoleSession[];
  activeSession: ConsoleSessionDetail | null;
  // cells whose scratch run is still in flight, so the view can show them as busy without
  // re-deriving that from status strings.
  pendingCellIds: string[];
}

/// how often a cell waiting on a scratch run is re-read.
const POLL_INTERVAL_MS = 1000;
/// how long that polling continues before giving up and leaving the cell for a manual refresh.
/// bounded so a wedged run cannot leave a timer running for the life of the tab.
const POLL_TIMEOUT_MS = 5 * 60 * 1000;

export function createConsoleService(
  app: AppService,
  api: ConsoleSessionsApi = defaultApi,
  timers: ServiceTimers = defaultServiceTimers,
) {
  const store = createStore<ConsoleState>({
    sessions: [],
    activeSession: null,
    pendingCellIds: [],
  });

  let sessionRevision = 0;
  const following = new Map<string, AbortController>();

  function stopFollowing(cellId?: string) {
    for (const [id, controller] of following) {
      if (cellId !== undefined && cellId !== id) {
        continue;
      }

      following.delete(id);
      controller.abort();
      markPending(id, false);
    }
  }

  function markPending(cellId: string, pending: boolean) {
    store.setState((state) => ({
      ...state,
      pendingCellIds: pending
        ? [...new Set([...state.pendingCellIds, cellId])]
        : state.pendingCellIds.filter((id) => id !== cellId),
    }));
  }

  function replaceCell(cell: ConsoleCell) {
    store.setState((state) => {
      if (!state.activeSession) {
        return state;
      }

      const cells = (state.activeSession.cells ?? []).map((existing) =>
        existing.id === cell.id ? cell : existing,
      );
      return { ...state, activeSession: { ...state.activeSession, cells } };
    });
  }

  // follow one cell's scratch run to a terminal state. re-reading is what settles it: the backend
  // attributes the finished run back to the cell when asked, so a poll never shows `running`
  // forever — but the poll is still bounded, since a wedged run must not leave a timer behind.
  async function followCell(cellId: string) {
    if (store.getState().pendingCellIds.includes(cellId)) {
      return;
    }

    const controller = new AbortController();
    following.set(cellId, controller);
    markPending(cellId, true);
    const deadline = Date.now() + POLL_TIMEOUT_MS;

    try {
      while (Date.now() < deadline) {
        await delay(POLL_INTERVAL_MS, controller.signal, timers);

        if (following.get(cellId) !== controller) {
          return;
        }

        const cell = await api.fetchConsoleCell(cellId).catch(() => null);

        if (!cell || following.get(cellId) !== controller) {
          return;
        }

        replaceCell(cell);

        if (!isCellPending(cell)) {
          // the scope may have gained a binding, so the session is re-read once at the end rather
          // than on every tick.
          await service.refreshActiveSession();
          return;
        }
      }
    } finally {
      if (following.get(cellId) === controller) {
        following.delete(cellId);
        markPending(cellId, false);
      }
    }
  }

  const service = {
    ...store,
    isPending(cellId: string): boolean {
      return store.getState().pendingCellIds.includes(cellId);
    },
    async refreshSessions() {
      const sessions = await app
        .runOperation("Refreshing console sessions", api.fetchConsoleSessions)
        .catch(() => []);
      store.setState((state) => ({ ...state, sessions }));

      const activeId = store.getState().activeSession?.id;
      const next = sessions.find((session) => session.id === activeId) ?? sessions.at(0);

      if (next) {
        await service.openSession(next.id);
        return;
      }

      store.setState((state) => ({ ...state, activeSession: null }));
    },
    async refreshActiveSession() {
      const activeId = store.getState().activeSession?.id;

      if (!activeId) {
        return;
      }

      const revision = sessionRevision;
      const detail = await api.fetchConsoleSession(activeId).catch(() => null);

      if (
        detail &&
        revision === sessionRevision &&
        activeId === store.getState().activeSession?.id
      ) {
        store.setState((state) => ({ ...state, activeSession: detail }));
      }
    },
    async openSession(sessionId: string) {
      const revision = ++sessionRevision;
      const detail = await app
        .runOperation("Opening console session", () => api.fetchConsoleSession(sessionId))
        .catch(() => null);

      if (revision !== sessionRevision) {
        return;
      }

      if (store.getState().activeSession?.id !== sessionId) {
        stopFollowing();
      }

      store.setState((state) => ({ ...state, activeSession: detail }));

      // a session reopened while a cell was still running picks the follow back up, so a reload
      // does not strand a cell showing `running` with nothing watching it.
      for (const cell of detail?.cells ?? []) {
        if (isCellPending(cell)) {
          void followCell(cell.id);
        }
      }
    },
    async newSession(name?: string) {
      const session = await app.runOperation("Creating console session", () =>
        api.createConsoleSession(name),
      );
      await service.refreshSessions();
      await service.openSession(session.id);
      return session;
    },
    async renameSession(sessionId: string, name: string) {
      await app.runOperation("Renaming console session", () =>
        api.renameConsoleSession(sessionId, name),
      );
      await service.refreshSessions();
    },
    async clearSession(sessionId: string, confirm: ConfirmContext): Promise<boolean> {
      if (!confirm.confirm("Clear this session's cells, variables, and function library?")) {
        return false;
      }

      try {
        await app.runOperation("Clearing console session", () =>
          api.clearConsoleSession(sessionId),
        );
      } catch (error) {
        app.setError(errorMessage(error));
        return false;
      }

      if (store.getState().activeSession?.id === sessionId) {
        stopFollowing();
      }

      // Make the reset immediate, including while a deleted running cell's poll is winding down.
      // The re-read below supplies the authoritative session timestamps and empty collections.
      store.setState((state) => {
        if (state.activeSession?.id !== sessionId) {
          return state;
        }

        return {
          ...state,
          activeSession: {
            ...state.activeSession,
            cells: [],
            bindings: [],
            functions: [],
          },
          pendingCellIds: [],
        };
      });
      await service.refreshSessions();
      return true;
    },
    async removeSession(sessionId: string, confirm: ConfirmContext): Promise<boolean> {
      if (!confirm.confirm("Delete this console session, its cells, and its scope?")) {
        return false;
      }

      try {
        await app.runOperation("Deleting console session", () =>
          api.deleteConsoleSession(sessionId),
        );
      } catch (error) {
        app.setError(errorMessage(error));
        return false;
      }

      if (store.getState().activeSession?.id === sessionId) {
        stopFollowing();
      }

      store.setState((state) =>
        state.activeSession?.id === sessionId ? { ...state, activeSession: null } : state,
      );
      await service.refreshSessions();
      return true;
    },
    // returns the created cell so a caller that means to run it immediately — the terminal does —
    // does not have to find it again in the refreshed session.
    async addCell(source: string, label?: string | null): Promise<ConsoleCell | null> {
      const sessionId = store.getState().activeSession?.id;

      if (!sessionId) {
        app.setError("No console session open");
        return null;
      }

      const cell = await app.runOperation("Adding cell", () =>
        api.createConsoleCell(sessionId, source, label),
      );
      await service.refreshActiveSession();
      return cell;
    },
    async editCell(cellId: string, source: string, label?: string | null) {
      const cell = await app.runOperation("Saving cell", () =>
        api.updateConsoleCell(cellId, source, label),
      );
      replaceCell(cell);
    },
    async removeCell(cellId: string, confirm: ConfirmContext) {
      if (!confirm.confirm("Delete this cell and the binding it produced?")) {
        return;
      }

      await app
        .runOperation("Deleting cell", () => api.deleteConsoleCell(cellId))
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      await service.refreshActiveSession();
    },
    async runCell(cellId: string) {
      const cell = await app.runOperation("Running cell", () => api.runConsoleCell(cellId));
      replaceCell(cell);

      // a pure cell has already settled by the time this returns; only an effectful one needs
      // following. That difference is why the UI does not poll for the
      // common case.
      if (isCellPending(cell)) {
        void followCell(cell.id);
      } else {
        await service.refreshActiveSession();
      }

      return cell;
    },
    async cancelCell(cellId: string) {
      await app.runOperation("Canceling cell", () => api.cancelConsoleCell(cellId));
      stopFollowing(cellId);
      await service.refreshActiveSession();
    },
    async replayCell(cellId: string) {
      const cell = await app.runOperation("Replaying cell", () => api.replayConsoleCell(cellId));
      replaceCell(cell);

      if (isCellPending(cell)) {
        void followCell(cell.id);
      } else {
        await service.refreshActiveSession();
      }

      return cell;
    },
    clearConsole() {
      stopFollowing();
      sessionRevision++;
      store.setState(() => ({ sessions: [], activeSession: null, pendingCellIds: [] }));
    },
  };

  return service;
}

export type ConsoleService = ReturnType<typeof createConsoleService>;
