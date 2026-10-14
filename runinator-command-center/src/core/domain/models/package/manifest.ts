import type { ProviderMetadata, ProviderRuntimeMetadata } from "../provider/provider-metadata";
import type { ActionMetadata } from "../provider/action-metadata";

// the `runinator-package.json` a package declares itself with, and the publish request it
// describes.
//
// mirrors `runinator-pack::packages::manifest`. the rules here are the ones the backend would
// reject on anyway — they are repeated so the dialog can say what is wrong before it uploads
// several megabytes of archive, not because the client is trusted to enforce them.

import type { PackageExport, PackageResourceLimits, PackageRuntimeSpec } from "./index";
import { jsonValuesEqual } from "../../../utils/json";

/// the alias a publish moves when the manifest names none.
export const DEFAULT_ALIAS = "latest";

export const MANIFEST_FILE = "runinator-package.json";

/// one export as a manifest declares it, before the server assigns it ids.
export type NewPackageExport = Pick<PackageExport, "name" | "handler"> &
  Partial<Pick<PackageExport, "description" | "input" | "output" | "implementation">> & {
    limits?: Partial<PackageResourceLimits>;
  };

export interface PackageManifest {
  name: string;
  namespace: string;
  description?: string | null;
  runtime: PackageRuntimeSpec;
  exports: NewPackageExport[];
  provider?: Omit<ProviderMetadata, "metadata"> & { metadata?: ProviderRuntimeMetadata };
  /// the alias to move onto the published version. `null` publishes without moving anything, which
  /// is how a release is staged before promotion.
  alias?: string | null;
  /// extra paths left out of the archive. read by the compiler, not by a publish from a zip that is
  /// already built, so it is carried through untouched.
  exclude?: string[];
}

export interface NewPackage {
  name: string;
  namespace: string;
  description?: string | null;
}

export interface NewPackageVersion {
  package: NewPackage;
  artifact_digest: string;
  /// the manifest kept verbatim, so a republish can be compared against what was published.
  manifest: PackageManifest;
  runtime: PackageRuntimeSpec;
  exports: NewPackageExport[];
  alias?: string | null;
}

/// the publish request a manifest describes, for an archive with the given digest.
export function publishRequest(
  manifest: PackageManifest,
  artifactDigest: string,
): NewPackageVersion {
  return {
    // the server stamps the caller's org; a manifest never names one, so a publish cannot land in
    // an org the publisher does not belong to.
    package: {
      name: manifest.name,
      namespace: manifest.namespace,
      description: manifest.description ?? null,
    },
    artifact_digest: artifactDigest,
    manifest,
    runtime: manifest.runtime,
    exports: manifest.exports,
    alias: manifest.alias === undefined ? DEFAULT_ALIAS : manifest.alias,
  };
}

/// read a manifest out of json text, rejecting anything that would publish something unaddressable
/// or uncallable.
export function parseManifest(text: string): PackageManifest {
  let parsed: unknown;

  try {
    parsed = JSON.parse(text);
  } catch (error) {
    throw new Error(`${MANIFEST_FILE} is not valid json`, { cause: error });
  }

  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error(`${MANIFEST_FILE} must be a json object`);
  }

  const manifest = parsed as PackageManifest;
  validateManifest(manifest);
  return manifest;
}

