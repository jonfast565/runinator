import { describe, expect, it } from "vitest";
import type { WorkflowDefinition, WorkflowTrigger } from "../../domain/models";
import { buildPipelineGraph } from "../pipeline-graph";

function workflow(id: string, name: string): WorkflowDefinition {
  return {
    id,
    name,
    version: "1.0.0",
    enabled: true,
    input_type: {},
    definition: { nodes: [] },
  };
}

function chainedTrigger(
  id: string,
  workflowId: string,
  target: string,
  on: string,
  enabled = true,
): WorkflowTrigger {
  return {
    id,
    workflow_id: workflowId,
    kind: "chained",
    enabled,
    configuration: { on, target_workflow: target, parameters: {} },
    next_execution: null,
    blackout_start: null,
    blackout_end: null,
    metadata: {},
  };
}

describe("buildPipelineGraph", () => {
  it("maps chained triggers to edges, resolving target names to ids", () => {
    const a = workflow("id-a", "Deploy");
    const b = workflow("id-b", "Smoke Tests");
    const graph = buildPipelineGraph([a, b], {
      "id-a": [chainedTrigger("t1", "id-a", "Smoke Tests", "success")],
      "id-b": [],
    });

    expect(graph.nodes.map((n) => n.id).sort()).toEqual(["id-a", "id-b"]);
    expect(graph.edges).toHaveLength(1);
    expect(graph.edges[0]).toMatchObject({
      source: "id-a",
      target: "id-b",
      label: "on success",
      data: { triggerId: "t1", on: "success", enabled: true },
    });
    // out/in counts reflect the resolved edge.
    expect(graph.nodes.find((n) => n.id === "id-a")?.data.outgoing).toBe(1);
    expect(graph.nodes.find((n) => n.id === "id-b")?.data.incoming).toBe(1);
    expect(graph.unresolved).toHaveLength(0);
  });

  it("resolves persisted links by member key when it differs from the workflow title", () => {
    const a = workflow("id-a", "SDLC: Development");
    const b = workflow("id-b", "SDLC: Review");
    const graph = buildPipelineGraph(
      [a, b],
      {
        "id-a": [chainedTrigger("t1", "id-a", "runinator.sdlc.review", "complete")],
        "id-b": [],
      },
      {
        memberIds: ["id-a", "id-b"],
        memberKeysByWorkflowId: {
          "id-a": "runinator.sdlc.development",
          "id-b": "runinator.sdlc.review",
        },
      },
    );

    expect(graph.edges).toHaveLength(1);
    expect(graph.edges[0]).toMatchObject({ source: "id-a", target: "id-b" });
    expect(graph.unresolved).toHaveLength(0);
  });

  it("ignores non-chained triggers and normalizes the on-selector", () => {
    const a = workflow("id-a", "Deploy");
    const b = workflow("id-b", "Rollback");
    const cron: WorkflowTrigger = {
      ...chainedTrigger("cronid", "id-a", "", "success"),
      kind: "cron",
      configuration: { cron: "0 * * * *" },
    };
    const graph = buildPipelineGraph([a, b], {
      "id-a": [cron, chainedTrigger("t2", "id-a", "Rollback", "failure")],
      "id-b": [],
    });

    expect(graph.edges).toHaveLength(1);
    expect(graph.edges[0].data.on).toBe("failure");
    expect(graph.edges[0].label).toBe("on failure");
  });

  it("scopes nodes to members and edges to the pipeline's tagged links", () => {
    const a = workflow("id-a", "Build");
    const b = workflow("id-b", "Deploy");
    const c = workflow("id-c", "Unrelated");
    const inPipeline = {
      ...chainedTrigger("t-in", "id-a", "Deploy", "success"),
      configuration: {
        on: "success",
        target_workflow: "Deploy",
        parameters: {},
        pipeline_id: "p1",
      },
    };
    const otherPipeline = {
      ...chainedTrigger("t-out", "id-a", "Deploy", "complete"),
      configuration: {
        on: "complete",
        target_workflow: "Deploy",
        parameters: {},
        pipeline_id: "p2",
      },
    };
    const graph = buildPipelineGraph(
      [a, b, c],
      { "id-a": [inPipeline, otherPipeline], "id-b": [], "id-c": [] },
      { pipelineId: "p1", memberIds: ["id-a", "id-b"] },
    );

    // only the two members are nodes; the p2-tagged link is excluded.
    expect(graph.nodes.map((n) => n.id).sort()).toEqual(["id-a", "id-b"]);
    expect(graph.edges).toHaveLength(1);
    expect(graph.edges[0].data.triggerId).toBe("t-in");
  });

  it("resolves each node's failure mode from an override or the pipeline default", () => {
    const a = workflow("id-a", "Build");
    const b = workflow("id-b", "Deploy");
    const graph = buildPipelineGraph(
      [a, b],
      { "id-a": [], "id-b": [] },
      {
        memberFailureModes: { "id-a": "stop" },
        defaultFailureMode: "silently_continue",
      },
    );

    expect(graph.nodes.find((n) => n.id === "id-a")?.data.failureMode).toBe("stop");
    // "id-b" has no override, so it takes the pipeline default.
    expect(graph.nodes.find((n) => n.id === "id-b")?.data.failureMode).toBe("silently_continue");
  });

  it("defaults a node's failure mode to continue when the pipeline has no default set", () => {
    const a = workflow("id-a", "Build");
    const graph = buildPipelineGraph([a], { "id-a": [] });

    expect(graph.nodes[0].data.failureMode).toBe("continue");
  });

  it("flags a chained trigger whose target name does not resolve", () => {
    const a = workflow("id-a", "Deploy");
    const graph = buildPipelineGraph([a], {
      "id-a": [chainedTrigger("t3", "id-a", "Ghost Workflow", "complete", false)],
    });

    expect(graph.edges).toHaveLength(0);
    expect(graph.unresolved).toHaveLength(1);
    expect(graph.unresolved[0]).toMatchObject({
      triggerId: "t3",
      sourceName: "Deploy",
      targetName: "Ghost Workflow",
      on: "complete",
      enabled: false,
    });
  });
});
