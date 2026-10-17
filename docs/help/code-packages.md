# Code packages

Providers and functions are exports of the same immutable code package. REXRAP remains the workflow
language; package code supplies the actions it calls. A provider name such as `http` is an authoring
identity attached to a package's exports, rather than a Rust implementation linked into every worker.

## Source and metadata

A package directory contains `runinator-package.json`, source files, and optional locked dependencies.
This is the only supported manifest name. The manifest defines package identity, runtime, exported
handlers, parameter/result schemas, resource limits, and the optional provider contract.

```json
{
  "name": "image_tools",
  "namespace": "demo",
  "runtime": { "runtime": "python3.14.7", "execution": "host" },
  "exports": [
    {
      "name": "resize",
      "handler": "actions.resize",
      "input": [{ "name": "source", "type": { "type": "string" }, "required": true }],
      "output": [{ "name": "uri", "type": { "type": "string" } }]
    }
  ],
  "alias": "latest"
}
```

The `provider` object uses the shared `ProviderMetadata` contract. Its action names and schemas must
match the exports. It also carries authentication alternatives, credential scopes, execution-profile
support, delivery semantics, and open-result declarations. Publishing validates those contracts.
Without an explicit provider identity, the authoring name is `packages.<namespace>.<name>`.

Workers and desktop agents execute providers through this package runtime. They do not discover
provider DLLs, accept `--dll-path`, or install a console plugin beside release binaries. Inbound
adapter plugins retain their separate ABI and loader.

Python packages can generate their manifest from decorators, signatures, type hints, and docstrings:

```python
from typing import TypedDict
from runinator_sdk import Context, action

class Resized(TypedDict):
    uri: str

@action
def resize(context: Context, source: str) -> Resized:
    """Resize an image and return its artifact URI."""
    # Use a maintained image library here; Context supplies invocation services.
    return {"uri": source}
```

Generate the manifest from a prepared Python environment with the SDK on its import path:

```bash
python -m runinator_sdk describe actions --name image_tools --namespace demo \
  --directory ./image_tools > ./image_tools/runinator-package.json
```

The SDK injects typed `Context` parameters, awaits asynchronous actions, converts dataclass/enum
values, and wraps a scalar return in `result`. Explicit schemas support callables whose native
signatures cannot fully describe their API. All 55 built-in Python exports use explicit typed
signatures and `TypedDict` results. Their source owns schemas, defaults, and callable descriptions;
the canonical manifest retains presentation, authentication, credential injection, delivery, and
runtime policy. Publishing regenerates both export and provider schemas from source, so editing a
built-in has the same autocomplete behavior as editing an authored function.

Use `NotRequired[T]` for optional record fields. An open `TypedDict` may declare
`__extra_items__ = Any` (or another supported type) to preserve service response fields beyond its
named fields. The SDK preserves those additional fields during invocation and schema regeneration.
For a wire parameter that is a Python keyword, use a typed alias, for example
`from_: Annotated[str | None, {"name": "from"}] = None`. Workflows keep the `from` argument name;
Python receives `from_`. Optional credential strings may be annotated `str | None`; null does not
select a secret authentication alternative.

Typed SDKs are bundled for all 22 package languages. TypeScript targets the existing Node runtime;
JavaScript supports checked JSDoc. Create a package offline:

```bash
runinatorctl packages init ./hello --language typescript --name hello --namespace demo
runinatorctl packages describe ./hello --write
runinatorctl packages prepare ./hello
runinatorctl packages test ./hello greet --input '{"name":"Ada"}'
runinatorctl packages publish ./hello
```

The default namespace is `local`. Initialization refuses an existing destination. Each template
contains typed handlers, dependency/build configuration, SDK sources, and a canonical manifest.
`runtime.sdk.version` selects SDK project dispatch and pins the SDK source bundle into the immutable
archive. Existing packages without this field retain their entry points; Python retains automatic
SDK inclusion. Explicit invocation commands remain authoritative.

SDK handlers receive a typed input record and a separate invocation context. Context supplies
workspace and idempotency helpers, deadline/cancellation checkpoints, message/progress events,
artifacts, and invocation process services. Process results contain `stdout`, `stderr`, and
`status`; unsuccessful processes raise an error. Process requests run inside the selected boundary: on the host for host invocations, and through
the shared runner inside Docker or Kubernetes containers. Container requests never spawn a
package command on the worker host.
Artifacts are emitted through the ordinary worker upload and result-event path.

