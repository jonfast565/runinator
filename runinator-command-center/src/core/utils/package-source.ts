import type {
  CodePackage,
  PackageManifest,
  PackageRuntimeSpec,
  PackageVersion,
} from "../domain/models";
import { MANIFEST_FILE, parseManifest, qualifiedPackageName } from "../domain/models";
import type { TextEditorLanguage } from "../platform/text-editor";
import { createZip, MAX_EDITABLE_ARCHIVE_BYTES, type ZipBinaryEntry } from "./zip";

export interface PackageSourceFile extends ZipBinaryEntry {
  text: string | null;
}

export interface PackageSourceDraft {
  package: CodePackage;
  base: PackageVersion;
  files: PackageSourceFile[];
  original: PackageSourceFile[];
}

export interface PackageSourceChange {
  name: string;
  kind: "added" | "changed" | "removed";
}

export function sourceFile(name: string, content: Uint8Array): PackageSourceFile {
  validateSourcePath(name);
  let text: string | null = null;

  try {
    const decoded = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(content);

    if (!hasControlCharacters(decoded, true)) {
      text = decoded;
    }
  } catch {
    // binary files stay in the draft byte-for-byte.
  }

  return { name, content, text };
}

export function validateSourcePath(name: string): void {
  if (
    !name ||
    name.includes("\\") ||
    name.includes(":") ||
    hasControlCharacters(name) ||
    name.split("/").some((part) => !part || part === "." || part === "..")
  ) {
    throw new Error("Use a relative file path without empty segments, backslashes, or '..'.");
  }

  if (new TextEncoder().encode(name).byteLength > 0xffff) {
    throw new Error("File paths must fit the ZIP format's 65,535-byte name limit.");
  }
}

function hasControlCharacters(text: string, allowWhitespace = false): boolean {
  return Array.from(text).some(
    (character) =>
      character.charCodeAt(0) < 32 && (!allowWhitespace || !["\t", "\r", "\n"].includes(character)),
  );
}

export function createPackageSourceDraft(
  pkg: CodePackage,
  base: PackageVersion,
  entries: ZipBinaryEntry[],
): PackageSourceDraft {
  if (base.package_id !== pkg.id) {
    throw new Error("The selected version belongs to another package.");
  }

  const files = entries.map((entry) => sourceFile(entry.name, entry.content));
  const manifestFile = files.find((file) => file.name === MANIFEST_FILE);

  if (manifestFile?.text == null) {
    throw new Error("The source archive must contain " + MANIFEST_FILE + " at its root.");
  }

  // the version's stored manifest is authoritative, even if an archive upload supplied other text.
  const manifest = parseManifest(
    base.manifest == null ? manifestFile.text : JSON.stringify(base.manifest),
  );

  if (qualifiedPackageName(manifest) !== qualifiedPackageName(pkg)) {
    throw new Error("The published manifest does not match this package.");
  }

  const canonical = sourceFile(
    MANIFEST_FILE,
    new TextEncoder().encode(JSON.stringify(manifest, null, 2) + "\n"),
  );
  const normalized = files.map((file) => (file === manifestFile ? canonical : file));
  validateSourceFiles(normalized);
  return { package: pkg, base, files: normalized, original: normalized };
}

export function sourceManifest(draft: PackageSourceDraft): PackageManifest {
  const text = draft.files.find((file) => file.name === MANIFEST_FILE)?.text;

  if (text == null) {
    throw new Error("The draft has no readable " + MANIFEST_FILE + ".");
  }

  const manifest = parseManifest(text);

  if (qualifiedPackageName(manifest) !== qualifiedPackageName(draft.package)) {
    throw new Error("Keep this package's name and namespace when publishing a new version.");
  }

  return manifest;
}

export function updateSourceFile(
  draft: PackageSourceDraft,
  file: PackageSourceFile,
): PackageSourceDraft {
  const files = draft.files.filter((entry) => entry.name !== file.name).concat(file);
  validateSourceFiles(files);
  return { ...draft, files };
}

