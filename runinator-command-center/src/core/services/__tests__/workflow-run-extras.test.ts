import { describe, expect, it, vi } from "vitest";
import type { WorkflowEffectOutputEvent } from "../../domain/models";
import { activeTerminalInteraction, createWorkflowRunExtrasService } from "../workflow-run-extras";
import { createAppService } from "../app";
import type { WorkflowRunExtrasApi } from "../../api/ports/workflow-run-extras";

function interaction(
  attempt: number,
  sequence: number,
  state: "input_required" | "input_accepted",
): WorkflowEffectOutputEvent {
  return {
    event_id: `${String(attempt)}-${String(sequence)}`,
    effect_id: "effect",
    workflow_run_id: "run",
    continuation_id: "continuation",
    attempt,
    output: {
      type: "terminal_interaction",
      interaction: {
        sequence,
        request_id: "login",
        state,
        prompt: state === "input_required" ? "Code" : null,
      },
    },
    created_at: sequence,
  };
}

describe("activeTerminalInteraction", () => {
  it("loads all selected-step panels with one request without blocking the shell", async () => {
    const app = createAppService();
    let finish!: (events: WorkflowEffectOutputEvent[]) => void;
    const output = vi.fn<WorkflowRunExtrasApi["fetchWorkflowEffectOutput"]>().mockReturnValue(
      new Promise((resolve) => {
        finish = resolve;
      }),
    );
    const api: WorkflowRunExtrasApi = {
      fetchWorkflowEffectOutput: output,
      fetchWorkflowRunEffectArtifacts: vi.fn(),
      settleWorkflowEffect: vi.fn(),
      deliverSignal: vi.fn(),
    };
    const service = createWorkflowRunExtrasService(app, api);
    const loading = service.fetchEffectDetail("effect");
    expect(app.getState().loading).toBe(false);
    expect(app.getState().toasts).toEqual([]);
    finish([interaction(0, 1, "input_required")]);
    const result = await loading;
    expect(result).toMatchObject({ artifacts: [], chunks: [], interaction: { prompt: "Code" } });
    expect(output).toHaveBeenCalledExactlyOnceWith("effect");
  });
  it("returns the latest required prompt until matching acceptance", () => {
    expect(activeTerminalInteraction([interaction(0, 1, "input_required")])?.prompt).toBe("Code");
    expect(
      activeTerminalInteraction([
        interaction(0, 1, "input_required"),
        interaction(0, 2, "input_accepted"),
      ]),
    ).toBeNull();
  });

  it("prefers the newest attempt and sequence over delivery order", () => {
    expect(
      activeTerminalInteraction([
        interaction(1, 2, "input_accepted"),
        interaction(0, 99, "input_required"),
        interaction(1, 1, "input_required"),
      ]),
    ).toBeNull();
  });
});
