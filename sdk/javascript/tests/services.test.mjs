import {test} from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {action, Context, encode, validate, ProviderError} from "../index.mjs";

const integer = {type: "integer"};
const input = {type: "struct", fields: {count: {ty: integer, required: true},
  label: {ty: {type: "string"}, default_value: "default"}}};

test("typed actions preserve defaults and wrap scalar results", async () => {
  const fn = action({input, output: integer}, (args, context) => {
    assert.equal(args.label, "default");
    assert.equal(context.operationKey(), "key");
    return args.count + 1;
  });
  assert.deepEqual(await fn({count: 4}, {request: {idempotency_key: "key"}}), {result: 5});
  await assert.rejects(fn({count: "4"}, {request: {}}), {code: "FUNC001"});
});

test("native action dispatch uses regenerated schemas", async () => {
  const fn = action(async args => args.count * 2);
  assert.deepEqual({...await fn.__runinator_invoke__({count: 3}, {request: {}}, {
    input: [{name: "count", type: integer, required: true}],
    output: [{name: "result", type: integer}]
  })}, {result: 6});
});

test("validation distinguishes missing, null, unknown and unsafe values", () => {
  for (const value of [{}, {count: null}, {count: true}, {count: 1, extra: 2}, {count: 2 ** 60}]) {
    assert.throws(() => validate(input, value), ProviderError);
  }
  assert.throws(() => encode({value: Infinity}), {code: "FUNC007"});
  assert.throws(() => encode({value: undefined}), {code: "FUNC007"});
  const record = validate({type: "map", values: integer}, JSON.parse('{"__proto__":1}'));
  assert.equal(record.__proto__, 1);
  assert.equal(Object.getPrototypeOf(record), null);
});

test("invalid output has the output error identity", async () => {
  const fn = action({input, output: integer}, () => "wrong");
  await assert.rejects(fn({count: 1}, {request: {}}), {code: "FUNC007"});
});

test("events, artifacts, host RPC and cancellation stay invocation scoped", async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "runinator-sdk-"));
  try {
    const frames = [];
    const context = new Context({timeout_secs: 10, artifact_dir: path.join(root, "artifacts"),
      events_jsonl_path: path.join(root, "events.jsonl")}, frame => {
      frames.push(frame);
      if (frame.kind === "host_request") fs.writeFileSync(path.join(root, `host-${frame.id}.json`),
        JSON.stringify({protocol: 1, kind: "host_response", id: frame.id, result: {stdout: "ok", stderr: "", status: 0}}));
    });
    context.message("hello");
    context.progress("working", {count: 1});
    const uri = context.artifact("data.bin", new Uint8Array([0, 255]));
    assert.deepEqual([...fs.readFileSync(uri)], [0, 255]);
    assert.throws(() => context.artifact("../escape", "x"), ProviderError);
    assert.deepEqual(await context.exec({argv: ["echo", "ok"]}), {stdout: "ok", stderr: "", status: 0});
    assert.equal(frames[0].protocol, 1);
    assert.equal(frames[2].event.type, "artifact");
    fs.writeFileSync(path.join(root, "cancel.signal"), "");
    assert.throws(() => context.checkpoint(), {code: "FUNC006"});
  } finally { fs.rmSync(root, {recursive: true, force: true}); }
});

test("deadline is enforced even without host requests", () => {
  assert.throws(() => new Context({timeout_secs: 0}).checkpoint(), {code: "FUNC005"});
});
