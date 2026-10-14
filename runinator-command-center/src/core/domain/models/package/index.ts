import type { JsonValue } from "../../json";
import type { ProviderMetadata } from "../provider/provider-metadata";
import type { ActionParameterMetadata, ActionResultMetadata } from "../provider/action-metadata";

// code packages: immutable code published to the platform and invoked as ordinary actions.
// mirrors runinator-models/src/packages.rs; the wire names are the contract.

// a named package. carries no code itself — versions do — so aliases and grants have something
// stable to point at while versions come and go.
export interface CodePackage {
  id: string;
  org_id?: string | null;
  namespace?: string | null;
  name: string;
  description?: string | null;
  // the version the default alias resolves to, denormalised so a list needs no join.
  latest_version?: number | null;
  created_at: string;
  updated_at: string;
}

// how a package's code runs.
export interface PackageRuntimeSpec {
  runtime: string;
  sdk?: { version: string } | null;
  image?: string | null;
  execution?: "host" | "container";
  command?: string[];
  prepare?: string[][];
}

// what one invocation may consume. every field has a value: an omitted limit means "the default",
// never "unlimited".
export interface PackageResourceLimits {
  timeout_seconds: number;
  memory_mb: number;
  cpu_millis: number;
  pids: number;
  tmp_mb: number;
  network: boolean;
}

// one immutable release, pinned to exactly one artifact.
export interface PackageVersion {
  id: string;
  package_id: string;
  version: number;
  artifact_digest: string;
  manifest?: JsonValue;
  runtime: PackageRuntimeSpec;
  published_by?: string | null;
  created_at: string;
}

// one callable entry point.
export interface PackageExport {
  implementation?: "handler" | "inline_code";
  id: string;
  version_id: string;
  name: string;
  handler: string;
  description?: string | null;
  input?: PackageParameter[];
  output?: PackageResult[];
  limits?: PackageResourceLimits;
}

// Callable schemas reuse the same metadata as provider actions.
export type PackageParameter = Omit<ActionParameterMetadata, "required" | "secret"> &
  Partial<Pick<ActionParameterMetadata, "required" | "secret">>;
export type PackageResult = ActionResultMetadata;

// the one mutable part of a published package. moving it changes what *new* calls resolve to and
// nothing else — a compiled workflow recorded the version it was built against.
export interface PackageAlias {
  id: string;
  package_id: string;
  name: string;
  version_id: string;
  version: number;
  created_at: string;
  updated_at: string;
}

// a package with everything under it.
export interface PackageDetail extends CodePackage {
  versions?: PackageVersion[];
  aliases?: PackageAlias[];
  // exports of whatever the default alias points at.
  exports?: PackageExport[];
}

// one published export, flattened. this is what the catalog lists and what an author calls.
export interface PackageCatalogEntry {
  implementation?: "handler" | "inline_code";
  package_id: string;
  package_name: string;
  namespace?: string | null;
  version_id: string;
  version: number;
  export_id: string;
  export_name: string;
  artifact_digest: string;
  description?: string | null;
  input?: PackageParameter[];
  output?: PackageResult[];
  aliases?: string[];
  provider?: ProviderMetadata | null;
}

// the stored bytes, addressed by content.
export interface PackageArtifact {
  digest: string;
  size_bytes: number;
  uri: string;
  media_type: string;
  created_at: string;
}

// the fully qualified package name, `namespace.name` or just `name`.
export function qualifiedPackageName(pkg: { namespace?: string | null; name: string }): string {
  return pkg.namespace ? `${pkg.namespace}.${pkg.name}` : pkg.name;
}

// the dotted call an author writes, e.g. `packages.image-tools.resize`.
export function packageCallPath(entry: PackageCatalogEntry): string {
  const pkg = entry.namespace ? `${entry.namespace}.${entry.package_name}` : entry.package_name;
  return `${entry.provider?.name ?? `packages.${pkg}`}.${entry.export_name}`;
}

// the short digest shown in a table. a full sha-256 is 71 characters and tells a reader nothing the
// first few do not.
export function shortDigest(digest: string): string {
  const hex = digest.startsWith("sha256:") ? digest.slice("sha256:".length) : digest;
  return hex.slice(0, 12);
}

export interface PackagePreparationObservation {
  binding: {
    package_id: string;
    version_id: string;
    version: number;
    export_id: string;
    export_name: string;
    artifact_digest: string;
  };
  cache_identity: string;
  state: "preparing" | "ready" | "failed" | "canceled" | "evicted";
  started_at: string;
  updated_at: string;
  duration_millis: number;
  cache_hit: boolean;
  error_code: string | null;
  error_summary?: string | null;
}
export interface PackageWorkerPreparation {
  replica_id: string;
  runtime_id: string;
  worker_name: string;
  last_heartbeat_at: string;
  stale: boolean;
  observation: PackagePreparationObservation;
}
