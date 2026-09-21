<template>
  <div class="typed-parameter-editor">
    <HelpBubble class="justify-self-end" label="About workflow parameter values">
      Workflow parameters can reference prior results with tagged refs such as
      <code>{ "$ref": { "prev": ["ticket_id"] } }</code> or named steps. Secret parameters use
      <code>secret://scope/name</code> references.
    </HelpBubble>
    <p v-if="parameters.length === 0" class="hint">
      This action does not publish typed parameters yet.
    </p>
    <div v-for="parameter in parameters" :key="parameter.name" class="parameter-row">
      <div class="parameter-field">
        <span class="parameter-label">
          {{ parameter.label || parameter.name }}
          <strong v-if="parameter.required">*</strong>
          <small>{{ typeLabel(parameter) }}</small>
        </span>
        <select
          v-if="isSecretString(parameter)"
          :required="parameter.required"
          :value="stringValue(parameter.name)"
          @change="setValue(parameter.name, ($event.target as HTMLSelectElement).value)"
        >
          <option value="" disabled>
            {{ secretOptions.length ? "Select secret" : "No secrets available" }}
          </option>
          <option
            v-if="currentSecretValueMissing(parameter.name)"
            :value="stringValue(parameter.name)"
          >
            {{ currentSecretLabel(parameter.name) }}
          </option>
          <option
            v-for="secret in secretOptions"
            :key="`${secret.scope}:${secret.name}`"
            :value="secretOptionValue(secret)"
          >
            {{ secret.scope }}/{{ secret.name }}
          </option>
        </select>
        <CodeEditor
          v-else-if="isForeignSource(parameter)"
          :model-value="stringValue(parameter.name)"
          :language="foreignLanguage"
          :title="parameter.label || parameter.name"
          @update:model-value="setValue(parameter.name, $event)"
        />
        <TypedValueEditor
          v-else
          :model-value="parameterValue(parameter.name)"
          :ty="parameter.type"
          :required="parameter.required"
          :placeholder="placeholder(parameter)"
          :force-expression="isWorkflowExpressionValue(parameterValue(parameter.name))"
          :expression-context="expressionContext"
          @update:model-value="setValue(parameter.name, $event)"
        />
      </div>
      <p v-if="parameter.description" class="description">{{ parameter.description }}</p>
      <ul v-if="typeRows(parameter).length" class="type-rows">
        <li v-for="row in typeRows(parameter)" :key="row.path">
          <code>{{ row.path }}</code>
          <span>{{ row.required ? "required" : "optional" }}</span>
          <small>{{ row.type }}</small>
        </li>
      </ul>
      <p v-if="errors[parameter.name]" class="error">{{ errors[parameter.name] }}</p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted } from "vue";
import type {
  ActionParameterMetadata,
  CredentialSummary,
  JsonRecord,
  RuninatorType,
} from "../../../core/domain/models";
import type { WorkflowExpressionEditorContext } from "../../../ui/adapters/codemirror/workflow-expression-completion";
import { isWorkflowExpressionValue } from "../../../ui/adapters/codemirror/workflow-expression-completion";
import { parseSecretRef, secretRef, secretRefLabel } from "../../../core/utils/secrets";
import { isBlankValue, displayValue } from "../../../core/utils/values";
import { asJsonValue } from "../../../core/domain/json";
import { useSecretsStore } from "../../../ui/adapters/pinia/secrets";
import TypedValueEditor from "./TypedValueEditor.vue";
import CodeEditor from "./CodeEditor.vue";
import HelpBubble from "./HelpBubble.vue";

const props = defineProps<{
  modelValue: JsonRecord;
  parameters: ActionParameterMetadata[];
  credentialScopes?: string[];
  expressionContext?: WorkflowExpressionEditorContext;
}>();

const emit = defineEmits<{
  "update:modelValue": [value: JsonRecord];
}>();

const secrets = useSecretsStore();
const secretOptions = computed(() => secrets.secretsForScopes(props.credentialScopes ?? []));
const foreignLanguage = computed(() => stringValue("language"));

onMounted(() => {
  if (secrets.secrets.length === 0) {
    void secrets.refreshSecrets();
  }
});

const errors = computed(() => {
  const result: Record<string, string> = {};

  for (const parameter of props.parameters) {
    const value = props.modelValue[parameter.name];

    if (parameter.required && isEmpty(value)) {
      result[parameter.name] = "Required";
      continue;
    }

    if (isEmpty(value)) {
      continue;
    }

    const typeError = validateValueType(value, parameter.type, parameter.label ?? parameter.name);

    if (typeError) {
      result[parameter.name] = typeError;
    }
  }

  return result;
});

function setValue(name: string, value: unknown) {
  emit("update:modelValue", { ...props.modelValue, [name]: asJsonValue(value) });
}

function parameterValue(name: string): unknown {
  return props.modelValue[name];
}

function isString(parameter: ActionParameterMetadata): boolean {
  return typeKind(parameter) === "string";
}

function isSecretString(parameter: ActionParameterMetadata): boolean {
  return parameter.secret && isString(parameter);
}

function isForeignSource(parameter: ActionParameterMetadata): boolean {
  return parameter.name === "source" && Boolean(foreignLanguage.value);
}

