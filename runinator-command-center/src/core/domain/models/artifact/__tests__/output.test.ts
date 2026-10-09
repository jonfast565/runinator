import { expect, it } from "vitest";
import { workflowEffectArtifacts } from "../workflow-effect-artifact";
import type { WorkflowEffectOutputEvent } from "../../workflow/vm";
const event = (artifact: WorkflowEffectOutputEvent["output"]): WorkflowEffectOutputEvent => ({
  event_id: "event",
  effect_id: "effect",
  workflow_run_id: "run",
  continuation_id: "continuation",
  attempt: 0,
  created_at: 0,
  output: artifact,
});
it("keeps authoritative event identity and normalizes legacy artifact payloads", () => {
  const artifacts = workflowEffectArtifacts([
    event({ type: "chunk", stream: "stdout", content: "ignored" }),
    event({
      type: "artifact",
      artifact: { name: "report", event_id: "spoofed", uri: "blob://report", size_bytes: 3 },
    }),
    event({ type: "artifact", artifact: null }),
  ]);
  expect(artifacts).toHaveLength(2);
  expect(artifacts[0]).toMatchObject({
    event_id: "event",
    effect_id: "effect",
    name: "report",
    uri: "blob://report",
    size_bytes: 3,
  });
  expect(artifacts[1]).toMatchObject({
    name: "artifact",
    uri: "",
    mime_type: "application/octet-stream",
    size_bytes: 0,
    metadata: {},
    created_at: "1970-01-01T00:00:00.000Z",
  });
});
