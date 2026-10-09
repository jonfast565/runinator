import type { OrchestrationBinding } from "../domain/models";
export type MissionQueueFilter = "all" | "active" | "attention" | "completed";

export function isActive(status: string): boolean {
  return status === "pending" || status === "running";
}

export function needsAttention(status: string): boolean {
  return (
    status === "waiting" || status === "suspended" || status === "failed" || status === "terminated"
  );
}

export function matchesFilter(mission: OrchestrationBinding, filter: MissionQueueFilter): boolean {
  if (filter === "all") {
    return true;
  }

  if (filter === "active") {
    return isActive(mission.status);
  }

  if (filter === "attention") {
    return needsAttention(mission.status);
  }

  return mission.status === "completed";
}

export function phaseLabel(phase: string | null | undefined): string {
  if (!phase) {
    return "Preparing to start";
  }

  return phase
    .replace(/^runinator\.missions\./, "")
    .replaceAll("_", " ")
    .replace(/\b\w/g, (character) => character.toUpperCase());
}
