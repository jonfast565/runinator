import { asJsonRecord } from "../../json";
import type { WorkflowEffectOutputEvent } from "../workflow/vm";
import type { JsonRecord } from "../../json";

export interface WorkflowEffectArtifact {
  event_id: string;
  effect_id: string;
  workflow_run_id: string;
  name: string;
  mime_type: string;
  size_bytes: number;
  uri: string;
  metadata?: JsonRecord;
  created_at: string;
}

/** Project artifact output consistently for both run and effect readers. */
export function workflowEffectArtifacts(
  events: WorkflowEffectOutputEvent[],
): WorkflowEffectArtifact[] {
  return events.flatMap((event) => {
    if (event.output.type !== "artifact") {
      return [];
    }

    const artifact = asJsonRecord(event.output.artifact);
    return [
      {
        ...artifact,
        event_id: event.event_id,
        workflow_run_id: event.workflow_run_id,
        effect_id: event.effect_id,
        name: typeof artifact.name === "string" ? artifact.name : "artifact",
        mime_type:
          typeof artifact.mime_type === "string" ? artifact.mime_type : "application/octet-stream",
        size_bytes: typeof artifact.size_bytes === "number" ? artifact.size_bytes : 0,
        uri: typeof artifact.uri === "string" ? artifact.uri : "",
        metadata: asJsonRecord(artifact.metadata),
        created_at: new Date(event.created_at * 1000).toISOString(),
      },
    ];
  });
}
