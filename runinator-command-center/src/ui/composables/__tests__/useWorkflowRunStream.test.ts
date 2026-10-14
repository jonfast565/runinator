import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { effectScope, nextTick } from "vue";
import { useWorkflowRunStream } from "../useWorkflowRunStream";
import { setHttpAuthToken } from "../../../core/api/httpRuntime";
import { useAppStore } from "../../../ui/adapters/pinia/app";
import { useAuthStore } from "../../../ui/adapters/pinia/auth";
import { useWorkflowsStore } from "../../../ui/adapters/pinia/workflows";
import type { WorkflowRunDetail } from "../../../core/domain/models";

const RUN_ID = "00000000-0000-0000-0000-000000000042";
const WORKFLOW_ID = "00000000-0000-0000-0000-000000000007";

class MockWebSocket {
  static sockets: MockWebSocket[] = [];
  static OPEN = 1;
  readyState = 0;
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: string }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  close = vi.fn(() => {
    this.readyState = 3;
    this.onclose?.();
  });

  constructor(
    public readonly url: string,
    public readonly protocols: string[] = [],
  ) {
    MockWebSocket.sockets.push(this);
  }
}

describe("useWorkflowRunStream", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    setActivePinia(createPinia());
    MockWebSocket.sockets = [];
    vi.stubGlobal("WebSocket", MockWebSocket);
    vi.stubGlobal("window", {
      clearTimeout,
      setTimeout,
    });
    setHttpAuthToken(null);
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("does not reconnect after a terminal workflow run detail", async () => {
    const app = useAppStore();
    const workflows = useWorkflowsStore();
    app.setServiceUrl("http://127.0.0.1:8080/");
    workflows.openRunInTab(RUN_ID);
    workflows.activateRunTab(RUN_ID);

    const scope = effectScope();
    scope.run(() => {
      useWorkflowRunStream();
    });
    await nextTick();

    const socket = MockWebSocket.sockets[0];
    expect(socket.url).toBe(`ws://127.0.0.1:8080/ws/workflow-runs/${RUN_ID}`);

    socket.onmessage?.({ data: JSON.stringify(workflowDetail(RUN_ID, "succeeded")) });
    socket.onclose?.();
    vi.advanceTimersByTime(3000);

    expect(workflows.workflowRunDetail?.run.status).toBe("succeeded");
    expect(MockWebSocket.sockets).toHaveLength(1);
    scope.stop();
  });

  it("projects wire records before rendering a stream that arrives before the HTTP detail", async () => {
    const app = useAppStore();
    const workflows = useWorkflowsStore();
    app.setServiceUrl("http://127.0.0.1:8080/");
    workflows.openRunInTab(RUN_ID);
    workflows.activateRunTab(RUN_ID);
    const scope = effectScope();
    scope.run(useWorkflowRunStream);
    await nextTick();
    const socket = MockWebSocket.sockets[0];
    const detail = workflowDetail(RUN_ID, "running");
    socket.onmessage?.({ data: JSON.stringify(detail) });
    expect(workflows.workflowRunDetail?.timeline).toEqual([]);
    detail.journal = [
      {
        version: 1,
        id: "entry-1",
        workflow_run_id: RUN_ID,
        sequence: 1,
        continuation_id: "continuation-1",
        timeline_category: "user",
        created_at: 0,
        entry: { type: "node_entered", continuation_id: "continuation-1", node_id: "start" },
      },
    ];
    socket.onmessage?.({ data: JSON.stringify(detail) });
    expect(workflows.workflowRunDetail?.timeline).toEqual(
      expect.arrayContaining([expect.objectContaining({ node_id: "start" })]),
    );
    workflows.activateRunTab(RUN_ID);
    expect(workflows.workflowRunDetail?.timeline).toHaveLength(1);
    socket.onmessage?.({ data: JSON.stringify(workflowDetail("another-run", "failed")) });
    expect(workflows.workflowRunDetail?.run.id).toBe(RUN_ID);
    workflows.closeRunTab(RUN_ID);
    await nextTick();
    expect(socket.close).toHaveBeenCalledOnce();
    socket.onmessage?.({ data: JSON.stringify(detail) });
    expect(workflows.workflowRunDetail).toBeNull();
    scope.stop();
  });

  it("reconnects open run streams when the access token changes", async () => {
    const app = useAppStore();
    const auth = useAuthStore();
    const workflows = useWorkflowsStore();
    app.setServiceUrl("http://127.0.0.1:8080/");
    workflows.openRunInTab(RUN_ID);
    workflows.activateRunTab(RUN_ID);

    const scope = effectScope();
    scope.run(() => {
      useWorkflowRunStream();
    });
    await nextTick();

    await auth.applyAccessToken("org-token-2");
    await nextTick();

    expect(MockWebSocket.sockets).toHaveLength(2);
    expect(MockWebSocket.sockets[0].close).toHaveBeenCalledOnce();
    expect(MockWebSocket.sockets[1].url).toBe(`ws://127.0.0.1:8080/ws/workflow-runs/${RUN_ID}`);
    expect(MockWebSocket.sockets[1].protocols).toEqual([
      "runinator-auth",
      "runinator-token.org-token-2",
    ]);
    scope.stop();
  });
});

function workflowDetail(id: string, status: string): Omit<WorkflowRunDetail, "timeline"> {
  return {
    continuations: [],
    effects: [],
    journal: [],
    cursors: [],
    effect_output: [],
    run: {
      id,
      workflow_id: WORKFLOW_ID,
      status,
      parameters: {},
      created_at: "2026-01-01T00:00:00Z",
      started_at: null,
      finished_at: status === "succeeded" ? "2026-01-01T00:01:00Z" : null,
      message: null,
    },
  };
}