SDKs validate inputs and outputs without coercing JSON types. Record returns expose named fields,
scalar returns use `result`, and empty returns expose no fields. Dynamic languages use declared
contracts and checked field accessors. The C-backed bindings share native JSON validation and host
services through json-c; they require its development files and pkg-config. Bash requires jq.
Default container preparation installs SDK prerequisites. Native hosts supply their own language
and linker tools.

Native types regenerate schemas passively, including JavaScript JSDoc and Ruby RBS annotations.
SDK selection is independent of schema analysis: Packages also analyzes typed source without an
SDK runtime setting. Concrete signatures and records are supported in Python, Rust,
JavaScript/TypeScript, Go, Swift, C/C++, C#, F#, VB.NET, PHP, Ruby, Haskell, OCaml, Erlang,
PowerShell, Ada, Fortran, COBOL, and Common Lisp. Bash and Perl have no native parameter/result
types; opaque JSON handlers in those languages still need an explicit wire contract. Custom codecs,
macros, recursive or unresolved types also require explicit contracts. Package-root `runinator-api.*`
files remain authoritative. Publication never executes authored code or installs dependencies.
SDK publication through CLI and Command Center regenerates the contract and supplies trusted SDK
sources. `describe --write` refreshes the local manifest before local tests after API edits.
Preparation stages multi-file projects into the cache and writes generated/compiled output there.
Inline REXRAP foreign-code blocks retain their existing ABI.

`describe(module, *, name, namespace, runtime=None, provider_name=None, provider_runtime=None)`
infers provider credential scopes from the union declared by its actions. It infers `in_process`
execution-profile support only when an action explicitly declares an authentication alternative
`{"kind": "execution_profile"}`; credential scopes alone leave profile support `unsupported`.
Supply `provider_runtime` to set the complete runtime metadata explicitly. Existing canonical
provider metadata is retained when `runinatorctl packages describe` refreshes export schemas.

## Publishing and promotion

```bash
runinatorctl packages validate ./image_tools
runinatorctl packages describe ./image_tools
runinatorctl packages prepare ./image_tools
runinatorctl packages test ./image_tools resize --input '{"source":"image.png"}'
runinatorctl packages publish ./image_tools
runinatorctl packages list
runinatorctl packages show demo.image_tools
runinatorctl packages alias demo.image_tools production --version 3
runinatorctl packages versions demo.image_tools
```

Archives are deterministic and content-addressed: file order, timestamps, permissions, and compression
are fixed. Build output, environments, Python caches, VCS state, and editor files are excluded. The
manifest's `exclude` list can add patterns. Publishing uploads missing artifact bytes before creating
an immutable version; unchanged content reuses the stored artifact.

Versions never change. Aliases such as `latest` and `production` are mutable pointers. Moving an alias
changes future resolution while retaining every existing version and digest. Package resource grants
control publication, promotion, inspection, and invocation.

## Workflow and HTTP calls

A package can be imported by its qualified name:

```text
import packages demo.image_tools as images

images.resize(source: params.url)
```

Provider exports retain their familiar calls, for example `http.request(...)` and
`github.ensure_comment(...)`. Compilation resolves the selected catalog release and lowers either
form to the same `packages.invoke` effect. `PackageBinding` stores package/version/export IDs,
names, artifact digest, authoring provider identity, and export implementation. Existing exports
default to `handler`; runtime-managed `inline_code` exports select the shared foreign-code adapter
through their verified binding. Provider names never select an executable implementation. Both ordinary actions and compensation
objects carry these immutable bindings. Decompilation can render the original call without a live
catalog.

An alias promotion does not change an already compiled workflow, a queued effect, or a revision
selected by a run. Recompile or save a new revision to adopt a promoted release. Import with
`import packages demo.image_tools @revision(latest) as images` to keep that intent in the stored
source: every apply re-pins the release the `latest` alias then points to, while `@revision(N)`
and an omitted selector stay on the release they first bound. Pure expression
intrinsics still execute inside the durable Rust VM; they are not outbound package actions.

```bash
runinatorctl packages invoke demo.image_tools.resize --alias production \
  --input '{"source":"image.png"}'
```

The HTTP equivalent starts an ordinary managed adapter-workflow run:

```text
POST /packages/demo.image_tools/resize/invocations?alias=production
GET /package_invocations/{run_id}
POST /package_invocations/{run_id}/cancel
```