export function validateManifest(manifest: PackageManifest): void {
  // the value arrives as parsed json, so nothing about its shape is guaranteed yet; it is read
  // through a partial view until each field has been checked.
  const declared = manifest as Partial<PackageManifest>;
  validateIdent("package name", declared.name);

  validateNamespace(declared.namespace);

  const runtime: string | undefined = declared.runtime?.runtime;

  if (typeof runtime !== "string" || !runtime.trim()) {
    throw new Error("runtime must name a runtime");
  }

  if ("setup_script" in (declared.runtime ?? {})) {
    throw new Error("setup_script is unsupported; declare runtime.prepare commands");
  }

  if (declared.runtime?.execution && !["host", "container"].includes(declared.runtime.execution)) {
    throw new Error("execution must be host or container");
  }

  if (
    declared.runtime?.sdk != null &&
    (typeof declared.runtime.sdk !== "object" ||
      typeof declared.runtime.sdk.version !== "string" ||
      !declared.runtime.sdk.version.trim())
  ) {
    throw new Error("runtime.sdk must pin a nonempty SDK version");
  }

  if (declared.runtime?.prepare !== undefined && !Array.isArray(declared.runtime.prepare)) {
    throw new Error("runtime.prepare must be an array of commands");
  }

  if (declared.runtime?.command !== undefined && !Array.isArray(declared.runtime.command)) {
    throw new Error("runtime.command must be an argument array");
  }

  for (const command of [
    ...(declared.runtime?.prepare ?? []),
    ...(declared.runtime?.command?.length ? [declared.runtime.command] : []),
  ]) {
    if (
      !Array.isArray(command) ||
      !command.length ||
      typeof command[0] !== "string" ||
      !command[0].trim() ||
      command.some((argument) => typeof argument !== "string" || argument.includes("\0"))
    ) {
      throw new Error("runtime commands require a nonempty executable and string arguments");
    }
  }

  if (!Array.isArray(declared.exports) || declared.exports.length === 0) {
    throw new Error("a package must declare at least one export");
  }

  const seen = new Set<string>();

  for (const entry of declared.exports as Partial<NewPackageExport>[]) {
    validateIdent("export name", entry.name);

    if (!entry.handler?.trim()) {
      throw new Error(`export '${entry.name}' has no handler`);
    }

    if (seen.has(entry.name)) {
      throw new Error(`export '${entry.name}' is declared twice`);
    }

    seen.add(entry.name);
  }

  if (declared.alias != null) {
    validatePackageAlias(declared.alias);
  }

  if (declared.provider) {
    if (
      !declared.provider.name ||
      !Array.isArray(declared.provider.actions) ||
      declared.provider.actions.length !== declared.exports.length
    ) {
      throw new Error("provider must declare one action for every export");
    }

    const actionNames = new Set<string>();

    for (const action of declared.provider.actions as Partial<ActionMetadata>[]) {
      if (!action.function_name || actionNames.has(action.function_name)) {
        throw new Error("provider must declare every export exactly once");
      }

      actionNames.add(action.function_name);
      const entry = declared.exports.find((exported) => exported.name === action.function_name);

      if (
        !entry ||
        action.pure ||
        !jsonValuesEqual(action.parameters ?? [], entry.input ?? []) ||
        !jsonValuesEqual(action.results ?? [], entry.output ?? [])
      ) {
        throw new Error(
          `provider action '${action.function_name ?? ""}' must match its effectful export schema`,
        );
      }
    }
  }
}

export function validatePackageAlias(alias: string): void {
  validateIdent("alias", alias);
}

function validateNamespace(value: string | undefined): asserts value is string {
  if (!value) {
    throw new Error("code package must declare a dotted namespace");
  }

  if (value.length > 255) {
    throw new Error(`namespace '${value}' is longer than 255 characters`);
  }

  for (const segment of value.split(".")) {
    validateIdent("namespace segment", segment);
  }
}

// package, namespace, export, and alias names all become part of a dotted call path
// (`packages.<namespace>.<package>.<export>`), so they have to survive being split on `.`.
function validateIdent(what: string, value: string | undefined): asserts value is string {
  if (!value) {
    throw new Error(`${what} must not be empty`);
  }

  if (value.length > 64) {
    throw new Error(`${what} '${value}' is longer than 64 characters`);
  }

  if (!/^[A-Za-z]/.test(value)) {
    throw new Error(`${what} '${value}' must start with a letter`);
  }

  if (!/^[A-Za-z0-9_-]+$/.test(value)) {
    throw new Error(`${what} '${value}' may only contain letters, digits, '_', and '-'`);
  }
}
