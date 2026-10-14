import fs from "node:fs";
import path from "node:path";
import {spawnSync} from "node:child_process";
const [adapter, environment] = process.argv.slice(2);
const output = path.join(environment, "node");
fs.cpSync(adapter, output, {recursive: true, filter: source => !source.split(path.sep).includes("node_modules")});
if (fs.existsSync(path.join(adapter, "tsconfig.json"))) {
  if (!fs.existsSync(path.join(adapter, "package-lock.json"))) throw new Error("TypeScript SDK packages require package-lock.json");
  const run = (command, args) => {
    const result = spawnSync(command, args, {cwd: adapter, stdio: "inherit", env: {...process.env, npm_config_cache: path.join(environment, "npm-cache")}});
    if (result.error) throw result.error;
    if (result.status !== 0) process.exit(result.status ?? 1);
  };
  run(process.platform === "win32" ? "npm.cmd" : "npm", ["ci", "--ignore-scripts", "--no-audit", "--no-fund"]);
  run(process.execPath, [path.join(adapter, "node_modules/typescript/bin/tsc"), "--project", path.join(adapter, "tsconfig.json"), "--outDir", output]);
}