Use `version` for an exact release or `alias` for a mutable pointer, never both. The HTTP path resolves
that choice when the call starts. Retry, timeout, cancellation, idempotency, logs, artifacts, and debug
state use the same durable run machinery as authored workflows. `Prefer: respond-async` returns the
run immediately; the normal request waits briefly and returns a run ID if execution is still pending.
The package catalog and content-addressed artifacts use `/packages/catalog` and
`/package_artifacts/{digest}`.

Package subdirectories beside `.rrx` files are discovered by `runinatorctl workflows apply`.
Artifacts and versions are installed before dependent workflows, and provisional bindings are
replaced with real immutable IDs during import. Discovery is one level deep; vendored dependencies
are package contents, not separate packages. Kubernetes deployment does not apply workflow packs.

## Runtime preparation

`runtime.execution` selects `host` or `container`; omission selects container. Personal and Team
honor this selection; Distributed forces container for preparation and invocation. `image` is
optional in host mode; known container languages select their managed image when omitted.
The worker selects Docker or Kubernetes independently of the authored runtime. Empty `command` uses the language adapter.
`prepare` is an ordered list of argument arrays for dependency installation or compilation;
`command` is the invocation argument array. These are executable arguments, not an implicit shell
script. To run a shell, name it explicitly.

```json
{
  "runtime": "rust1.98.1",
  "execution": "host",
  "prepare": [["{cargo}", "build", "--locked", "--release", "--target-dir", "{environment}/target"]],
  "command": ["{environment}/target/release/my_package{exe_suffix}"]
}
```

Preparation runs on first use under a cache lock. The source digest, runtime/preparation spec,
handler where needed, toolchain identity, operating system, architecture, and runtime implementation
identify the prepared environment. A completed environment is published atomically and held under a
lease while invoked. Failures and cancellation remove partial preparation; container image cleanup
retains ownership metadata for retry when its daemon is unavailable. Subsequent calls reuse
completed builds. Build output belongs in `{environment}` because package source remains immutable.
Preparation has no invocation credentials.

Command placeholders are `{package}`, `{environment}`, `{handler}`, `{python}`, `{python_env}`,
`{cargo}`, and `{exe_suffix}`. They resolve to the source directory, prepared environment, selected
handler, managed interpreter/environment interpreter, pinned compiler driver, and native executable
suffix as applicable.

Release bundles ship CPython **3.14.7**. Python packages create a cached virtual environment and
install `requirements.lock` with hash verification. Lock all transitive dependencies and include
platform-specific requirements when a package supports multiple operating systems. For a source
checkout, explicitly set `RUNINATOR_PYTHON` to the development interpreter; its reported version must
match the requested runtime. An absent managed interpreter is an error, with no ambient-Python fallback.

Host Rust prepares the pinned **1.98.1** toolchain on first need and builds while Runinator remains
running. Use `Cargo.lock` and `{cargo}` to keep the compiler and dependency graph reproducible.
Native host compilation also requires the platform linker: MSVC Build Tools on Windows, Command
Line Tools on macOS, or C build tools on Linux. Missing linkers produce a preparation error.
Container packages may declare an explicit image, preserving existing language image defaults.
Generic preparation and invocation commands let other languages use the same package protocol;
unknown language families require an explicit command, and container mode also requires an image.

The default adapters support all **22** languages: Python, JavaScript, Bash, Common Lisp, COBOL, C,
C++, Fortran, Ada, Haskell, OCaml, Erlang, Ruby, Perl, PHP, Go, Swift, PowerShell, C#, F#, VB.NET,
and Rust.

Explicit local preparation has a 15-minute build budget so a cold native build can finish. An invocation includes first-use preparation in its own node/export deadline; pre-prepare a package or choose an appropriate first-use timeout for larger builds.

## Invocation services and limits

The shared runtime reads bounded JSON input and output and streams versioned event frames. Python
`Context` exposes the workspace, idempotency key, remaining deadline, messages, progress, artifacts,
and host-process requests for host execution. Container code cannot use host-process RPC to bypass its declared limits. Explicit domain errors retain their numbered code and key. Host services
own credentials, workspace fencing, process trees, PTY/ConPTY controls, and cancellation; package
code does not acquire control-plane persistence access.

