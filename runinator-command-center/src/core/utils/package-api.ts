import type { ActionMetadata, PackageCatalogEntry, RuninatorType } from "../domain/models";
import { qualifiedPackageName } from "../domain/models";
import { describeType } from "./typed-value";

// API references show complete records; compact labels elsewhere keep their existing limits.
export function apiType(type: RuninatorType | undefined): string {
  return describeType(type, 0, {
    maxStructFields: Infinity,
    maxDepth: Infinity,
    includeAdditional: true,
    arrayStyle: "generic",
  });
}

export function callableSignature(action: ActionMetadata): string {
  const inputs = action.parameters.map((parameter) => {
    const defaultValue = parameter.default_value;
    const defaultText =
      defaultValue !== undefined && defaultValue !== null
        ? ` = ${JSON.stringify(defaultValue)}`
        : "";
    return `    ${parameter.name}${parameter.required ? "" : "?"}: ${apiType(parameter.type)}${defaultText},`;
  });
  const output = action.results.length
    ? `{ ${action.results.map((result) => `${result.name}: ${apiType(result.type)}`).join("; ")}${action.open_results ? "; …" : ""} }`
    : "()";
  return `fn ${action.function_name}(${inputs.length ? `\n${inputs.join("\n")}\n` : ""}) -> ${output}`;
}

export function callableExample(
  action: ActionMetadata,
  entry?: PackageCatalogEntry | null,
): string {
  const argumentsText = action.parameters
    .filter((parameter) => parameter.required)
    .map((parameter) => `    ${parameter.name}: params.${parameter.name},`);
  const call = `${entry ? "api" : "provider"}.${action.function_name}(${argumentsText.length ? `\n${argumentsText.join("\n")}\n` : ""})`;
  return entry
    ? `import packages ${qualifiedPackageName({ namespace: entry.namespace, name: entry.package_name })} @revision(${String(entry.version)}) as api\n\n${call}`
    : call;
}
