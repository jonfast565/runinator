import { onBeforeUnmount, watch } from "vue";
import { endpointForTab, isResourceTab, useAppStore } from "../../ui/adapters/pinia/app";
import { useExecutionProfilesStore } from "../../ui/adapters/pinia/executionProfiles";
import { useAuthStore } from "../../ui/adapters/pinia/auth";
import { useNotificationsStore } from "../../ui/adapters/pinia/notifications";
import { useSchedulesStore } from "../../ui/adapters/pinia/schedules";
import { usePipelineRunsStore } from "../../ui/adapters/pinia/pipeline-runs";
import { useResourcesStore } from "../../ui/adapters/pinia/resources";
import { useWorkflowsStore } from "../../ui/adapters/pinia/workflows";
import { useOrchestrationsStore } from "../../ui/adapters/pinia/orchestrations";
import { useMissionsStore } from "../../ui/adapters/pinia/missions";
import { createEventStreamRouter } from "../../core/realtime/event-router";
import { EventStreamClient } from "../../core/realtime/event-stream-client";

export function useEventStream() {
  const app = useAppStore();
  const workflows = useWorkflowsStore();
  const resources = useResourcesStore();
  const notifications = useNotificationsStore();
  const schedules = useSchedulesStore();
  const pipelineRuns = usePipelineRunsStore();
  const orchestrations = useOrchestrationsStore();
  const missions = useMissionsStore();
  const auth = useAuthStore();
  const executionProfiles = useExecutionProfilesStore();

  function refreshExecutionProfilesIfActive() {
    if (app.activeTab === "ExecutionProfiles") {
      executionProfiles.scheduleCollectionStatusRefresh();
    }
  }

  function refreshResourcesIfActive() {
    if (!isResourceTab(app.activeTab)) {
      return;
    }

    const endpoint = endpointForTab(app.activeTab);

    if (endpoint) {
      void resources.refreshResourcesFor(endpoint);
    }
  }

  function refreshActiveState() {
    if (app.activeTab === "Missions") {
      void missions.refresh();
    }

    if (app.activeTab === "Workflows" && !workflows.isDirty) {
      void workflows.refreshWorkflows();
    }

    if (app.activeTab === "Runs") {
      void workflows.fetchRecentWorkflowRuns({ background: true });
    }

    if (workflows.selectedWorkflowRunId) {
      void workflows.fetchWorkflowRunDetail(workflows.selectedWorkflowRunId, true);
    }

    if (app.activeTab === "Notifications") {
      void notifications.refreshNotifications();
    }

    if (app.activeTab === "PipelineRuns") {
      void pipelineRuns.refresh();
    }

    if (app.activeTab === "Orchestrations") {
      void orchestrations.refresh();
      void orchestrations.refreshAdapters();
    }

    refreshExecutionProfilesIfActive();
    refreshResourcesIfActive();
  }

  const router = createEventStreamRouter(() => ({
    activeTab: app.activeTab,
    selectedWorkflowRunId: workflows.selectedWorkflowRunId,
    isWorkflowEditorDirty: workflows.isDirty,
    refreshResourcesIfActive,
    refreshActiveState,
    refreshExecutionProfilesIfActive,
    refreshWorkflowsIfClean: () => {
      if (app.activeTab === "Workflows" && !workflows.isDirty) {
        void workflows.refreshWorkflows();
      }
    },
    refreshRecentRunsIfActive: () => {
      if (app.activeTab === "Runs") {
        // coalesce bursts of run-change events into a single trailing refetch.
        workflows.scheduleRecentWorkflowRunsRefresh();
      }
    },
    refreshWorkflowRunIfSelected: (runId: string) => {
      // coalesce drive/worker/chunk event bursts into one trailing detail refetch.
      workflows.scheduleWorkflowRunDetailRefresh(runId);
    },
    refreshNotifications: () => {
      void notifications.refreshNotifications();
    },
    refreshSchedulesIfActive: () => {
      if (app.activeTab === "Schedules") {
        void schedules.refreshFreezeWindows();
      }
    },
    refreshPipelineRunsIfActive: () => {
      if (app.activeTab === "PipelineRuns") {
        void pipelineRuns.refresh();
      }
    },
    refreshPipelineDetailIfMember: (runId: string) => {
      if (app.activeTab === "PipelineRuns") {
        void pipelineRuns.refreshDetailIfMember(runId);
      }
    },
    refreshOrchestrationsIfActive: (orchestrationId?: string) => {
      if (app.activeTab !== "Orchestrations") {
        return;
      }

      if (orchestrationId && orchestrations.selectedId === orchestrationId) {
        void orchestrations.select(orchestrationId);
      } else {
        void orchestrations.refresh();
      }
    },
    refreshAdaptersIfActive: () => {
      if (app.activeTab === "Orchestrations") {
        void orchestrations.refreshAdapters();
      }
    },
    refreshIngressControlIfActive: () => {
      if (app.activeTab === "IngressControl") {
        window.dispatchEvent(new CustomEvent("runinator:ingress-control-changed"));
      }
    },
  }));

  const client = new EventStreamClient({
    getServiceUrl: () => app.serviceUrl,
    getServiceKnown: () => app.serviceKnown,
    onStateChange: (state) => {
      app.setEventStreamState(state);

      if (state === "connected") {
        app.markBackendReachable();
        refreshActiveState();
      }
    },
    onFallbackTick: refreshActiveState,
    router,
  });

  function shouldConnect(): boolean {
    // A browser WebSocket needs the current token in its offered auth subprotocol, so when auth is
    // enabled don't open a socket until we're authenticated — otherwise a logged-out or expired
    // session flaps the stream in an endless tokenless-401 reconnect loop. When auth is disabled
    // `required` is false, so this is always allowed.
    return Boolean(app.serviceUrl) && (!auth.required || auth.authenticated);
  }

  function reconnect() {
    client.disconnect();

    if (shouldConnect()) {
      client.connect();
    }
  }

  // Reconnect when an input changes whether or how we should connect: service URL, auth
  // gating (required/authenticated), and the token revision (so a refreshed token is picked up).
  watch(
    [
      () => app.serviceUrl,
      () => auth.required,
      () => auth.authenticated,
      () => auth.accessTokenRevision,
    ],
    reconnect,
    { immediate: true },
  );

  onBeforeUnmount(() => {
    client.disconnect();
  });
}
