#!/usr/bin/env node

import { spawn, spawnSync } from "node:child_process";
import { createWriteStream, mkdirSync, writeFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const list = args.includes("--list");
const selected = args.filter((arg) => !arg.startsWith("--"));
if (args.some((arg) => arg.startsWith("--") && arg !== "--list")) {
  throw new Error("Usage: node scripts/refactor-libraries.mjs [--list] [crate ...]");
}

function run(command, arguments_, options = {}) {
  const result = spawnSync(command, arguments_, {
    cwd: root, encoding: "utf8", stdio: "inherit", ...options,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} failed (${result.status})`);
  return result.stdout;
}

function capture(command, arguments_) {
  return run(command, arguments_, { stdio: ["ignore", "pipe", "inherit"] }).trim();
}

const metadata = JSON.parse(capture("cargo", ["metadata", "--no-deps", "--format-version", "1"]));
const members = new Set(metadata.workspace_members);
const libraries = metadata.packages.filter((pkg) => members.has(pkg.id)
  && pkg.targets.some((target) => target.kind.some((kind) => ["lib", "rlib", "cdylib", "staticlib", "proc-macro"].includes(kind))))
  .sort((a, b) => a.name.localeCompare(b.name));
for (const name of selected) {
  if (!libraries.some((pkg) => pkg.name === name)) throw new Error(`Unknown library: ${name}`);
}
const queue = libraries.filter((pkg) => !selected.length || selected.includes(pkg.name));
if (list) {
  console.log(queue.map((pkg) => pkg.name).join("\n"));
  process.exit(0);
}
if (capture("git", ["branch", "--show-current"]) !== "main") throw new Error("Run on main.");
if (capture("git", ["status", "--porcelain"])) throw new Error("Commit or preserve existing work before running.");

const logs = resolve(tmpdir(), `runinator-refactor-${Date.now()}`);
mkdirSync(logs, { recursive: true });
const started = Date.now();
const completed = [];
function progress(message) {
  const seconds = Math.floor((Date.now() - started) / 1000);
  console.log(`[${Math.floor(seconds / 60)}m ${seconds % 60}s | ${completed.length}/${queue.length} complete] ${message}`);
}

async function runCodex(arguments_, prompt, log, name) {
  const output = createWriteStream(log);
  const child = spawn("codex", arguments_, { cwd: root, stdio: ["pipe", "pipe", "pipe"] });
  child.stdout.on("data", (chunk) => output.write(chunk));
  child.stderr.on("data", (chunk) => {
    output.write(chunk);
    process.stderr.write(chunk);
  });
  const lines = createInterface({ input: child.stdout });
  lines.on("line", (line) => {
    try {
      const event = JSON.parse(line);
      if (event.item?.type === "agent_message") progress(event.item.text);
      else if (event.item?.type === "command_execution" && event.type === "item.started") progress(`${name}: ${event.item.command}`);
      else if (event.type === "error" || event.type === "turn.failed") progress(JSON.stringify(event));
    } catch { /* retain non-JSON output in the log. */ }
  });
  const heartbeat = setInterval(() => progress(`${name} running; completed: ${completed.join(", ") || "none"}`), 30000);
  const stop = () => child.kill("SIGTERM");
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  try {
    await new Promise((accept, reject) => {
      child.once("error", reject);
      child.once("close", (code, signal) => code === 0 ? accept() : reject(new Error(`Codex failed (${code ?? signal}); inspect ${log}`)));
      child.stdin.end(prompt);
    });
  } finally {
    clearInterval(heartbeat);
    process.removeListener("SIGINT", stop);
    process.removeListener("SIGTERM", stop);
    lines.close();
    await new Promise((accept) => output.end(accept));
  }
}

console.log(`Running ${queue.length} libraries sequentially. Logs: ${logs}`);
for (const [index, pkg] of queue.entries()) {
  const directory = relative(root, dirname(pkg.manifest_path));
  const prompt = `Refactor ONLY the library ${pkg.name} in ${directory}.
Read root AGENTS.md, docs/llm-map.md, the applicable scoped/family guides,
and relevant docs/agent-contracts.md sections before editing.
Inspect the whole library. Use behavior-preserving guard clauses; extract focused
functions where they simplify complex code; remove proven unused dead code;
eliminate duplication and reuse existing libraries and owned helpers.
Move reusable domain-neutral utility functions to runinator-platform only when
its ownership and dependency direction permit it. Domain-specific helpers belong
to their existing owner. Never introduce dependency cycles or remove public API,
feature-gated code, error descriptors, or externally used code without evidence.
Search callers across the repo read-only. Preserve cleanup, async behavior,
evaluation order, error contracts, serialization and supervisor compatibility.
Allowed edits: ${directory}/ and runinator-platform/ only. Cargo.lock may change
only as required by those manifests. Do not edit other libraries, root configuration,
generated/runtime files, or version files. Report deferred cross-crate work.
Follow one-type-per-file and paired-test conventions. Run only this library's
unit tests: cargo test -p ${pkg.name} --lib. Do not run other crates' tests,
integration tests, or workspace tests. Do not commit, push, deploy,
run cargo clean, or spawn other agents. The runner owns verification and commits.
Make useful changes where justified; do not force cosmetic churn. Finish with a
concise report of changes, dead-code evidence, utility ownership, tests, and limitations.`;
  writeFileSync(resolve(logs, `${pkg.name}.prompt.txt`), prompt);
  progress(`Starting [${index + 1}/${queue.length}] ${pkg.name}`);
  const before = capture("git", ["rev-parse", "HEAD"]);
  const log = resolve(logs, `${pkg.name}.jsonl`);
  await runCodex(["exec", "--ephemeral", "--json", "--color", "never",
    "--approve-for-me", "-C", root,
    "-m", process.env.RUNINATOR_CODEX_MODEL || "gpt-6.1-sol",
    "-c", 'model_reasoning_effort="low"',
    "-o", resolve(logs, `${pkg.name}.report.txt`), "-"], prompt, log, pkg.name);
  if (capture("git", ["rev-parse", "HEAD"]) !== before) throw new Error("Agent unexpectedly committed; inspect repository.");
  const tracked = capture("git", ["diff", "--name-only", "HEAD", "-z"]).split("\0").filter(Boolean);
  const untracked = capture("git", ["ls-files", "--others", "--exclude-standard", "-z"]).split("\0").filter(Boolean);
  const paths = [...new Set([...tracked, ...untracked])];
  if (paths.some((path) => path !== "Cargo.lock" && !path.startsWith(`${directory}/`) && !path.startsWith("runinator-platform/"))) {
    throw new Error(`Out-of-scope changes after ${pkg.name}; preserved for inspection.`);
  }
  progress(`${pkg.name}: running library unit tests`);
  run("cargo", ["test", "-p", pkg.name, "--lib"]);
  if (!paths.length) {
    completed.push(pkg.name);
    progress(`${pkg.name}: complete, no changes needed`);
    continue;
  }
  progress(`${pkg.name}: committing ${paths.length} changed files`);
  run("git", ["add", "--", ...paths]);
  run("git", ["commit", "-m", `refactor(${pkg.name}): simplify library implementation`]);
  run("git", ["push", "origin", "main"]);
  completed.push(pkg.name);
  progress(`${pkg.name}: complete, committed ${capture("git", ["rev-parse", "--short", "HEAD"])}`);
}
if (process.platform === "darwin") run("cargo", ["clean"]);
progress(`Completed: ${completed.join(", ")}. Reports: ${logs}`);
