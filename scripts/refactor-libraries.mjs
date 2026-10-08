#!/usr/bin/env node

import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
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
Follow one-type-per-file and paired-test conventions. Do not commit, push, deploy,
run cargo clean, or spawn other agents. The runner owns verification and commits.
Make useful changes where justified; do not force cosmetic churn. Finish with a
concise report of changes, dead-code evidence, utility ownership, tests, and limitations.`;
  writeFileSync(resolve(logs, `${pkg.name}.prompt.txt`), prompt);
  console.log(`[${index + 1}/${queue.length}] ${pkg.name}`);
  const before = capture("git", ["rev-parse", "HEAD"]);
  const log = resolve(logs, `${pkg.name}.jsonl`);
  const result = spawnSync("codex", ["exec", "--ephemeral", "--json", "--color", "never",
    "--sandbox", "workspace-write", "--approve-for-me", "-C", root,
    "-m", process.env.RUNINATOR_CODEX_MODEL || "gpt-6.1-sol",
    "-c", 'model_reasoning_effort="low"',
    "-o", resolve(logs, `${pkg.name}.report.txt`), "-"],
  { cwd: root, input: prompt, encoding: "utf8", maxBuffer: 128 * 1024 * 1024 });
  writeFileSync(log, (result.stdout || "") + (result.stderr || ""));
  if (result.error || result.status !== 0) {
    throw new Error(`Codex failed for ${pkg.name}; inspect ${log}. ${result.error || ""}`);
  }
  if (capture("git", ["rev-parse", "HEAD"]) !== before) throw new Error("Agent unexpectedly committed; inspect repository.");
  const tracked = capture("git", ["diff", "--name-only", "HEAD", "-z"]).split("\0").filter(Boolean);
  const untracked = capture("git", ["ls-files", "--others", "--exclude-standard", "-z"]).split("\0").filter(Boolean);
  const paths = [...new Set([...tracked, ...untracked])];
  if (paths.some((path) => path !== "Cargo.lock" && !path.startsWith(`${directory}/`) && !path.startsWith("runinator-platform/"))) {
    throw new Error(`Out-of-scope changes after ${pkg.name}; preserved for inspection.`);
  }
  if (!paths.length) continue;
  run("cargo", ["fmt", "--all", "--check"]);
  run("cargo", ["check", "-p", pkg.name, "--all-targets"]);
  run("cargo", ["clippy", "-p", pkg.name, "--all-targets"]);
  run("cargo", ["test", "-p", pkg.name]);
  if (paths.some((path) => path.startsWith("runinator-platform/"))) run("cargo", ["test", "--workspace"]);
  run("python3", ["scripts/check-rust-type-layout.py"]);
  run("git", ["add", "--", ...paths]);
  run("git", ["commit", "-m", `refactor(${pkg.name}): simplify library implementation`]);
  run("git", ["push", "origin", "main"]);
}
run("cargo", ["fmt", "--all", "--check"]);
run("cargo", ["test", "--workspace"]);
if (process.platform === "darwin") run("cargo", ["clean"]);
console.log(`Completed ${queue.length} library passes. Reports: ${logs}`);