The worker verifies downloaded bytes against the immutable digest and rejects archive path escapes.
Host and container calls enforce the invocation deadline, bounded output, cancellation, and staging
cleanup. Containers additionally use the sandbox's memory/CPU/process limits, an unprivileged UID,
read-only root, bounded writable scratch space, dropped capabilities, and no-new-privileges. Runtime
network access is disabled by default and requires an explicit limit setting; outbound providers
must use a configuration that permits their declared external calls.

## Built-in packages and upgrade

Source baselines are bundled with the release and installed before workflow dispatch starts. Bootstrap
reuses an identical release and preserves user-promoted aliases. All ten retired native provider
crates have Python source packages in `runinator.builtin`: `approval`, `aws`, `db`, `email`, `git`,
`github`, `github-cli`, `http`, `jira`, and `slack`. They appear in Packages before a worker registers,
including their published contracts, source, and dependency files. The `github-cli` package retains
the `github_cli` provider identity used by workflows. AI commands, console, local files, workspace,
and effectful `std` actions retain Rust source and compile through the same package runtime. Workers
and desktop hosts link the package executor, not a second set of provider executors.

Compiled workflow ZIPs carry `pack.json` with format `runinator-pack`, version `2`, `packages.json`, and `package-artifacts/` entries. Recompile older compiled packs from source.

This feature is a single cutover. Back up the database and stop every old writer and execution host
before starting the upgraded control plane: web-service replicas, independent engine replicas,
workers, wakers, and desktop agents. Start one upgraded control plane first. It installs baseline
packages and performs the explicit schema/executable-data upgrade before starting dispatch, retaining
IDs, history, grants, artifact bytes, and existing immutable releases. Resume only upgraded hosts
once that startup completes. Do not run mixed old/new writers or rely on runtime fallback parsing.
The old manifest, API namespace, serialized binding fields, and native provider executors are not
accepted as alternative runtime formats.

In Command Center, Packages is the unified provider/function catalog. Select a published version
and choose **Edit source** to edit an archive draft, its dependencies, and runtime setup, then publish
a new immutable version. Files and the CLI remain available for local development.

Archiving a package retains releases pinned by existing workflows. Its artifacts remain until no
version references them and the normal grace period expires; publishing identical bytes can reuse
an artifact during that window.

## Command Center catalog and preparation

The Packages screen combines function exports and provider actions. Search package/provider names,
callables, schemas, descriptions, and credentials; select a version to inspect its immutable contract
and runtime setup. Promote aliases for future compilation, or archive packages while retaining
versions pinned by existing workflows. Runtime-only contracts are visible read-only entries.

**API reference** presents a navigable function index, signatures, complete nested types, parameter
descriptions and defaults, return fields, credential policy, and REXRAP usage examples pinned to the
selected immutable version. **Releases and aliases** contains version history and promotion controls;
**Runtime and environment** contains dependencies, preparation commands, and worker observations.
**Edit source** remains available while browsing an API.

REXRAP completion and hover use the immutable contract selected by `@revision(N)`, including
unpromoted versions, or the promoted contract for `@revision(latest)`. Completion inside
`@revision(` offers `latest` and each catalogued release. Package aliases appear as callable namespaces in the editor; their actions,
arguments, and result fields come from that selected release. An unavailable revision never borrows
the promoted contract. Command Center refreshes version metadata after publication, promotion, and
catalog changes, and clears it when the organization or service changes.

`GET /rexrap/package-versions` supplies exact-version authoring contracts for packages the caller may
view. It uses the compiler's catalog projection and the same live package grants as source browsing.
The LSP refreshes provider, package, and setting metadata every 45 seconds and uses its snapshot for
completion, hover, and save diagnostics. A failed refresh retains the last successful data for each
source; before the first successful fetch, only language assistance is available.

The worker preparation panel observes builds performed by normal calls; it does not launch builds.
It refreshes every five seconds while visible and connected, using the existing worker heartbeat
cadence. Each observation identifies a worker activation, package version/digest, export, and exact
preparation cache identity (empty while resolving a toolchain/image). Preparing, ready, failed, canceled, and evicted describe that environment;
ready is not a fleet-wide guarantee. Offline/stale workers are labeled stale, and no report means
not observed. Workers retain the 128 most recently updated observations per activation; cache
readiness is revalidated against local ready markers when sending snapshots. Error reports expose
stable codes and dictionary summaries rather than build output, credentials, or local paths.

`GET /packages/{package}/preparations` requires view permission on the resolved package and returns
only matching immutable versions and permitted worker tenant observations. It reuses replica
heartbeat persistence and does not create a separate build-status database.

