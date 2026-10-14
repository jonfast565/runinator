//! the node runtime adapter.

use super::RuntimeAdapter;

pub struct Node;

impl RuntimeAdapter for Node {
    fn family(&self) -> &'static str {
        "node"
    }

    fn default_image(&self, version: &str) -> String {
        let version = if version.is_empty() { "22" } else { version };
        format!("node:{version}-slim")
    }

    fn shim_filename(&self) -> &'static str {
        "_runinator_shim.mjs"
    }

    fn shim_source(&self) -> &'static str {
        SHIM
    }

    fn command(&self, runtime_dir: &str) -> Vec<String> {
        vec!["node".into(), format!("{runtime_dir}/_runinator_shim.mjs")]
    }
}

// the handler is dotted in the manifest whatever the runtime, so it reads the same across
// languages; here the last segment is the export and the rest is the module path.
const SHIM: &str = r#"// Loads and calls one code package export.
import { readFile, writeFile, stat, rename } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import path from "node:path";

async function main() {
  const sourcePath = process.env.RUNINATOR_PACKAGE;
  const packagePath = process.argv[2] ?? sourcePath;
  const handler = process.env.RUNINATOR_HANDLER;
  const inputPath = process.env.RUNINATOR_INPUT;
  const outputPath = process.env.RUNINATOR_OUTPUT;

  const dot = handler.lastIndexOf(".");
  if (dot <= 0) {
    throw new Error(`handler must be '<module>.<function>', got ${handler}`);
  }
  const modulePath = handler.slice(0, dot).split(".").join(path.sep);
  const exportName = handler.slice(dot + 1);

  const payload = JSON.parse(await readFile(inputPath, "utf8"));
  if (payload.protocol !== 1 || payload.kind !== "invoke") {
    throw new Error("unsupported invocation protocol");
  }
  const args = payload.input ?? {};
  if (typeof args !== "object" || Array.isArray(args)) {
    throw new Error("input must be an object");
  }

  // Resolve the module once. Import failures must preserve the module's original error.
  const resolved = await importFirst(packagePath, modulePath);
  const fn = resolved[exportName];
  if (typeof fn !== "function") {
    throw new Error(`module ${modulePath} has no export ${exportName}`);
  }

  let result;
  let manifest;
  try { manifest = JSON.parse(await readFile(path.join(sourcePath, "runinator-package.json"), "utf8")); }
  catch (error) { if (error.code !== "ENOENT") throw error; }
  let invocation = fn.__runinator_invoke__;
  if (!invocation && manifest?.runtime.sdk) {
    const {action} = await import(pathToFileURL(path.join(packagePath, ".runinator-sdk/javascript/index.mjs")).href);
    invocation = action(fn).__runinator_invoke__;
  }
  if (typeof invocation === "function") {
    const declaration = manifest?.exports.find(item => item.handler === handler);
    if (!declaration) throw new Error(`manifest has no export for ${handler}`);
    result = await invocation(args, payload.context ?? {}, declaration);
  } else {
    result = await fn(args, payload.context ?? {});
  }
  await writeFile(outputPath, JSON.stringify(result ?? null, (_, value) => {
    if (typeof value === "number" && !Number.isFinite(value)) {
      throw Object.assign(new Error("output contains a non-finite number"), {code:"FUNC007", key:"packages.invalid_output"});
    }
    return value;
  }), "utf8");
}

// Extension resolution is passive; a module that exists is imported exactly once.
async function importFirst(packagePath, modulePath) {
  const candidates = [".mjs", ".js", "/index.mjs", "/index.js"];
  for (const suffix of candidates) {
    const full = path.resolve(packagePath, modulePath + suffix);
    if (!full.startsWith(path.resolve(packagePath) + path.sep)) {
      throw new Error("handler escapes the package root");
    }
    try {
      if (!(await stat(full)).isFile()) continue;
    } catch (error) {
      if (error.code === "ENOENT" || error.code === "ENOTDIR") continue;
      throw error;
    }
    return await import(pathToFileURL(full).href);
  }
  throw new Error(`cannot resolve module ${modulePath}`);
}

main().catch(async (error) => {
  const code = String(error?.code ?? "FUNC004");
  const report = {protocol:1, kind:"error", code:/^[A-Z]+[0-9]{3,}$/.test(code) ? code : "FUNC004",
    key:String(error?.key ?? "packages.reported_error"), message:Array.from(String(error?.message ?? error)).slice(0,8192).join("")};
  const target = path.join(path.dirname(process.env.RUNINATOR_OUTPUT), "error.json");
  try {
    await writeFile(target + ".partial", JSON.stringify(report), "utf8");
    await rename(target + ".partial", target);
  } catch {}
  console.error(error?.stack ?? String(error));
  process.exitCode = 1;
});
"#;
