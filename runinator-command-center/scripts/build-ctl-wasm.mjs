import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { format, resolveConfig } from "prettier";

const commandCenter = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const workspace = resolve(commandCenter, "..");
const output = resolve(commandCenter, "src/core/console/wasm");
const built = resolve(workspace, "target/wasm32-unknown-unknown/release/runinator_ctl_wasm.wasm");
const lock = await readFile(resolve(workspace, "Cargo.lock"), "utf8");
const version = lock.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/)?.[1];
const tool = spawnSync("wasm-bindgen", ["--version"], { encoding: "utf8" });

if (!version || tool.status !== 0 || tool.stdout.trim() !== `wasm-bindgen ${version}`) {
  console.error(
    `Install the matching WASM tool: cargo install --locked --version ${version ?? "<Cargo.lock version>"} wasm-bindgen-cli`,
  );
  process.exit(1);
}

const cargo = spawnSync(
  "cargo",
  [
    "build",
    "--locked",
    "--release",
    "--target",
    "wasm32-unknown-unknown",
    "-p",
    "runinator-ctl-wasm",
  ],
  { cwd: workspace, stdio: "inherit" },
);

if (cargo.status !== 0) {
  process.exit(cargo.status ?? 1);
}

await mkdir(output, { recursive: true });
const bindgen = spawnSync(
  "wasm-bindgen",
  [built, "--target", "web", "--out-dir", output, "--out-name", "runinator_ctl_wasm"],
  { cwd: workspace, stdio: "inherit" },
);

if (bindgen.status !== 0) {
  process.exit(bindgen.status ?? 1);
}

for (const name of [
  "runinator_ctl_wasm.js",
  "runinator_ctl_wasm.d.ts",
  "runinator_ctl_wasm_bg.wasm.d.ts",
]) {
  const bindings = resolve(output, name);
  await writeFile(
    bindings,
    await format(await readFile(bindings, "utf8"), {
      ...(await resolveConfig(bindings)),
      filepath: bindings,
    }),
  );
}
