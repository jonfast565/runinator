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
import {
  describeType,
  validateJsonValueType as validateValueType,
} from "../../../core/utils/typed-value";
import { isWorkflowExpressionValue } from "../../../core/utils/rexrap-expression";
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
</script>
