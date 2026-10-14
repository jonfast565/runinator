# AGENTS.md

Guidance for `runinator-command-center`, the Tauri/Vue control client.

## Ownership

The command center edits packs, calls the web service, and presents runtime state. It never hosts a
worker, loads providers, or exposes worker lifecycle APIs; machine-local execution belongs to the
standalone `runinator-desktop-agent`.

The frontend has a framework-agnostic core and a Vue presentation layer:

| Layer | Path        | Rule                                                              |
| ----- | ----------- | ----------------------------------------------------------------- |
| Core  | `src/core/` | No Vue, Pinia, Vue Flow, CodeMirror, Tauri, or `src/ui/` imports. |
| UI    | `src/ui/`   | Views, components, composables, and framework/platform adapters.  |

Business logic belongs in `src/core/services/` or pure `src/core/utils/`; Pinia adapters remain thin.
Async service reads must discard superseded results; clearing an organization or endpoint scope
invalidates its in-flight reads, including separately loaded detail values.
Reuse `src/core/utils/format.ts` for thrown-error messages and file-size display rather than adding
local view or dialog copies.
Graph transforms live in `src/core/workflow/`, Vue Flow rendering in `src/ui/adapters/vue-flow/`, browser
file/download helpers in `src/ui/adapters/browser/`, and desktop invokes in `src/ui/adapters/tauri/`.
Core workflow exports use the platform download capability; browser DOM and object URL cleanup stay
in the browser file adapter. Bootstrap selects the platform adapter and registers the CodeMirror text-editor factory before
mounting.

## Area Wiring

Packages, Console, and Orchestrations use the same vertical slice:

- Wire/domain model under `src/core/domain/models/<area>/` and its central export.
- Service under `src/core/services/` and `src/core/services/index.ts`.
- API method plus `src/core/api/httpRuntime.ts` registry entry.
- Pinia adapter under `src/ui/adapters/pinia/` and view under `src/ui/views/`.
- Navigation tab/config and `App.vue` wiring. HTTP operations use the same TypeScript transport in
  browser and Tauri; do not add Rust endpoint proxies or transport fallbacks. IPC is limited to
  service discovery, local files, and Personal runtime controls. Local filesystem and compiler work
  must run on `spawn_blocking`, never in a synchronous Tauri command.

Do not duplicate backend validation; client validation is fast feedback only. Keep API payloads
compatible with `src/core/domain/models/`. Providers and functions share package DTOs, canonical
manifest metadata, and neutral package API paths. The Packages catalog combines provider contracts and function exports, including runtime-only
contracts. Preparation status is an observation scoped to a worker activation and exact cache identity,
never a global readiness guarantee. Source editing uses a scoped in-memory draft from an authorized
immutable artifact download. Preserve all files, including binary assets, validate the canonical
manifest, and publish a new version through the existing upload/publish path.
Version contracts for REXRAP come from the compiler projection at `/rexrap/package-versions`.
Keep them out of the Packages listing, refresh them after catalog changes, and discard in-flight
completion/hover responses when their metadata scope changes.

## Console and Package Publishing

The browser console derives parsing, validation, help, completion, and multiline readiness from
`runinator-ctl-wasm`. TypeScript command objects are execution adapters, not a second command
registry or tokenizer. Read `runinator-ctl/AGENTS.md` for the shared command-surface contract.
Interactive process terminals remain worker PTY/ConPTY streams rendered by xterm; WASM is not a
PTY and never launches processes.

The Packages publish dialog accepts an archive the operator already built plus its manifest and
computes the SHA-256 from the final uploaded bytes. Every publication statically regenerates
schemas through `/packages/schema` before upload, replaces the canonical manifest (and the matching trusted language SDK),
and preserves the rest of the complete archive. Failures retain the draft without publishing or
promoting aliases; all async boundaries must reject scope changes. A browser has no working tree to archive. `src/core/utils/zip.ts`
may recover the manifest from a walkable ZIP and otherwise leaves it for manual entry. The source
editor owns a complete archive draft with structured runtime/command controls and an advanced
manifest editor. It writes deterministic archives of that explicit file set; it never scans a local
working tree, executes source, or installs dependencies. CLI publishing owns directory discovery.

## Where to Start

- App shell: `src/App.vue`, `src/ui/components/shell/`.
- API/runtime: `src/core/api/`, bootstrap in `src/bootstrap.ts`.
- Services and Pinia adapters: `src/core/services/`, `src/ui/adapters/pinia/`.
- Workflow graph: `src/core/workflow/`, workflow services, and `src/ui/components/workflow/`.
- Rust/Tauri commands: `src-tauri/src/`.

## Verification

Default end-to-end verification is `bash scripts/dev-command-center.sh` from the repository root.
It uses native Tauri and a dedicated Personal `runinator-standalone` stack. Exercise the changed UI
and complete a real package/workflow invocation; use Docker only for container-specific checks.
The launcher stages pinned Python, restarts standalone after building, and waits for API readiness
before opening Tauri, so backend changes are live before the UI initializes.

```bash
npm --prefix runinator-command-center run lint
npm --prefix runinator-command-center run format:check
npm --prefix runinator-command-center run test -- --run
npm --prefix runinator-command-center run build
```

ESLint guards `src/core/**` imports. For visual changes, verify desktop-sized and narrow viewports.
Workspace-wide Cargo commands unify features with the desktop agent. Keep its `rfd` feature set
compatible with `tauri-plugin-dialog`; enabling both Linux `gtk3` and `xdg-portal` backends makes
the `rfd` build script fail.