The catalog is the only Functions/Providers surface. Its overview retains contract-wide credential
scopes, execution profile support, and callable descriptions, including empty
registered contracts. Search results include callable/version choices, so an older schema match can
open that release directly. Version and export history compares runtime, publication time, digest,
and aliases across immutable releases; selecting a historical export opens its own contract.

## Editing published source

Choose a version in Packages, then **Edit source**. The draft is based on that exact artifact digest,
including older releases. **Source** edits UTF-8 files; **Dependencies** lists declarations and
lockfiles such as `requirements.lock`, `Cargo.toml`, and `package-lock.json`. Add, rename, remove,
or upload files as needed. Binary assets remain unchanged unless explicitly removed or replaced.
The source editor accepts complete stored/deflated ZIP archives with at most 10,000 files and
64 MiB of expanded content. Unsupported or damaged archives fail without opening a partial draft.

**Runtime setup** edits the runtime, host/container execution, image, preparation steps, and
invocation command. Command fields preserve individual arguments, including spaces and placeholders;
they do not imply a shell. Dependency resolution and compilation still happen on the worker during
normal preparation. **Advanced manifest** edits export/provider contracts, authentication, limits,
and other canonical metadata. Keep the package name and namespace; provider schemas must still match
their exports. Every Packages publication regenerates export and provider schemas from the
archive's source before hashing and uploading. Source inspection never executes authored code,
imports, macros, dependency installation, or runtime setup. SDK archives also receive the
matching trusted language SDK. Authentication, credential settings, delivery, limits, and runtime setup
remain intact. Missing or unsupported contracts stop publication and leave the draft available.

Python uses typed signatures, supported annotations, literal defaults, and docstrings. Variadic
entry points must declare a source-owned API contract; publishing never preserves stale schemas
from a variadic manifest as a fallback.

Rust uses static signatures, named records, type aliases, unit enums, primitive types, references,
arrays/slices, `Vec`, `Option`, `Box`, `Arc`, and string-keyed maps. An outer `Result` return
is unwrapped to its successful value; `Result` parameters or record fields require explicit
contracts for their tagged JSON shape. Common Serde
`rename`, `rename_all`, `default`, `skip`, and flattened map annotations describe the wire shape.
Existing exports match their handler/function names; mark newly exported functions with
`/// @runinator-export`. A named input record called `input`, `params`, `parameters`, or `request`
is expanded into named arguments. Named return records become result fields; scalar returns use
`result`. The authored JSON entry point must return that wire shape. Generic/recursive types,
ambiguous names, custom serialization, and data-carrying enums require explicit source contracts.
Non-null Serde defaults on an expanded input record require a source contract with literal
default values. Schema analysis neither compiles Rust nor expands procedural macros.

For other languages, name the callable in the manifest's exports and use its native type syntax.
A single concrete input record expands into parameters; a concrete return record expands into
results, and scalar returns use `result`. For example, this TypeScript API needs no JSON schema
comment:

```typescript
interface GreetingInput { name: string; count?: number; }
interface GreetingOutput { message: string; }
export function greet(input: GreetingInput): GreetingOutput {
  return { message: `Hello ${input.name}` };
}
```

The analyzer reads concrete declarations in the archive; it does not resolve installed imports or
run a compiler. Keep records and aliases in the supplied source files. Supported language forms:

| Language | Signature and record declarations |
| --- | --- |
| JavaScript/TypeScript | Typed functions, interfaces, type aliases; standard JSDoc `@param`, `@returns`, `@typedef`, `@property` for JavaScript |
| Go | Functions, structs, JSON field tags, slices, string-keyed maps, `(Output, error)` returns |
| Swift | Functions and concrete Codable structs with default field names |
| C / C++ | Functions and concrete named structs; scalar/string/container types |
| C# / F# / VB.NET | Typed functions/methods and concrete records/properties; task returns |
| PHP | Named typed functions and public typed record properties |
| Ruby | Standard `.rbs` method signatures and record type aliases |
| Haskell | `::` signatures and named record declarations; `IO` returns |
| OCaml | Annotated `let` arguments/results and named record declarations |
| Erlang | `-spec`, `-type` aliases, binary-keyed map records, lists |
| PowerShell | Typed `param` declarations, `OutputType`, typed class properties |
| Ada | Function signatures, records and concrete scalar subtypes |
| Fortran | Function arguments/results with declared types and derived records |
| COBOL | Flat level-01 linkage groups with level-05 PICTURE fields and procedure USING/RETURNING declarations |
| Common Lisp | `declaim`/`ftype`, `defstruct` slots with native `:type` declarations |

