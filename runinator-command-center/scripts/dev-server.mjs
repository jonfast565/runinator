import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const serviceUrl = (process.env.VITE_RUNINATOR_WS_URL ?? "http://127.0.0.1:8080").replace(
  /\/+$/,
  "",
);
let existing;
try {
  const response = await fetch("http://localhost:1420/__runinator_dev", {
    signal: AbortSignal.timeout(2000),
  });
  existing = await response.json();
} catch (error) {
  if (!(error instanceof TypeError) && error.name !== "TimeoutError") {
    throw new Error("Port 1420 is occupied by a different development server.", { cause: error });
  }
}

if (existing) {
  if (existing.workspace !== root || existing.serviceUrl !== serviceUrl) {
    throw new Error(
      "Port 1420 is serving a different workspace or backend. Stop that development server first.",
    );
  }
  console.log(`Reusing Command Center at http://localhost:1420 (API ${serviceUrl}).`);
} else {
  const child = spawn(
    process.execPath,
    [fileURLToPath(new URL("../node_modules/vite/bin/vite.js", import.meta.url))],
    {
      cwd: root,
      stdio: "inherit",
      env: process.env,
    },
  );
  for (const signal of ["SIGINT", "SIGTERM"]) {
    process.on(signal, () => child.kill(signal));
  }
  child.on("error", (error) => {
    console.error(error);
    process.exitCode = 1;
  });
  child.on("exit", (code) => {
    process.exitCode = code ?? 1;
  });
}
