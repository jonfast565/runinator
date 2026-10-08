import { defaultValueForType } from "../utils/typed-value";
import type {
  JsonRecord,
  RuninatorType,
  ArtifactIdentity,
  WorkflowDefinition,
  WorkflowEdgeEditorDraft,
  WorkflowTrigger,
  WorkflowTriggerKind,
} from "../domain/models";
import { pretty } from "../utils/format";
import { displayValue } from "../utils/values";
import { findNodeKindMetadata, findTriggerKindMetadata } from "./catalog-registry";
import { cloneTemplate } from "./field-location";
import { asArray, asRecord, nodeRef, nodeRefId, valueRef } from "./index";

export type BranchPolicyName = "all" | "any" | "first_success";
export interface SwitchCaseEditor {
  match_kind: "equals" | "not_equals" | "exists" | "when";
  match_json: string;
  target: string;
}

const protectedWorkflowNodeKinds = new Set(["start", "end", "fail"]);

export function nodeRefArray(value: unknown): string[] {
  return Array.isArray(value)
    ? value.map(nodeRefId).filter((item): item is string => Boolean(item))
    : [];
}

export function defaultEdgeEditorDraft(): WorkflowEdgeEditorDraft {
  return {
    edgeId: "",
    source: "",
    target: "",
    optionId: "",
    edgeStyle: "square",
    labelAnchor: 50,
    label: "",
    whenJson: pretty({ value: valueRef("params", ["value"]), equals: true }),
    matchKind: "equals",
    matchJson: pretty(true),
    canEditLabel: false,
    canEditCondition: false,
    canEditSwitchCase: false,
    canMove: false,
    orderIndex: -1,
    orderCount: 0,
    priority: null,
    canEditPriority: false,
  };
}

export function branchPolicyName(value: unknown, fallback: BranchPolicyName): BranchPolicyName {
  return value === "all" || value === "any" || value === "first_success" ? value : fallback;
}

export function switchCaseEditor(value: JsonRecord): SwitchCaseEditor {
  const target = nodeRefId(value.target) ?? "";

  if (value.when !== undefined) {
    return { match_kind: "when", match_json: pretty(value.when), target };
  }

  if (value.not_equals !== undefined) {
    return { match_kind: "not_equals", match_json: pretty(value.not_equals), target };
  }

  if (value.exists !== undefined) {
    return { match_kind: "exists", match_json: pretty(Boolean(value.exists)), target };
  }

  return { match_kind: "equals", match_json: pretty(value.equals ?? ""), target };
}

export function emptyWorkflowTriggerDraft(
  workflowId: string,
  kind: WorkflowTriggerKind = "cron",
): WorkflowTrigger {
  return {
    id: null,
    workflow_id: workflowId,
    kind,
    enabled: true,
    configuration: {},
    next_execution: null,
    blackout_start: null,
    blackout_end: null,
    metadata: {},
  };
}

export function newWorkflowTriggerDraft(
  workflowId: string,
  kind: WorkflowTriggerKind = "cron",
): WorkflowTrigger {
  return {
    id: null,
    workflow_id: workflowId,
    kind,
    enabled: true,
    configuration: defaultTriggerConfiguration(kind),
    next_execution: null,
    blackout_start: null,
    blackout_end: null,
    metadata: {},
  };
}

export function defaultTriggerConfiguration(kind: WorkflowTriggerKind): JsonRecord {
  const template = findTriggerKindMetadata(kind)?.default_configuration;

  if (template === undefined) {
    throw new Error(`Trigger kind metadata for "${kind}" is not loaded`);
  }

  return cloneTemplate(template);
}

// seed a draft input object from the workflow's input struct so declared fields render pre-populated.
export function buildInputSkeleton(ty: RuninatorType | null): JsonRecord {
  if (ty?.type !== "struct") {
    return {};
  }

  const skeleton: JsonRecord = {};

  for (const [name, field] of Object.entries(ty.fields)) {
    skeleton[name] = defaultValueForType(field.ty, { populateStructs: true });
  }

  return skeleton;
}