export function updateSourceText(
  draft: PackageSourceDraft,
  name: string,
  text: string,
): PackageSourceDraft {
  if (draft.files.find((file) => file.name === name)?.text === null) {
    throw new Error("Replace binary files using Upload files.");
  }

  return updateSourceFile(draft, sourceFile(name, new TextEncoder().encode(text)));
}

export function updateSourceRuntime(
  draft: PackageSourceDraft,
  runtime: PackageRuntimeSpec,
): PackageSourceDraft {
  const manifest = sourceManifestDocument(draft);
  return updateSourceText(
    draft,
    MANIFEST_FILE,
    JSON.stringify({ ...manifest, runtime }, null, 2) + "\n",
  );
}

function sourceManifestDocument(draft: PackageSourceDraft): Record<string, unknown> {
  const text = draft.files.find((file) => file.name === MANIFEST_FILE)?.text;
  const manifest: unknown = JSON.parse(text ?? "");

  if (!manifest || typeof manifest !== "object" || Array.isArray(manifest)) {
    throw new Error("The manifest must be a JSON object.");
  }

  return manifest as Record<string, unknown>;
}

export function sourceRuntime(draft: PackageSourceDraft): PackageRuntimeSpec {
  const runtime = sourceManifestDocument(draft).runtime as PackageRuntimeSpec | undefined;

  if (
    !runtime ||
    typeof runtime.runtime !== "string" ||
    (runtime.image != null && typeof runtime.image !== "string") ||
    (runtime.execution !== undefined && !["host", "container"].includes(runtime.execution)) ||
    (runtime.command !== undefined &&
      (!Array.isArray(runtime.command) ||
        runtime.command.some((argument) => typeof argument !== "string"))) ||
    (runtime.prepare !== undefined &&
      (!Array.isArray(runtime.prepare) ||
        runtime.prepare.some(
          (command) =>
            !Array.isArray(command) || command.some((argument) => typeof argument !== "string"),
        )))
  ) {
    throw new Error("Fix the runtime field shape in Advanced manifest to use the runtime editor.");
  }

  return runtime;
}

export function removeSourceFile(draft: PackageSourceDraft, name: string): PackageSourceDraft {
  if (name === MANIFEST_FILE) {
    throw new Error("The package manifest cannot be removed.");
  }

  return { ...draft, files: draft.files.filter((file) => file.name !== name) };
}

export function renameSourceFile(
  draft: PackageSourceDraft,
  name: string,
  next: string,
): PackageSourceDraft {
  if (name === MANIFEST_FILE || next === MANIFEST_FILE) {
    throw new Error("The package manifest cannot be renamed or replaced.");
  }

  validateSourcePath(next);

  if (draft.files.some((file) => file.name === next)) {
    throw new Error("A file already exists at that path.");
  }

  const file = draft.files.find((entry) => entry.name === name);

  if (!file) {
    throw new Error("Choose a file to rename.");
  }

  return updateSourceFile(removeSourceFile(draft, name), { ...file, name: next });
}

export function packageSourceChanges(draft: PackageSourceDraft): PackageSourceChange[] {
  const names = new Set([...draft.files, ...draft.original].map((file) => file.name));
  return [...names].sort().flatMap<PackageSourceChange>((name) => {
    const current = draft.files.find((file) => file.name === name);
    const original = draft.original.find((file) => file.name === name);

    if (!current) {
      return [{ name, kind: "removed" as const }];
    }

    if (!original) {
      return [{ name, kind: "added" as const }];
    }

    return bytesEqual(current.content, original.content)
      ? []
      : [{ name, kind: "changed" as const }];
  });
}

