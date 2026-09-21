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
