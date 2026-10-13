import { jsonValuesEqual } from "./json";
import { isBlankValue } from "./values";
import { isWorkflowExpressionValue } from "./rexrap-expression";
import { isJsonRecord as isPlainRecord } from "../domain/json";
export { isPlainRecord };

import type { JsonRecord, JsonValue, RuninatorType } from "../domain/models";

export function defaultAnyValue(kind: string): unknown {
  switch (kind) {
    case "string":
      return "";
    case "number":
      return 0;
    case "boolean":
      return false;
    case "array":
      return [];
    case "object":
      return {};
    default:
      return null;
  }
}

export function enumOptionLabel(option: JsonValue): string {
  return typeof option === "string" ? option : JSON.stringify(option);
}

export function splitLines(value: string): string[] {
  return value
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

export function uniqueRecordKey(record: JsonRecord): string {
  let index = 1;
  let key = "key";

  while (key in record) {
    index += 1;
    key = `key_${String(index)}`;
  }

  return key;
}

export function selectedUnionVariantIndex(value: unknown, variants: RuninatorType[]): number {
  const match = variants.findIndex((variant) => matchesType(value, variant, { depth: "shallow" }));
  return match >= 0 ? match : 0;
}

export interface TypeValidationOptions {
  depth?: "full" | "shallow";
  allowExpressions?: boolean;
}

export function matchesType(
  value: unknown,
  ty: RuninatorType,
  options: TypeValidationOptions = {},
): boolean {
  return !validateJsonValueType(value, ty, "Value", { ...options, allowExpressions: false });
}

export function defaultValueForType(
  ty: RuninatorType,
  options: { populateStructs?: boolean } = {},
): JsonValue {
  if (ty.type === "string") {
    return "";
  }

  if (ty.type === "file") {
    return null;
  }

  if (ty.type === "boolean") {
    return false;
  }

  if (ty.type === "integer" || ty.type === "number" || ty.type === "duration") {
    return 0;
  }

  if (ty.type === "enum") {
    return ty.values[0] ?? null;
  }

  if (ty.type === "range") {
    return ty.min ?? defaultValueForType(ty.base, options);
  }

  if (ty.type === "array") {
    return [];
  }

  if (ty.type === "struct" && options.populateStructs) {
    return Object.fromEntries(
      Object.entries(ty.fields).map(([name, field]) => [
        name,
        defaultValueForType(field.ty, options),
      ]),
    );
  }

  if (ty.type === "map" || ty.type === "struct") {
    return {};
  }

  if (ty.type === "union") {
    return defaultValueForType(ty.variants[0] ?? { type: "any" }, options);
  }

  return null;
}

export function defaultExpressionForType(ty: RuninatorType): JsonRecord {
  if (ty.type === "string") {
    return { $to_string: { $ref: { params: ["value"] } } };
  }

  return { $ref: { params: ["value"] } };
}

export interface TypeDescriptionOptions {
  maxStructFields?: number;
  maxDepth?: number;
  includeAdditional?: boolean;
  arrayStyle?: "suffix" | "generic";
  mapKeys?: boolean;
}

export function describeType(
  ty: RuninatorType | null | undefined,
  depth = 0,
  options: TypeDescriptionOptions = {},
): string {
  if (!ty) {
    return "any";
  }

  if (ty.type === "array") {
    const item = describeType(ty.items, depth + 1, options);
    return options.arrayStyle === "generic" ? `array<${item}>` : `${item}[]`;
  }

  if (ty.type === "map") {
    return `map<${options.mapKeys === false ? "" : "string, "}${describeType(ty.values, depth + 1, options)}>`;
  }

  if (ty.type === "union") {
    return ty.variants.map((variant) => describeType(variant, depth + 1, options)).join(" | ");
  }

  if (ty.type === "enum") {
    return `enum[${ty.values.map((value) => JSON.stringify(value)).join(", ")}]`;
  }

  if (ty.type === "range") {
    return `${describeType(ty.base, depth + 1, options)} range ${String(ty.min ?? "")}..${String(ty.max ?? "")}`;
  }

  if (ty.type !== "struct") {
    return ty.type;
  }

  const entries = Object.entries(ty.fields);

  if (
    depth > (options.maxDepth ?? 0) ||
    options.maxStructFields === 0 ||
    entries.length > (options.maxStructFields ?? 3)
  ) {
    return "struct";
  }

  const fields = entries
    .map(
      ([name, field]) =>
        `${name}${field.required ? "" : "?"}: ${describeType(field.ty, depth + 1, options)}`,
    )
    .join("; ");
  const additional =
    options.includeAdditional && ty.additional
      ? `${fields ? "; " : ""}[key: string]: ${describeType(ty.additional, depth + 1, options)}`
      : "";
  return `{ ${fields}${additional} }`;
}

export function validateJsonValueType(
  value: unknown,
  ty: RuninatorType | undefined,
  label: string,
  options: TypeValidationOptions = {},
): string {
  if (
    !ty ||
    ty.type === "any" ||
    (options.allowExpressions !== false && isWorkflowExpressionValue(value))
  ) {
    return "";
  }

  if (ty.type === "null") {
    return value === null ? "" : `${label} must be null`;
  }

  if (ty.type === "string") {
    return typeof value === "string" ? "" : `${label} must be a string`;
  }

  if (ty.type === "boolean") {
    return typeof value === "boolean" ? "" : `${label} must be true or false`;
  }

  if (ty.type === "integer") {
    return typeof value === "number" && Number.isInteger(value)
      ? ""
      : `${label} must be an integer`;
  }

  if (ty.type === "number") {
    return typeof value === "number" && !Number.isNaN(value) ? "" : `${label} must be a number`;
  }

  if (ty.type === "duration") {
    return typeof value === "number" && Number.isInteger(value)
      ? ""
      : `${label} must be a duration in seconds`;
  }

  if (ty.type === "enum") {
    return ty.values.some((candidate) => jsonValuesEqual(candidate, value))
      ? ""
      : `${label} must be one of ${ty.values.map((item) => JSON.stringify(item)).join(", ")}`;
  }

  if (ty.type === "range") {
    const baseError = validateJsonValueType(value, ty.base, label, options);

    if (baseError) {
      return baseError;
    }

    if (typeof value === "number" && ty.min !== undefined && value < ty.min) {
      return `${label} must be at least ${String(ty.min)}`;
    }

    if (typeof value === "number" && ty.max !== undefined && value > ty.max) {
      return `${label} must be at most ${String(ty.max)}`;
    }

    return "";
  }

  if (ty.type === "array") {
    if (!Array.isArray(value)) {
      return `${label} must be a list`;
    }

    if (options.depth === "shallow") {
      return "";
    }

    for (let index = 0; index < value.length; index++) {
      const error = validateJsonValueType(
        value[index],
        ty.items,
        `${label}[${String(index)}]`,
        options,
      );

      if (error) {
        return error;
      }
    }

    return "";
  }

  if (ty.type === "map") {
    if (!isPlainRecord(value)) {
      return `${label} must be an object`;
    }

    if (options.depth === "shallow") {
      return "";
    }

    for (const [key, nested] of Object.entries(value)) {
      const error = validateJsonValueType(nested, ty.values, `${label}.${key}`, options);

      if (error) {
        return error;
      }
    }

    return "";
  }

  if (ty.type === "struct") {
    if (!isPlainRecord(value)) {
      return `${label} must be an object`;
    }

    if (options.depth === "shallow") {
      return "";
    }

    for (const [key, field] of Object.entries(ty.fields)) {
      const nested = value[key];

      if (isBlankValue(nested)) {
        if (field.required) {
          return `${label}.${key} is required`;
        }

        continue;
      }

      const error = validateJsonValueType(nested, field.ty, `${label}.${key}`, options);

      if (error) {
        return error;
      }
    }

    for (const [key, nested] of Object.entries(value)) {
      if (key in ty.fields) {
        continue;
      }

      if (!ty.additional) {
        return `${label}.${key} is not allowed`;
      }

      const error = validateJsonValueType(nested, ty.additional, `${label}.${key}`, options);

      if (error) {
        return error;
      }
    }

    return "";
  }

  if (ty.type === "file") {
    return isPlainRecord(value) &&
      ["id", "name", "path", "mime_type", "sha256"].every(
        (key) => typeof value[key] === "string",
      ) &&
      typeof value.size_bytes === "number" &&
      Number.isInteger(value.size_bytes) &&
      value.size_bytes >= 0
      ? ""
      : `${label} must be a file descriptor`;
  }

  return ty.variants.some((variant) => !validateJsonValueType(value, variant, label, options))
    ? ""
    : `${label} must match one of ${ty.variants.map((variant) => variant.type).join(", ")}`;
}
