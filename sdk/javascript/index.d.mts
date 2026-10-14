export type Json = null | boolean | number | string | Json[] | {[key: string]: Json};
export type ValueType =
  | {type: "string" | "integer" | "number" | "boolean" | "null" | "any"}
  | {type: "enum"; values: Json[]}
  | {type: "union"; variants: ValueType[]}
  | {type: "array"; items: ValueType}
  | {type: "map"; values: ValueType}
  | {type: "struct"; fields: Record<string, {ty: ValueType; required?: boolean; default_value?: Json}>; additional?: ValueType};
export interface InvocationRequest {
  timeout_secs: number;
  artifact_dir: string;
  events_jsonl_path: string;
  workspace_path?: string | null;
  idempotency_key?: string | null;
}
export interface ProcessRequest {
  argv: string[];
  cwd?: string | null;
  environment?: Record<string, string>;
  removeEnvironment?: string[];
}
export interface ProcessResult {
  status: number;
  stdout: string;
  stderr: string;
}
export interface ArtifactOptions {mimeType?: string; metadata?: Record<string, Json>}
export type Event =
  | {type: "message"; message: string}
  | {type: "progress"; kind: string; payload: Json}
  | {type: "artifact"; name: string; uri: string; size_bytes: number; mime_type: string; metadata: Record<string, Json>};
export interface ActionContract {input: ValueType; output: ValueType | null}
export type Action<I, O> = (input: I, context: Context) => O | Promise<O>;
export const PROTOCOL_VERSION: 1;
export class ProviderError extends Error {
  code: string; key: string;
  constructor(code: string, key: string, message: string);
}
export class ErrorDescriptor {
  code: string; key: string; summary: string;
  constructor(code: string, key: string, summary: string);
  error(detail?: string): ProviderError;
}
export class Context {
  readonly request: InvocationRequest;
  constructor(request: InvocationRequest, emit?: (frame: Json) => void);
  readonly workspace: string | null;
  readonly idempotencyKey: string | null;
  readonly deadlineSeconds: number;
  checkpoint(): void;
  operationKey(explicit?: string): string;
  emit(event: Event): void;
  message(message: string): void;
  progress(kind: string, payload?: Json): void;
  artifact(name: string, content: string | Uint8Array, options?: ArtifactOptions): string;
  exec(request: ProcessRequest): Promise<ProcessResult>;
}
export function validate(type: ValueType, value: unknown, location?: string): Json;
export function encode(value: unknown): string;
export function action<I, O>(contract: ActionContract, handler: Action<I, O>):
  ((input: I, context: Context | {request: InvocationRequest}) => Promise<Json>) & {contract: ActionContract};
export function action<I, O>(handler: Action<I, O>): Action<I, O>;
