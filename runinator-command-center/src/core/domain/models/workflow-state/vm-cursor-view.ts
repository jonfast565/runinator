import { asJsonRecord } from "../../json";
import type { WorkflowRunDetail } from "../workflow/run-detail";
import type { WorkflowVmCursor } from "../workflow/vm";
import type { DebugFrame } from "./debug-frame";

/** how a durable VM continuation is drawn on the graph and named in the cursor rail. */
export interface CursorMarker {
  id: string;
  nodeId: string;
  paletteIndex: number;
  label: string;
  paused: boolean;
  speculative: boolean;
  armed: boolean;
  selected: boolean;
  interruptSource: string | null;
  suspended: boolean;
  terminal: boolean;
}

export const CURSOR_PALETTE = [
  "#3b82f6",
  "#f59e0b",
  "#10b981",
  "#a855f7",
  "#ef4444",
  "#14b8a6",
  "#eab308",
  "#ec4899",
] as const;

export function cursorColor(paletteIndex: number): string {
  return CURSOR_PALETTE[paletteIndex % CURSOR_PALETTE.length];
}

export function isCursorPaused(cursor: WorkflowVmCursor): boolean {
  return (
    cursor.status === "paused" || (cursor.stop_reason !== null && cursor.stop_reason !== undefined)
  );
}

export function workflowDebugFrame(
  detail: WorkflowRunDetail | null | undefined,
): DebugFrame | null {
  const frame = detail?.continuations
    .flatMap((continuation) => continuation.frames)
    .map(asJsonRecord)
    .find((candidate) => candidate.kind === "debug");

  if (!frame) {
    return null;
  }

  return {
    enabled: true,
    breakpoints: Array.isArray(frame.breakpoints)
      ? frame.breakpoints.filter((value): value is string => typeof value === "string")
      : [],
    pause_on_failure: frame.pause_on_failure === true,
    paused: frame.paused === true,
    step_requested: frame.step_requested === true,
    one_shot_breakpoint: typeof frame.run_to_node_id === "string" ? frame.run_to_node_id : null,
  };
}

export function cursorLabel(cursor: WorkflowVmCursor, index: number): string {
  if (cursor.stop_reason === "failure") {
    return `failure ${String(index + 1)}`;
  }

  return index === 0 ? "main" : `branch ${String(index + 1)}`;
}

export function buildCursorMarkers(
  cursors: WorkflowVmCursor[],
  _runFrame?: DebugFrame | null,
  selectedCursorId?: string | null,
): CursorMarker[] {
  return cursors.flatMap((cursor, index) => {
    if (!cursor.node_id) {
      return [];
    }

    return [
      {
        id: cursor.continuation_id,
        nodeId: cursor.node_id,
        paletteIndex: index,
        label: cursorLabel(cursor, index),
        paused: isCursorPaused(cursor),
        speculative: false,
        armed: false,
        selected: cursor.continuation_id === selectedCursorId,
        interruptSource: null,
        suspended: cursor.status === "suspended",
        terminal: false,
      },
    ];
  });
}

export function buildTerminalCursorMarker(
  cursors: WorkflowVmCursor[],
  terminalNodeId: string,
  runId: string,
  runFrame?: DebugFrame | null,
  selectedCursorId?: string | null,
): CursorMarker {
  const live = buildCursorMarkers(cursors, runFrame, selectedCursorId);
  const source = live.find((marker) => marker.selected) ?? live.at(0);
  return {
    id: source?.id ?? `terminal:${runId}`,
    nodeId: terminalNodeId,
    paletteIndex: source?.paletteIndex ?? 0,
    label: source?.label ?? "main",
    paused: true,
    speculative: false,
    armed: false,
    selected: true,
    interruptSource: null,
    suspended: false,
    terminal: true,
  };
}

export function cursorsByNode(markers: CursorMarker[]): Map<string, CursorMarker[]> {
  const byNode = new Map<string, CursorMarker[]>();

  for (const marker of markers) {
    const list = byNode.get(marker.nodeId);

    if (list) {
      list.push(marker);
    } else {
      byNode.set(marker.nodeId, [marker]);
    }
  }

  return byNode;
}