export async function packageSourcePublication(draft: PackageSourceDraft, alias: string | null) {
  validateSourceFiles(draft.files);
  const manifest = { ...sourceManifest(draft), alias };
  const files = updateSourceText(
    draft,
    MANIFEST_FILE,
    JSON.stringify(manifest, null, 2) + "\n",
  ).files;
  const entries = [...files].sort((left, right) =>
    left.name < right.name ? -1 : left.name > right.name ? 1 : 0,
  );
  const archiveSize = entries.reduce(
    (sum, file) =>
      sum + file.content.byteLength + 76 + 2 * new TextEncoder().encode(file.name).byteLength,
    22,
  );

  if (archiveSize > MAX_EDITABLE_ARCHIVE_BYTES) {
    throw new Error("The edited source archive exceeds the 64 MiB editor limit.");
  }

  return {
    manifest,
    alias,
    archive: await createZip(entries, { deterministic: true }).arrayBuffer(),
  };
}

function validateSourceFiles(files: PackageSourceFile[]): void {
  if (
    files.length > 10_000 ||
    files.reduce((sum, file) => sum + file.content.byteLength, 0) > MAX_EDITABLE_ARCHIVE_BYTES
  ) {
    throw new Error("The source editor supports up to 10,000 files and 64 MiB of expanded source.");
  }

  const names = new Set(files.map((file) => file.name));

  if (names.size !== files.length) {
    throw new Error("The draft contains duplicate file paths.");
  }

  for (const file of files) {
    validateSourcePath(file.name);
    const parts = file.name.split("/");

    for (let index = 1; index < parts.length; index += 1) {
      if (names.has(parts.slice(0, index).join("/"))) {
        throw new Error("A file path conflicts with a directory: " + file.name);
      }
    }
  }
}

function bytesEqual(left: Uint8Array, right: Uint8Array): boolean {
  return left.byteLength === right.byteLength && left.every((byte, index) => byte === right[index]);
}

export function isDependencyFile(name: string): boolean {
  const leaf = name.split("/").at(-1) ?? "";
  return /^(requirements.*\.(txt|lock)|pyproject\.toml|poetry\.lock|uv\.lock|Pipfile(\.lock)?|Cargo\.(toml|lock)|package(-lock)?\.json|yarn\.lock|pnpm-lock\.yaml|go\.(mod|sum)|Gemfile(\.lock)?|composer\.(json|lock)|.*\.csproj|.*\.fsproj|.*\.vbproj|.*\.cabal|cabal\.project|.*\.opam|mix\.(exs|lock)|rebar\.config|pom\.xml|build\.gradle|.*\.props)$/i.test(
    leaf,
  );
}

export function packageFileLanguage(name: string): TextEditorLanguage {
  const leaf = name.split("/").at(-1)?.toLowerCase() ?? "";

  if (leaf === "gemfile") {
    return "ruby";
  }

  const extension = leaf.split(".").at(-1) ?? "";
  const languages: Record<string, TextEditorLanguage> = {
    json: "json",
    toml: "toml",
    yaml: "yaml",
    yml: "yaml",
    py: "python",
    rs: "rust",
    js: "javascript",
    mjs: "javascript",
    cjs: "javascript",
    ts: "javascript",
    mts: "javascript",
    cts: "javascript",
    sh: "bash",
    bash: "bash",
    lisp: "commonlisp",
    cl: "commonlisp",
    cob: "cobol",
    cbl: "cobol",
    c: "c",
    h: "c",
    cc: "cpp",
    cpp: "cpp",
    hpp: "cpp",
    f: "fortran",
    f90: "fortran",
    f95: "fortran",
    f03: "fortran",
    f08: "fortran",
    adb: "ada",
    ads: "ada",
    hs: "haskell",
    ml: "ocaml",
    mli: "ocaml",
    erl: "erlang",
    escript: "erlang",
    rb: "ruby",
    rbs: "ruby",
    pl: "perl",
    pm: "perl",
    php: "php",
    go: "go",
    swift: "swift",
    ps1: "powershell",
    cs: "csharp",
    fs: "fsharp",
    vb: "vbnet",
  };
  return languages[extension] ?? "text";
}
