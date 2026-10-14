/** Typed actions and invocation-scoped services for Runinator packages. */
import fs from "node:fs";
import path from "node:path";
import {randomUUID} from "node:crypto";
import {performance} from "node:perf_hooks";
import {setTimeout as sleep} from "node:timers/promises";

export const PROTOCOL_VERSION = 1;

export class ProviderError extends Error {
  constructor(code, key, message) {
    super(message);
    this.code = code;
    this.key = key;
  }
}

export class ErrorDescriptor {
  constructor(code, key, summary) { Object.assign(this, {code, key, summary}); }
  error(detail) {
    return new ProviderError(this.code, this.key,
      detail === undefined ? this.summary : `${this.summary}: ${detail}`);
  }
}

function invalid(location, message) {
  throw new ProviderError("FUNC001", "packages.invalid_request", `${location}: ${message}`);
}

/** Validate a portable Runinator value type without coercing JSON values. */
export function validate(type, value, location = "value") {
  const tag = type.type;
  if (tag === "any") { encode(value); return value; }
  if (tag === "null") { if (value !== null) invalid(location, "expected null"); return value; }
  if (["string", "boolean", "integer", "number"].includes(tag)) {
    const expected = tag === "integer" ? "number" : tag;
    if (typeof value !== expected || expected === "number" &&
        (!Number.isFinite(value) || tag === "integer" && !Number.isSafeInteger(value))) {
      invalid(location, `expected ${tag}`);
    }
    return value;
  }
  if (tag === "enum") {
    if (!type.values.some(item => Object.is(item, value))) invalid(location, "unknown enum value");
    return value;
  }
  if (tag === "union") {
    for (const variant of type.variants) {
      try { return validate(variant, value, location); }
      catch (error) { if (!(error instanceof ProviderError)) throw error; }
    }
    invalid(location, "no union variant matched");
  }
  if (tag === "array") {
    if (!Array.isArray(value)) invalid(location, "expected array");
    return value.map((item, index) => validate(type.items, item, `${location}[${index}]`));
  }
  if (tag === "map" || tag === "struct") {
    if (!value || typeof value !== "object" || Array.isArray(value)) invalid(location, "expected object");
    const result = Object.create(null);
    if (tag === "struct") {
      for (const [name, field] of Object.entries(type.fields)) {
        if (!Object.hasOwn(value, name)) {
          if (Object.hasOwn(field, "default_value")) result[name] = validate(field.ty, field.default_value, `${location}.${name}`);
          else if (field.required) invalid(`${location}.${name}`, "required field is missing");
        }
      }
    }
    for (const [name, item] of Object.entries(value)) {
      const field = tag === "map" ? type.values : type.fields[name]?.ty ?? type.additional;
      if (!field) invalid(`${location}.${name}`, "unknown field");
      result[name] = validate(field, item, `${location}.${name}`);
    }
    return result;
  }
  invalid(location, `unsupported type ${tag}`);
}

export function encode(value) {
  let result;
  try { result = JSON.stringify(value, (_, item) => {
    if (typeof item === "number" && !Number.isFinite(item) ||
        ["bigint", "undefined", "function", "symbol"].includes(typeof item)) {
      throw new ProviderError("FUNC007", "packages.invalid_output", "value is not finite JSON");
    }
    return item;
  }); } catch (error) {
    if (error instanceof ProviderError) throw error;
    throw new ProviderError("FUNC007", "packages.invalid_output", error.message);
  }
  if (result === undefined) throw new ProviderError("FUNC007", "packages.invalid_output", "value is not JSON");
  return result;
}

