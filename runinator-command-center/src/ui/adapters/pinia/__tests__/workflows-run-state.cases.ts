import { expect, it, vi } from "vitest";
import { useWorkflowsStore } from "../workflows";
import type { WorkflowRunDetail } from "../../../../core/domain/models";
import {
  closeGate,
  fetchGates,
  fetchWorkflowRun,
  openGate,
  setWorkflowRunBreakpoints,
} from "../../../../core/api/commandCenterApi";
import {
  RUN_ID,
  WORKFLOW_ID,
  flushWorkflowSync,
  workflowDefinition,
  workflowDetail,
  waitingGateWorkflowDetail,
} from "./workflows-fixtures";

export function registerWorkflowRunStateTests() {
  it("opens the debug run input dialog immediately", async () => {
    const workflows = useWorkflowsStore();
    const workflow = workflowDefinition(WORKFLOW_ID, "typed input");
    workflow.input_type = {
      type: "struct",
      fields: {
        environment: { required: true, ty: { type: "string" } },
      },
    };
    workflows.workflows = [workflow];
    await workflows.selectWorkflow(workflow);

    // Prime the computed binding as the mounted view does before the click.
    expect(workflows.runInputOpen).toBe(false);

    await workflows.runSelectedWorkflowDebug();

    expect(workflows.runInputOpen).toBe(true);
    expect(workflows.runInputDebug).toBe(true);
    expect(workflows.runInputDraft).toEqual({ environment: "" });
  });

  it("does not let older HTTP fetches overwrite a WebSocket push", async () => {
    const workflows = useWorkflowsStore();
    let resolveFetch: (detail: WorkflowRunDetail) => void = () => undefined;
    vi.mocked(fetchWorkflowRun).mockReturnValue(
      new Promise((resolve) => {
        resolveFetch = resolve;
      }),
    );

    const request = workflows.fetchWorkflowRunDetail(RUN_ID, true);
    const pushed = workflowDetail(RUN_ID, "running", "ws");
    workflows.setWorkflowRunDetail(pushed);

    resolveFetch(workflowDetail(RUN_ID, "queued", "http"));
    await request;

    expect(workflows.workflowRunDetail?.run.status).toBe("running");
    expect(workflows.workflowRunDetail?.run.message).toBe("ws");
  });

  it("coalesces opening and selecting a run, and ignores its response after the tab closes", async () => {
    const workflows = useWorkflowsStore();
    let resolveFetch!: (detail: WorkflowRunDetail) => void;
    vi.mocked(fetchWorkflowRun).mockReturnValue(
      new Promise((resolve) => {
        resolveFetch = resolve;
      }),
    );
    const run = workflowDetail(RUN_ID, "running", "loaded");
    const selecting = workflows.selectWorkflowRun(run.run);
    workflows.activateRunTab(RUN_ID);
    expect(fetchWorkflowRun).toHaveBeenCalledTimes(1);
    workflows.closeRunTab(RUN_ID);
    resolveFetch(run);
    await selecting;
    expect(workflows.openRunIds).toEqual([]);
    expect(workflows.workflowRunDetail).toBeNull();
  });

  it("retains the loaded graph during a failed refresh and does not rebuild the draft graph", async () => {
    const workflows = useWorkflowsStore();
    const draftNodes = workflows.graphNodes;
    const run = waitingGateWorkflowDetail();
    workflows.setWorkflowRunDetail(run);
    expect(workflows.graphNodes).toBe(draftNodes);
    vi.mocked(fetchWorkflowRun).mockRejectedValueOnce(new TypeError("Failed to fetch"));
    await workflows.fetchWorkflowRunDetail(RUN_ID, true);
    expect(workflows.workflowRunDetail?.run.id).toBe(RUN_ID);
    expect(workflows.runGraphNodes.map((node) => node.id)).toContain("gate-1");
    expect(workflows.graphNodes).toBe(draftNodes);
  });

  it("discards pending run loads when the organization or connection scope clears", async () => {
    const workflows = useWorkflowsStore();
    let finish!: (detail: WorkflowRunDetail) => void;
    vi.mocked(fetchWorkflowRun).mockReturnValueOnce(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    const stale = workflows.fetchWorkflowRunDetail(RUN_ID, true);
    workflows.clearServiceState({ discardDraft: true });
    vi.mocked(fetchWorkflowRun).mockResolvedValueOnce(
      workflowDetail(RUN_ID, "running", "new scope"),
    );
    await workflows.fetchWorkflowRunDetail(RUN_ID, true);
    finish(workflowDetail(RUN_ID, "failed", "old scope"));
    await stale;
    expect(workflows.workflowRunDetail?.run.message).toBe("new scope");
    expect(fetchWorkflowRun).toHaveBeenCalledTimes(2);
  });

  it("evicts a run tab before opening the ninth", () => {
    const workflows = useWorkflowsStore();

    for (let index = 0; index < 9; index++) {
      workflows.openRunInTab(`run-${String(index)}`);
    }

    expect(workflows.openRunIds).toHaveLength(8);
    expect(workflows.openRunIds).not.toContain("run-0");
    expect(workflows.openRunIds).toContain("run-8");
  });

  it("sets, removes, and clears debug breakpoints from the run graph", async () => {
    const workflows = useWorkflowsStore();
    vi.mocked(fetchWorkflowRun)
      .mockResolvedValueOnce(workflowDetail(RUN_ID, "debug_paused", "set", ["end"]))
      .mockResolvedValueOnce(workflowDetail(RUN_ID, "debug_paused", "removed", []))
      .mockResolvedValueOnce(workflowDetail(RUN_ID, "debug_paused", "cleared", []));
    workflows.setWorkflowRunDetail(workflowDetail(RUN_ID, "debug_paused", "ready"));

    await workflows.toggleBreakpoint("end");
    expect(setWorkflowRunBreakpoints).toHaveBeenNthCalledWith(1, RUN_ID, ["end"]);
    expect(workflows.currentBreakpoints).toEqual(["end"]);

    await workflows.toggleBreakpoint("end");
    expect(setWorkflowRunBreakpoints).toHaveBeenNthCalledWith(2, RUN_ID, []);
    expect(workflows.currentBreakpoints).toEqual([]);

    await workflows.clearBreakpoints();
    expect(setWorkflowRunBreakpoints).toHaveBeenNthCalledWith(3, RUN_ID, []);
  });

  it("retains projected VM node history when the run stream sends its lightweight envelope", () => {
    const workflows = useWorkflowsStore();
    const projected = waitingGateWorkflowDetail();
    workflows.setWorkflowRunDetail(projected);

    workflows.setWorkflowRunDetail({
      run: {
        ...projected.run,
        status: "succeeded",
        workflow_snapshot: undefined,
      },
      timeline: [],
      continuations: [],
      effects: [],
      journal: [],
      cursors: [],
      effect_output: [],
    });

    expect(workflows.workflowRunDetail).toMatchObject({
      run: {
        status: "succeeded",
        workflow_snapshot: projected.run.workflow_snapshot,
      },
      timeline: projected.timeline,
    });
  });

  it("loads run gates for waiting gate nodes and refreshes after resolving them", async () => {
    const workflows = useWorkflowsStore();
    vi.mocked(fetchGates)
      .mockResolvedValueOnce([
        {
          id: "gate-1",
          workflow_run_id: RUN_ID,
          node_id: "gate-1",
          kind: "manual",
          status: "pending",
          label: "Deploy window",
        },
      ])
      .mockResolvedValueOnce([
        {
          id: "gate-1",
          workflow_run_id: RUN_ID,
          node_id: "gate-1",
          kind: "manual",
          status: "open",
          label: "Deploy window",
          reason: "Window approved",
        },
      ]);
    vi.mocked(openGate).mockResolvedValue({ success: true, message: "Gate opened" });
    vi.mocked(closeGate).mockResolvedValue({ success: true, message: "Gate closed" });
    vi.mocked(fetchWorkflowRun).mockResolvedValue(waitingGateWorkflowDetail());

    workflows.setWorkflowRunDetail(waitingGateWorkflowDetail());
    await flushWorkflowSync();

    expect(fetchGates).toHaveBeenCalledWith(RUN_ID);
    expect(workflows.workflowRunGates).toHaveLength(1);
    expect(workflows.runGraphNodes.find((node) => node.id === "gate-1")?.data).toMatchObject({
      gate: expect.objectContaining({ id: "gate-1", status: "pending" }),
      allowGateResolution: true,
      readOnly: true,
    });

    await workflows.resolveWorkflowRunGate("gate-1", "open", "Window approved");

    expect(openGate).toHaveBeenCalledWith("gate-1", "Window approved");
    expect(closeGate).not.toHaveBeenCalled();
    expect(fetchWorkflowRun).toHaveBeenCalledWith(RUN_ID);
    expect(workflows.workflowRunGates[0]).toMatchObject({
      id: "gate-1",
      status: "open",
      reason: "Window approved",
    });
  });
}