This describes the wire API; the language SDK or authored codec must serialize those same names
and shapes. Signature analysis does not add argument binding or generate a serializer. For bindings
that use checked JSON records, wrap the typed callable with the SDK's existing decode/encode path.
Custom serializers and unsupported declarations stop publication instead of reusing old schemas.
Keep explicit wire contracts for opaque JSON entry points or intentional custom serialization.

All 22 languages support explicit source comment contracts, including full-context JSON entry
points and retained Rust built-ins. A contract overrides inference for its named callable:

```javascript
// @runinator
// {
//   "name": "greet",
//   "handler": "actions.greet",
//   "description": "Greet someone by name.",
//   "input": {"name": "string", "count?": {"type": "integer", "default": 1}},
//   "output": {"message": "string"}
// }
// @endruninator
export function greet(input) {
  return { message: Array(input.count ?? 1).fill(`Hello ${input.name}`).join(" ") };
}
```

Use the language's line comment prefix (`#`, `;`, `*>`, `!`, `%`, `'`, `--`, `//`), or
`(*` comment lines in OCaml ending with `*)`. A one-line `@runinator {...}` also works.
Input/output values accept native Runinator type objects; a `?` suffix marks an optional input,
and `default` supplies its literal default. For labels, descriptions, files, ranges, credential
metadata, or other complete contracts, use native parameter/result metadata arrays instead of
shorthand maps. New exports require a handler. Removing a source declaration removes its export
from the new version. Contracts do not change a runtime's handler or JSON invocation convention.

For a large archive, put the complete public API in a package-root `runinator-api.<source extension>`
file. It may contain native typed declarations or explicit wire contracts. This file is authoritative:
dependency sources and deleted exports cannot restore old contracts. Put the types it needs in that
root API file too.
The five retained Rust built-ins use `runinator-api.rs` because their entry points dispatch JSON
through provider traits. Edit that source contract when changing their API. Other language packages
use these explicit source contracts rather than native signature inference; no additional SDK is
required. Source requests support 10,000 relative UTF-8 files, 2 MiB each and 64 MiB total, with a
manifest up to 1 MiB. Analysis is cancellation-aware and limited to ten seconds. Generated Python
bytecode is excluded from the published archive.


**Review & publish** shows changed files and runtime/export details. Publishing creates a new version
through the existing content-addressed artifact upload and package publication API. The archive and
stored manifest describe the same draft; untouched files are retained. By default, current aliases
remain in place. Choose an alias explicitly to promote the new release. Existing compiled workflows
keep their exact bindings.

Drafts live in memory while the editor is open. Failed publication retains edits for retry.
Discarding a draft or switching organization/server clears it, and late source reads are ignored.
Source downloads require live view permission through a stored package version; publication still
requires package-management capability and edit permission on the package. Runtime intrinsics
without a published source package remain read-only.


## Inline foreign code and upgrade

New built-in `std.code` exports declare `implementation: "inline_code"`. Both direct package calls
and REXRAP foreign blocks normalize source into the same preparation and invocation pipeline as
published handlers. They preserve `main(context)`, language aliases, and declared output validation.
The runtime configuration adds `execution` while keeping `image`, `prepare`, `network`,
`environment`, `toolchain`, and `limits`. Managed container installation commands enter container
preparation only. Host preparation never installs container OS packages. Workflow context and the
selected runtime configuration remain frozen in the VM snapshot across retries.

The 0.62 release added export metadata in all three databases. Since 0.63.1100 there is no legacy
`std.code` wrapper: on its first startup the server moves every stored pin of a std release whose
`code` export predates inline execution to the newest inline std release, including active runs,
and recompiling a `compute "lang"` block always binds an inline release even when `latest` still
names an older std. Other std exports keep their pins and the operator's alias; promote a newer
std explicitly with `runinatorctl packages alias runinator.builtin.std latest --version VERSION`. Drain and stop old workers before upgrading the server
and worker fleet; mixed worker versions are outside this rollout.

Run observations report requested and effective modes, backend, policy reason, preparation state,
and executor readiness. Command Center runtime editors explain forced container execution for
Distributed. See [container executors](container-executors.md) for operator configuration.
