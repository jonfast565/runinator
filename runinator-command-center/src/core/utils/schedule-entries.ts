// pure helpers for the Schedules page: apply an edited recurrence to a trigger configuration or a
// source declaration, and flatten listed schedules into a CSV a spreadsheet can open.

import type { JsonRecord, JsonValue } from "../domain/json";
import type { ScheduleEntry, ScheduleSpec } from "../domain/models";
import { describeSchedule } from "../workflow/schedule";

export function scheduleEntryKey(entry: ScheduleEntry): string {
  return `${entry.owner.kind}:${entry.owner.trigger.id ?? entry.owner_name}`;
}

export function scheduleEntryPath(entry: ScheduleEntry): string {
  return entry.namespace ? `${entry.namespace}.${entry.owner_name}` : entry.owner_name;
}

/** how an edit to this entry is persisted, so the page can say so before the user saves. */
export function scheduleEditTarget(entry: ScheduleEntry): "row" | "source" | "unavailable" {
  if (!entry.declared_in_source) {
    return "row";
  }

  return entry.declaration_index == null ? "unavailable" : "source";
}

// a plain UTC cron stays the compact `cron` form so the declaration renders as `trigger cron "..."`;
// anything richer is written as a portable schedule.
export function withSchedule(configuration: JsonRecord, schedule: ScheduleSpec): JsonRecord {
  const next: JsonRecord = { ...configuration };
  const recurrence = schedule.recurrence;
  delete next.cron;
  delete next.schedule;

  if (
    recurrence.kind === "cron" &&
    (schedule.timezone || "UTC") === "UTC" &&
    schedule.duration_seconds === 0
  ) {
    next.cron = recurrence.expression;
  } else {
    next.schedule = schedule as unknown as JsonValue;
  }

  return next;
}

/** rewrite one `definition.metadata.triggers` declaration; returns false when it is not a cron. */
export function applyDeclarationEdit(
  definition: JsonRecord,
  index: number,
  schedule: ScheduleSpec,
  enabled: boolean,
): boolean {
  const metadata = definition.metadata;
  const triggers =
    metadata && typeof metadata === "object" && !Array.isArray(metadata)
      ? (metadata as JsonRecord).triggers
      : undefined;

  if (!Array.isArray(triggers)) {
    return false;
  }

  const declaration: unknown = triggers[index];

  if (!declaration || typeof declaration !== "object" || Array.isArray(declaration)) {
    return false;
  }

  const kind = (declaration as JsonRecord).kind;

  if (kind !== undefined && kind !== "cron") {
    return false;
  }

  triggers[index] = { ...withSchedule(declaration as JsonRecord, schedule), enabled };

  return true;
}

export function recurrenceExpression(schedule: ScheduleSpec): string {
  const recurrence = schedule.recurrence;

  switch (recurrence.kind) {
    case "cron":
      return recurrence.expression;
    case "rrule":
      return recurrence.rule;
    case "once":
      return recurrence.at;
    case "weekdays":
      return `${recurrence.days.join(",")} ${pad(recurrence.hour)}:${pad(recurrence.minute)}`;
  }
}

const CSV_COLUMNS = [
  "type",
  "name",
  "path",
  "enabled",
  "schedule",
  "recurrence",
  "expression",
  "timezone",
  "next_run",
  "source",
  "trigger_id",
];

export function schedulesToCsv(entries: ScheduleEntry[]): string {
  const rows = entries.map((entry) => [
    entry.owner.kind,
    entry.owner_name,
    scheduleEntryPath(entry),
    entry.owner.trigger.enabled ? "true" : "false",
    describeSchedule(entry.schedule),
    entry.schedule.recurrence.kind,
    recurrenceExpression(entry.schedule),
    entry.schedule.timezone || "UTC",
    entry.owner.trigger.next_execution ?? "",
    entry.declared_in_source ? "source" : "manual",
    entry.owner.trigger.id ?? "",
  ]);

  return [CSV_COLUMNS, ...rows].map((row) => row.map(csvCell).join(",")).join("\r\n") + "\r\n";
}

function csvCell(value: string): string {
  return /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
}

function pad(value: number): string {
  return String(value).padStart(2, "0");
}
