import type { ZipBinaryEntry } from "./zip";

const sourceExtensions = new Set([
  "py",
  "rs",
  "js",
  "mjs",
  "cjs",
  "ts",
  "mts",
  "cts",
  "sh",
  "bash",
  "lisp",
  "cl",
  "cob",
  "cbl",
  "c",
  "h",
  "cpp",
  "cc",
  "cxx",
  "hpp",
  "f",
  "for",
  "f90",
  "f95",
  "f03",
  "f08",
  "adb",
  "ads",
  "hs",
  "ml",
  "mli",
  "erl",
  "hrl",
  "escript",
  "rb",
  "rbs",
  "pl",
  "pm",
  "php",
  "go",
  "swift",
  "ps1",
  "psm1",
  "cs",
  "fs",
  "fsx",
  "vb",
]);
const generatedDirectories = new Set([
  "target",
  "build",
  "node_modules",
  "__pycache__",
  ".venv",
  "venv",
  "obj",
  ".runinator-sdk",
]);

// A package-root API file declares the complete public surface of a large source archive.
export function packageSchemaSources(entries: ZipBinaryEntry[]): Record<string, string> {
  const roots = entries.filter(
    (entry) => entry.name.startsWith("runinator-api.") && !entry.name.includes("/"),
  );
  const files = roots.length
    ? roots
    : entries.filter((entry) => {
        const parts = entry.name.split("/");
        return (
          !parts.includes("runinator_sdk") &&
          !parts.some((part) => generatedDirectories.has(part)) &&
          sourceExtensions.has(entry.name.split(".").at(-1)?.toLowerCase() ?? "")
        );
      });
  const decoder = new TextDecoder("utf-8", { fatal: true });
  return Object.fromEntries(
    files.map((entry) => {
      try {
        return [entry.name, decoder.decode(entry.content)];
      } catch {
        throw new Error(`Schema source ${entry.name} must be UTF-8 text.`);
      }
    }),
  );
}