function typeKind(parameter: ActionParameterMetadata): string {
  return parameter.type.type;
}

function typeLabel(parameter: ActionParameterMetadata): string {
  return describeType(parameter.type);
}

function stringValue(name: string): string {
  const value = props.modelValue[name];
  return typeof value === "string" ? value : "";
}

function secretOptionValue(secret: CredentialSummary): string {
  return secretRef(secret.scope, secret.name);
}

function currentSecretValueMissing(name: string): boolean {
  const value = stringValue(name);

  if (!value) {
    return false;
  }

  return !secretOptions.value.some((secret) => secretOptionValue(secret) === value);
}

function currentSecretLabel(name: string): string {
  const value = stringValue(name);
  const parsed = parseSecretRef(value);

  if (parsed) {
    return `Missing secret: ${secretRefLabel(value)}`;
  }

  return "Existing literal secret value";
}

function placeholder(parameter: ActionParameterMetadata): string {
  if (parameter.default_value === undefined || parameter.default_value === null) {
    return "";
  }

  return displayValue(parameter.default_value);
}

function isEmpty(value: unknown): boolean {
  return isBlankValue(value);
}

function describeType(ty: RuninatorType | undefined, depth = 0): string {
  if (!ty) {
    return "any";
  }

  if (ty.type === "array") {
    return `${describeType(ty.items, depth + 1)}[]`;
  }

  if (ty.type === "map") {
    return `map<string, ${describeType(ty.values, depth + 1)}>`;
  }

  if (ty.type === "union") {
    return ty.variants.map((variant) => describeType(variant, depth + 1)).join(" | ");
  }

  if (ty.type === "enum") {
    return `enum[${ty.values.map((value) => JSON.stringify(value)).join(", ")}]`;
  }

  if (ty.type === "range") {
    return `${describeType(ty.base, depth + 1)} range ${String(ty.min ?? "")}..${String(ty.max ?? "")}`;
  }

  if (ty.type !== "struct") {
    return ty.type;
  }

  const entries = Object.entries(ty.fields);

  if (depth > 0 || entries.length > 3) {
    return "struct";
  }

  const fields = entries
    .map(
      ([name, field]) =>
        `${name}${field.required ? "" : "?"}: ${describeType(field.ty, depth + 1)}`,
    )
    .join("; ");
  return `{ ${fields} }`;
}

function typeRows(
  parameter: ActionParameterMetadata,
): { path: string; required: boolean; type: string }[] {
  const rows: { path: string; required: boolean; type: string }[] = [];
  collectTypeRows(parameter.type, parameter.name, parameter.required, rows);
  return rows.slice(1, 9);
}

function collectTypeRows(
  ty: RuninatorType | undefined,
  path: string,
  required: boolean,
  rows: { path: string; required: boolean; type: string }[],
) {
  if (!ty) {
    return;
  }

  rows.push({ path, required, type: describeType(ty, 1) });

  if (ty.type === "array") {
    collectTypeRows(ty.items, `${path}[]`, true, rows);
    return;
  }

  if (ty.type === "map") {
    collectTypeRows(ty.values, `${path}.*`, true, rows);
    return;
  }

  if (ty.type !== "struct") {
    return;
  }

  for (const [name, field] of Object.entries(ty.fields)) {
    collectTypeRows(field.ty, `${path}.${name}`, field.required, rows);
  }

  if (ty.additional) {
    collectTypeRows(ty.additional, `${path}.*`, true, rows);
  }
}

function validateValueType(value: unknown, ty: RuninatorType | undefined, label: string): string {
  if (!ty || ty.type === "any") {
    return "";
  }

  if (isExpressionValue(value)) {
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
    return ty.values.some((candidate) => JSON.stringify(candidate) === JSON.stringify(value))
      ? ""
      : `${label} must be one of ${describeType(ty)}`;
  }

  if (ty.type === "range") {
    const baseError = validateValueType(value, ty.base, label);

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

    for (let i = 0; i < value.length; i++) {
      const error = validateValueType(value[i], ty.items, `${label}[${String(i)}]`);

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

    for (const [key, nested] of Object.entries(value)) {
      const error = validateValueType(nested, ty.values, `${label}.${key}`);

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

    for (const [key, field] of Object.entries(ty.fields)) {
      const nested = value[key];

      if (isEmpty(nested)) {
        if (field.required) {
          return `${label}.${key} is required`;
        }

        continue;
      }

      const error = validateValueType(nested, field.ty, `${label}.${key}`);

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

      const error = validateValueType(nested, ty.additional, `${label}.${key}`);

      if (error) {
        return error;
      }
    }

    return "";
  }

  if (ty.type === "file") {
    return isPlainRecord(value) && typeof value.id === "string" && typeof value.path === "string"
      ? ""
      : `${label} must be a file descriptor`;
  }

  return ty.variants.some((variant) => !validateValueType(value, variant, label))
    ? ""
    : `${label} must match ${describeType(ty)}`;
}

function isPlainRecord(value: unknown): value is JsonRecord {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isExpressionValue(value: unknown): boolean {
  return isWorkflowExpressionValue(value);
}
</script>