/** Context only exposes services scoped to the current invocation. */
export class Context {
  #started = performance.now();
  #emit;
  constructor(request, emit = frame => process.stdout.write(encode(frame) + "\n")) {
    this.request = request;
    this.#emit = emit;
  }
  get workspace() { return this.request.workspace_path ?? null; }
  get idempotencyKey() { return this.request.idempotency_key ?? null; }
  get deadlineSeconds() {
    const remaining = this.request.timeout_secs - (performance.now() - this.#started) / 1000;
    if (!Number.isFinite(remaining) || remaining <= 0) {
      throw new ProviderError("FUNC005", "packages.invocation_timeout", "invocation deadline expired");
    }
    return remaining;
  }
  checkpoint() {
    const directory = this.request.events_jsonl_path && path.dirname(this.request.events_jsonl_path);
    if (directory && fs.existsSync(path.join(directory, "cancel.signal"))) {
      throw new ProviderError("FUNC006", "packages.invocation_canceled", "invocation canceled");
    }
    void this.deadlineSeconds;
  }
  operationKey(explicit) {
    const key = explicit ?? this.idempotencyKey;
    if (typeof key !== "string" || !key.trim()) invalid("operation_key", "an idempotency key is required");
    return key;
  }
  emit(event) { this.checkpoint(); this.#emit({protocol: 1, kind: "event", event}); }
  message(message) { this.emit({type: "message", message}); }
  progress(kind, payload = null) { this.emit({type: "progress", kind, payload}); }
  artifact(name, content, options = {}) {
    if (!name || name === "." || name === ".." || /[/\\\0]/.test(name)) invalid("artifact.name", "must be a filename");
    this.checkpoint();
    fs.mkdirSync(this.request.artifact_dir, {recursive: true});
    const target = path.join(this.request.artifact_dir, name);
    // exclusive creation prevents following an existing symlink outside the artifact directory.
    fs.writeFileSync(target, content, {flag: "wx"});
    this.emit({type: "artifact", name, uri: target, size_bytes: fs.statSync(target).size,
      mime_type: options.mimeType ?? "application/octet-stream", metadata: options.metadata ?? {}});
    return target;
  }
  async exec(request) {
    this.checkpoint();
    if (!Array.isArray(request.argv) || !request.argv.length ||
        request.argv.some(arg => typeof arg !== "string" || arg.includes("\0"))) invalid("argv", "expected nonempty argument array");
    const id = randomUUID().replaceAll("-", "");
    const response = path.join(path.dirname(this.request.events_jsonl_path), `host-${id}.json`);
    this.#emit({protocol: 1, kind: "host_request", id, service: "process", argv: request.argv,
      cwd: request.cwd ?? null, environment: request.environment ?? {}, remove_environment: request.removeEnvironment ?? []});
    while (!fs.existsSync(response)) { this.checkpoint(); await sleep(Math.min(20, this.deadlineSeconds * 1000)); }
    this.checkpoint();
    const file = fs.openSync(response, "r");
    let bytes;
    try {
      const buffer = Buffer.alloc(8 * 1024 * 1024 + 1);
      const size = fs.readSync(file, buffer, 0, buffer.length, 0);
      if (size === buffer.length) invalid("host_response", "exceeded 8 MiB");
      bytes = buffer.subarray(0, size);
    } finally { fs.closeSync(file); fs.unlinkSync(response); }
    const frame = JSON.parse(bytes.toString("utf8"));
    if (frame.protocol !== 1 || frame.kind !== "host_response" || frame.id !== id) invalid("host_response", "invalid response frame");
    if (Object.hasOwn(frame, "error")) throw new ProviderError("FUNC004", "packages.reported_error", String(frame.error));
    return frame.result;
  }
}

/** Wrap a handler in typed validation; the Node adapter calls this as an ordinary export. */
export function action(contract, handler) {
  if (typeof contract === "function") {
    const fn = contract;
    const callable = async (input, context) => fn(input, context instanceof Context ? context : new Context(context.request ?? context));
    callable.__runinator_invoke__ = async (input, context, declaration) => {
      const fields = Object.fromEntries(declaration.input.map(item => [item.name,
        {ty: item.type, required: item.required, ...(Object.hasOwn(item, "default_value") ? {default_value: item.default_value} : {})}]));
      const args = validate({type: "struct", fields}, input, "input");
      const result = await callable(args, context);
      const wire = result == null && declaration.output.length === 0 ? {} : result !== null && typeof result === "object" && !Array.isArray(result) ? result : {result};
      const outputFields = Object.fromEntries(declaration.output.map(item => [item.name, {ty: item.type, required: true}]));
      try { return validate({type: "struct", fields: outputFields, ...(declaration.open_results ? {additional: {type: "any"}} : {})}, wire, "output"); }
      catch (error) { throw new ProviderError("FUNC007", "packages.invalid_output", error.message); }
    };
    return callable;
  }
  const callable = async (input, context) => {
    const args = validate(contract.input, input, "input");
    const result = await handler(args, context instanceof Context ? context : new Context(context.request ?? context));
    if (contract.output === null) {
      if (result !== undefined && result !== null) invalid("output", "void action returned a value");
      return {};
    }
    let normalized;
    try { normalized = validate(contract.output, result, "output"); }
    catch (error) { throw new ProviderError("FUNC007", "packages.invalid_output", error.message); }
    return contract.output.type === "struct" ? normalized : {result: normalized};
  };
  callable.contract = contract;
  return callable;
}