export function dateTimeLocalToIso(value: string | null | undefined): string | null {
  if (!value) {
    return null;
  }

  const date = new Date(value);

  if (Number.isNaN(date.getTime())) {
    return null;
  }

  return date.toISOString();
}

export function createStepEditorState() {
  return {
    id: "",
    name: "",
    kind: "action",
    locked: false,
    skipped: false,
    // the whole `retry` policy, not just the attempt count: applying the step rewrites the node's
    // retry object, so every field it holds has to be represented here or it is lost on save.
    max_attempts: 1,
    backoff_base_seconds: 1,
    backoff_max_seconds: 300,
    jitter: false,
    retry_on: "any",
    timeout_seconds: 0,
    // working copy of the full node json — the modal and catalog field editors read/write here.
    nodeDraft: {} as JsonRecord,
  };
}

export function newWorkflowDraft(identity?: ArtifactIdentity): WorkflowDefinition {
  return {
    id: null,
    name: identity ? identity.name.trim() : "New Workflow",
    key: identity?.key?.trim() ?? null,
    namespace: identity?.namespace?.trim() ?? null,
    version: "1.0.0",
    enabled: true,
    input_type: { type: "struct", fields: {}, additional: { type: "any" } },
    definition: {
      start: "start",
      nodes: [
        { id: "start", kind: "start", transitions: {} },
        { id: "end", kind: "end" },
        { id: "fail", kind: "fail" },
      ],
      ui: {
        layout: {
          nodes: {
            start: { x: 0, y: 0 },
            end: { x: 270, y: 0 },
            fail: { x: 270, y: 150 },
          },
        },
      },
    },
  };
}

export function boundedIndex(current: number, delta: number, length: number): number {
  if (current < 0) {
    return delta > 0 ? 0 : length - 1;
  }

  return Math.min(length - 1, Math.max(0, current + delta));
}

// tauri command rejections surface as the serialized CommandError string; fall back to
// String() for native errors.
export function errorMessage(err: unknown): string {
  if (typeof err === "string") {
    return err;
  }

  if (err instanceof Error) {
    return err.message;
  }

  return String(err);
}

export function formatMaybeDate(value?: string | null): string {
  if (!value) {
    return "-";
  }

  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

export function normalizeNewNodeTargets(node: JsonRecord, endId: string) {
  const transitions = asRecord(node.transitions);
  node.transitions = transitions;

  for (const key of ["next", "on_success", "on_reject"]) {
    if (nodeRefId(transitions[key]) === "end") {
      transitions[key] = nodeRef(endId);
    }
  }

  for (const entry of asArray(transitions.branches)) {
    const branch = asRecord(entry);

    if (nodeRefId(branch.target) === "end") {
      branch.target = nodeRef(endId);
    }
  }

  const parameters = asRecord(node.parameters);

  if (nodeRefId(parameters.target) === "end") {
    parameters.target = nodeRef(endId);
    node.parameters = parameters;
  }

  if (nodeRefId(parameters.default) === "end") {
    parameters.default = nodeRef(endId);
    node.parameters = parameters;
  }
}

export { validateJsonValueType } from "../utils/typed-value";

export function isProtectedWorkflowNode(node: JsonRecord | null | undefined): boolean {
  return protectedWorkflowNodeKinds.has(displayValue(node?.kind));
}

export function isLockedWorkflowNode(node: JsonRecord | null | undefined): boolean {
  return isProtectedWorkflowNode(node) || node?.locked === true;
}

/**
 * may this node's *kind* be changed?
 *
 * separate from [`isLockedWorkflowNode`] because the two answers differ for an interrupt entry: it
 * is freely deletable -- removing a handler deletes its whole region, entry included -- but changing
 * its kind would silently destroy the declaration the region depends on, since the node *is* the
 * declaration. read off the catalog's `entry_point` so a future entry kind is covered by default.
 */
export function isKindLockedWorkflowNode(node: JsonRecord | null | undefined): boolean {
  return (
    isLockedWorkflowNode(node) ||
    findNodeKindMetadata(displayValue(node?.kind))?.entry_point === true
  );
}

export function nextNodePosition(count: number): { x: number; y: number } {
  return { x: ((count - 1) % 4) * 230, y: Math.floor((count - 1) / 4) * 130 };
}
