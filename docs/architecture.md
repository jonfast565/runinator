# Runinator Architecture

Runinator is a Rust workspace for authoring, scheduling, and executing workflows across a small local or distributed runtime. Workflows compile to immutable VM modules: durable continuations record instruction state, yield effects through a broker, and resume only when a result or scheduled wake settles the effect.

The design keeps three concerns separate:

- **Authoring and control plane** — the CLI and command center compile and manage workflows through the authenticated HTTP/WebSocket service.
- **Durable orchestration** — the engine drives the workflow VM, persists state, dispatches effects, consumes results, and reconciles triggers and maintenance work.
- **Execution plane** — workers, wakers, background engines, and the archiver communicate their
  availability to the durable engine through broker ingress. They never write replica records
  directly to the database; web services self-register because they own the control-plane store.

## System overview

```mermaid
flowchart LR
    subgraph Authors["Authors and operators"]
        CC["Command center\nTauri + Vue"]
        CLI["runinatorctl\nCLI, console, MCP"]
        RRX[".rrx workflow packs"]
    end

    subgraph Authoring["Authoring and API"]
        REXRAP["REXRAP language pipeline\nsyntax → sema → codegen"]
        PACK["runinator-pack\ncompiled pack ZIP"]
        WS["runinator-ws\nHTTP, WebSockets, API assembly"]
        HANDLERS["ws handler crates\nidentity · authoring · runtime"]
        GATE["ws middleware\nauth · authz · rate limits · overload"]
    end

    subgraph Inbound["Inbound integration"]
        ADAPTER["runinator-adapter-host\nloopback adapter sidecar"]
        EXTERNAL["GitHub · Jira · other external systems"]
    end

    subgraph Orchestration["Durable orchestration"]
        ENGINE["runinator-engine\nrepository and background loops"]
        RUNTIME["runinator-runtime\nhost-free workflow VM + durable host"]
        GRAPH["runinator-workflows\ngraph validation + VM compiler"]
        COMPUTE["runinator-compute\nexpressions and compute VM"]
    end

    subgraph Transport["Broker contract and selected transport"]
        BROKER["runinator-broker-core + runinator-broker\nBroker trait; TCP, HTTP, WS, Kafka, RabbitMQ"]
    end

    subgraph Execution["Independent execution processes"]
        WORKER["runinator-worker\nimmutable code packages"]
        WAKER["runinator-waker\ntimer relay"]
        AGENT["runinator-desktop-agent\nexclusive desktop worker"]
    end

    subgraph Data["Durable data and artifacts"]
        STORE["runinator-store\npersistence traits"]
        DB["runinator-database\nSQLite, Postgres, MariaDB"]
        BLOB["BlobStore\nlocal filesystem or S3-compatible"]
    end

    RRX --> REXRAP --> PACK
    CC --> WS
    CLI --> WS
    CLI --> PACK
    PACK -->|"POST /packs/import"| WS
    WS --> GATE --> HANDLERS
    HANDLERS --> ENGINE
    WS -. "default host" .-> ENGINE
    HANDLERS <--> |"webhook verification and tests"| ADAPTER
    ENGINE <--> |"durable polling"| ADAPTER
    ADAPTER <--> EXTERNAL

    GRAPH -->|"WorkflowModule"| RUNTIME
    ENGINE --> RUNTIME
    RUNTIME --> COMPUTE
    ENGINE --> STORE --> DB
    ENGINE --> BLOB

    ENGINE -->|"effect"| BROKER --> WORKER
    WORKER -->|"effect_result"| BROKER --> ENGINE

    ENGINE -->|"wake"| BROKER --> WAKER
    WAKER -->|"ingress: SettleEffect"| BROKER --> ENGINE

    ENGINE -->|"agent"| BROKER --> AGENT
    AGENT -->|"ingress: directive result"| BROKER --> ENGINE

    ENGINE -->|"control"| BROKER --> WORKER
    AGENT -. "reuses worker runtime" .-> WORKER
```

`runinator-ws` embeds the engine in the default topology. Deployments that need to scale HTTP and background work independently instead run `runinator-engine-worker` against the same database and broker; it hosts the same `runinator-engine` library rather than introducing another execution path.

Compiled action nodes store successful results in durable continuation locals before following
their outgoing edges. The evaluator exposes these bindings as `steps.<node>.output` for node
references in conditions, later action inputs, and workflow outputs. Explicit bytecode stores the
binding; source maps only project execution locations. Failed actions follow their failure edges
without publishing a successful output binding.

## Major boundaries

### API and user-facing clients

`runinator-ws` is the HTTP/WebSocket assembly crate. Its smaller companion crates divide responsibility deliberately:

- `runinator-ws-core` owns wire models, response envelopes, UI events, and OpenAPI vocabulary.
- `runinator-ws-middleware` owns authentication, authorization, rate limiting, and overload protection.
- `runinator-ws-identity`, `runinator-ws-authoring`, and `runinator-ws-runtime` own their domain handlers and route registrations.

The Tauri command center presents the web service; it does not host a worker or execute provider actions. `runinatorctl` is the terminal control client, and its console and MCP server dispatch through the same command surface as its normal command-line interface. `runinator-tui` owns terminal capture, ANSI rendering, console presentation, supervisor views, specialized runtime controls, and the shared local/remote operations console; host crates provide actions and snapshots without taking presentation ownership back. Console and dashboard capture share one process-stream rollback guard; each retains its own transcript or log reader.

### Injectable client capabilities

`runinator-api::capabilities` exposes focused traits for package artifacts and export resolution,
run-scoped secrets and files, execution profiles, artifact uploads, and workspace checkout/object
transport. The HTTP client implements each trait; worker preparation and materialization depend on
these capabilities while keeping authorization scope, request deadlines, and API error classification
intact. Local object algorithms continue to use `ReadStore` and `WriteStore`.

`runinator-adapter-client` exposes polling, verification, and administration traits. Its HTTP
implementation owns a pooled client and circuit shared by its clones. Engine polling accepts an
injected poller; authoring adapter routes accept an injected host through `routes_with_host`.
Environment discovery remains inside the client crate.

Command Center API capabilities live in `src/core/api/ports`. Service and console-command factories
accept a typed API object, defaulting to the existing command-runtime facade. Workflow service
composition forwards its injected API to each child service; console factories use the same API for
name lookup and execution. Tests can supply independent clients without replacing global modules.

The adapter host registers built-in metadata, webhook handling, and polling through `BuiltinAdapter`.
Dynamic adapters retain disposable-process isolation. `runinator-platform::process_runner` owns
concurrent stream draining, bounded capture, deadlines, cancellation, and child-process trees.
Package host services reuse it for subprocesses; interactive native sources use the shared
PTY/ConPTY contract. Supervisor restart/shutdown behavior uses
`ProcessBackend` and `ManagedChild`, with native process creation and signaling behind that boundary.

Typed GitHub and Jira calls used by inbound Rust adapters live in `runinator-github` and
`runinator-jira`, exposing blocking and async clients over shared operation descriptions. Outbound
Python packages use maintained service libraries and own action/result mapping. Generic Rust page
polling belongs to `runinator-platform::polling`; inbound checkpoint/event normalization remains
with adapters.

Command Center realtime accepts a `WebSocketFactory` and `EventStreamTimers`. Non-secret display,
organization, and debug preferences use `PreferenceStorage`; watch expressions use a
`WatchExpressionRepository`. Workflow composition forwards both dependencies. The LSP metadata cache
accepts `MetadataSource` and preserves each last successful result independently during failures.

### Workflow definition and evaluation

REXRAP is the authored workflow language. The language family is split by compile stage: `runinator-rexrap-syntax` parses and formats, `runinator-rexrap-sema` resolves and type-checks, and `runinator-rexrap-codegen` lowers to or decompiles from the workflow model. `runinator-rexrap` is the public facade and unified `.rrx` container front end; `runinator-rexrap-ide` adds editor completion and hover without affecting compilation.

`runinator-workflows` validates graphs, node parameters, types, and graph invariants, then compiles a
frozen definition to versioned `WorkflowModule` bytecode when a run starts. It builds on
`runinator-compute`, which evaluates references, templates, conditions, compute programs, and
intrinsic functions without knowing about workflow graphs. `runinator-runtime` executes only those
compiled modules.

Pack compilation is client-side. `runinator-pack` compiles `.rrx` sources into a workflow bundle, `runinator-pack-wire` defines the compiled ZIP wire format, and the web service imports the compiled JSON without recompiling source.

### Code packages

Providers and functions share one package/version/export catalog, content-addressed artifacts, and
host/container invocation path. REXRAP resolves authoring identities and pins immutable exports;
pure expressions and durable continuation logic stay in Rust. Source publication and inspection
are described in [code packages](help/code-packages.md).

`runinator-package-runtime` owns language adapters, locked dependency preparation, compiler/runtime
identity, atomic prepared-environment caches, protocol framing, deadlines, and cleanup. It supports
all22 existing/default languages including Rust, plus explicit generic commands. Managed releases
ship CPython3.14.7 and provision pinned Rust1.98.1 on demand. `runinator-provider-packages` is the
worker facade, `runinator-builtin-packages` embeds source baselines without execution dependencies,
and `sdk/<language>` supplies typed exports and invocation-scoped host services for all package languages. The versioned SDK catalog embeds immutable source bundles; SDK project dispatch reuses the shared preparation/runtime path, while inline foreign code retains its existing ABI.

### Durable orchestration

`runinator-runtime` contains the host-free continuation interpreter and `WorkflowVmHost`. A run can
have multiple durable continuations—one for each live thread of control—so parallel, race, and map
branches are independent fibers rather than one mutable node position. The interpreter returns a
durable boundary (`Yield`, `Fork`, `Joined`, terminal, or interrupt); the host commits it through
`WorkflowVmStore`. The crate has no HTTP server, concrete broker, or SQL implementation.

`runinator-engine` is that runtime's durable orchestrator. Its loops lease and drive runnable
continuations, fire triggers, drain durable effect dispatches, consume effect results and ingress
commands, handle effect retry/deadline policy, publish wakes and agent directives, and run
repository maintenance. Its repository layer coordinates persistence through trait contracts
rather than placing persistence logic in the web handlers.

### Inbound adapters and correlated orchestration

See [adapter debugging](adapter-debugging.md) for durable delivery inspection, recovered approvals, worker-backed test jobs, and reducer pause/step controls.

Inbound orchestration adapters are deliberately separate from outbound providers. `runinator-adapter-host` runs adapter code on loopback only: authoring handlers use it for kind discovery, draft validation, webhook verification, and safe tests, while the engine uses it for durable polling. It ships as a sidecar of the web-service and standalone-engine pods, not as a network Service. The adapter client, shared request contract, and SDK keep both call paths on one authenticated protocol. Adapter ABI v2 requires every dynamic adapter to export validation alongside metadata, webhook handling, and polling; v1 libraries must be rebuilt with the current SDK. Kind metadata owns webhook and polling fields, identity keys, authentication choices, and execution-profile requirements so Command Center can render adapter-specific forms without provider branches.

Every documented HTTP operation also exports an `x-runinator-control-surface` classification (`operator`, `headless`, `data_plane`, or `bootstrap`). Operator operations name an `x-runinator-capability`; other operations explain their fixed boundary. Route/document parity and the [Command Center coverage contract](control-surface-coverage.md) make newly added server capabilities visible to control-surface audits instead of allowing uncategorized endpoints to accumulate silently.

An admitted pipeline can additionally carry an orchestration policy. The engine binds each admitted scope and correlation key to a durable generation, pins the pipeline revision, then applies intent priority, coalescing, phase output mapping, workspace leases, and retry budgets. This makes later webhooks and polls converge on one durable orchestration rather than independently starting duplicate workflow runs.

### Brokered execution

`runinator-broker-core` defines the backend-neutral `Broker` trait, delivery wrappers, and in-memory implementation. `runinator-broker` adds the selectable TCP, HTTP, WebSocket, Kafka, and RabbitMQ transports. The serializable commands and results that cross those boundaries live in `runinator-comm`. Components that only publish or receive through `dyn Broker` depend on the core crate; binaries that construct a backend use the transport crate. Its optional `cli` feature owns `BrokerArgs`, shared by the web service, engine worker, provider worker, waker, and archiver. Each host retains its client ID and consumer profile; channel opt-ins remain explicit in the common mapping. Broker-only hosts need no database/bootstrap dependency. Native and embedded hosts share `BrokerClientConfig::for_profile`; its transport and channel defaults also initialize direct adapters. Worker broker configuration is an alias of that owned type, avoiding a second mapping and preserving optional channels through relay selection.

The core execution message paths are:

- The engine publishes bound package `effect` commands; workers verify and stage the pinned
  artifact, execute its export, and publish an `effect_result`.
- The engine turns a known future completion into a `wake`. The waker waits and relays the prebuilt result on `ingress` as `SettleEffect`; the engine's normal result-settlement path then processes it.
- API-originated control travels through the engine and the `control` channel. Durable desktop/replica directives use the `agent` channel, and their replies return through `ingress`.

The `effect`, `control`, and `agent` paths are target-routed. `events` is the exception: it is fan-out so every web-service replica can update its connected WebSocket clients. There is intentionally no worker-to-waker or waker-to-worker channel.

### Persistence and artifacts

`runinator-platform` owns portable generic errors, validation, codecs, strings, time, and optional
native/runtime/HTTP mechanics. It has no dependency on models, observability, or services.
`runinator-hash` independently owns hashing, digest encodings, and authentication primitives.
Telemetry startup belongs to `runinator-observability`; generic shutdown belongs to platform. Native child-process-tree cleanup belongs to platform `process_runner`, shared by package
runners and interactive AI sources.
See [shared utility ownership](utility-consolidation.md) and the
[84-crate migration inventory](utility-migration-inventory.md).

`runinator-models` and `runinator-comm` are the shared domain and wire-contract foundations.
`runinator-store` declares persistence roles, including `WorkflowVmStore` for modules,
continuations, effects, and journal entries, plus the focused `EngineStore` used by engine-level
run orchestration. `runinator-database` provides their SQLite, Postgres, and MariaDB implementations
and owns SQL mapping. This keeps database behavior out of the HTTP handler and runtime crates.

Workflow modules, continuations, effect receipts and dispatches, journal entries, triggers, and
metadata are durable database records. A graph cursor shown to an operator is a source-map
projection of a continuation's instruction pointer, not separate execution state. Artifact bytes
are different: `runinator-blob-core` defines `BlobStore`, while `runinator-blob` supplies the
S3-compatible client/server transport. The engine's artifact-storage boundary writes bytes to the
object store and persists their `blob://` references; workers upload produced bytes through the API
before reporting artifact events.

## Runtime lifecycle

1. An operator imports a client-compiled pack or starts a run through the command center or `runinatorctl`.
2. The web service authenticates and authorizes the request, then delegates its durable work to the engine.
3. Run creation snapshots the definition and resolved configuration, compiles the definition to a
   versioned `WorkflowModule`, and atomically stores the module, root continuation, and first journal
   entry with the public run.
4. The engine leases runnable continuations and drives each module until the interpreter yields a
   durable boundary. A provider request atomically parks the continuation and creates an effect
   receipt plus dispatch. A worker executes it and returns an `effect_result`; settlement makes the
   continuation runnable for another drive.
5. Timed infrastructure effects do not occupy an engine task. The engine publishes a due-time `wake`; the stateless waker relays the already-built settlement back through `ingress` at that time.
6. Each non-web-service runtime also announces startup, heartbeat, and clean shutdown through
   `ingress`; the engine persists those observations in the fleet registry.
7. An inbound adapter can verify a webhook or claim a due poll; the normalized event enters the
   same durable admission path as any other ingress event.
8. When the last real continuation retires, the runtime transitions the run to its terminal status. Results, logs, events, and artifacts remain durable and available through the API.

Structured process diagnostics use a bounded, nonblocking exporter and an authenticated ingestion
operation. The diagnostics application service validates run/effect correlations, persists records
idempotently in the durable broker-message store, and enforces independent age and payload-budget
retention. This path is separate from effect output delivery, so provider output is not republished
or settled twice.

## Extension guide

Keep dependency direction from service and execution crates toward shared contracts:

- Add a workflow node in `runinator-workflows`, then teach the runtime its behavior; do not encode graph rules in a web handler or provider.
- Add persistence operations to the owning `runinator-store` role, with the implementation and database mapping in `runinator-database`.
- Add shared broker payloads to `runinator-comm` and implement them across every relevant broker backend and consumer.
- Add a provider as a code package with a canonical manifest, immutable action contracts, source,
  and locked dependencies; providers do not schedule work or write control-plane state.
- Keep package preparation/protocol execution in `runinator-package-runtime`, container policy in
  `runinator-sandbox`, host services in worker/platform, and startup in the bootstrap/host crates.

This separation lets `runinator-standalone` compose the same web service, engine, worker, waker,
broker, adapter, and blob implementations as tasks in one OS process. Its in-process provisioner
scales engine, worker, and waker runtimes by task count while preserving the ordinary TCP broker and
HTTP adapter/blob boundaries, so local execution exercises the deployed contracts. Dynamic adapter
libraries remain isolated through child invocations of the standalone executable. Production can
still independently scale every service, and `runinator-supervisor` remains an explicit
process-isolated local topology, without changing workflow semantics.

### Durable workspace storage

`runinator-workspace-storage` owns immutable object algorithms, namespace/projection radix trees,
paged files, packs, validation, and Merkle diffs. `runinator-workspace` adds named results and
filesystem/OCI materialization. The engine owns shared BlobStore access, workspace-scoped SQL
locations, receipts, effect-atomic publication, fenced GC, transfer jobs, and read leases. Workers
materialize isolated directories and submit validated roots; command-center/API clients browse
immutable versions with bounded pages and ranges. See `docs/durable-workspaces.md` for limits,
retention, transfer commands and the no-compatibility cutover.

`WorkspaceService` keeps identity, authorization-facing operations, and durable job scheduling
separate from byte representation. It routes restore, staging and sealing, version reads,
transfers, and storage retention through the internal `WorkspaceStorageProvider` boundary. The
object-graph provider is the sole implementation until another representation is deliberately
registered; changing providers must not fork receipt or effect-atomic publication semantics.

Built-in descriptions are projections of `packages/builtin/*/runinator-package.json` through
`runinator-provider-metadata`. The metadata-only catalog supports authoring with no workers; its
`runtime` feature constructs only `PackagesProvider`. Bundled baselines are installed before the
explicit stopped-writer upgrade and dispatch. Python owns ten outbound providers; AI, console,
local files, workspace, and effectful `std` retain runtime-compiled Rust source. User-promoted
aliases survive baseline bootstrap, and authored workflows retain exact version/digest bindings.
Worker and desktop hosts have no provider DLL loader or search paths. Native provider/event-sink
traits remain in `runinator-plugin` for retained Rust source packages and test factories. Generic
ABI helpers and explicitly enabled dynamic-library loading remain in platform for inbound adapters.

Engine dashboard telemetry uses `runinator-observability::runtime_events`; terminal hosts install
a `RuntimeEventSink`. Headless services carry no TUI or control-client dependency.

Worker effect orchestration accepts `Arc<dyn WorkerControlPlane>`, composed from focused API
capabilities including idempotency operations. Hosts provide the HTTP implementation. Capability
failures retain status, timeout/transient classification and retry hints through `CapabilityError`,
without exposing HTTP client types to execution policies.

Command Center API and HTTP factories create independent session state. Auth recovery belongs to
the injected command session; auth storage is selected at bootstrap and service timers are ports.
The exported default facade preserves the existing single-application bootstrap.

Local-runtime endpoints receive a `LocalRuntimeStatusSource`; host assembly selects its filesystem
adapter once, and blocking snapshot reads run outside request executors. Profile operations and
license gating require only the persistence roles they actually consume.
Provisioning contracts compile independently of native backends; composition hosts explicitly
enable the provisioner `backends` feature.

Encryption contexts are fixed for the lifetime of a service. Setting, adapter, and profile
operations accept an explicit `SecretCipher`; settings snapshots, refreshers, adapter polling,
child runs, correlated reducers, poll-result consumers, and expiry scans retain the engine's
supplied cipher. Compatibility entry points share an
immutable process default resolved once at host startup, instead of rereading environment keys
while processing requests. Rotate primary/previous keys by restarting the host, or construct
an explicit context with `SecretCipher::with_secondaries` for an embedded instance.

Settings codecs and cipher-bound readers live in `runinator-settings`; engine and runtime retain
compatibility exports. Models own secret URI parsing and workflows owns authored reference traversal.
Encrypted settings and admitted resource UUIDs retain their existing persistence contracts.

Profile transitions are serialized by the engine `ProfileTransitionCoordinator`. The HTTP host
supplies durable actions and a policy port, supervises the drain loop, and reconciles interrupted
transitions before serving requests. Profile, admission pause, and progress publish atomically.

The dependency guard uses Cargo metadata for canonical package and target edges, then resolves
normal-dependency features independently for each protected root. Development and build edges
are excluded. Metadata-only catalog checks therefore stay isolated from host runtime features.

Cron and backfill launches receive the same admitted configuration input as manual runs. The
engine resolves it with its cipher before passing the compiled snapshot to the store; SQL only
persists the supplied input. All launch paths use the shared continuation input initializer.

Managed workflow and pipeline force controls share web-service authorization and input gating; the engine records their unique audit intent before control may proceed. Provider catalog decoding and sorting are engine-owned and re-exported to authoring handlers.

Command Center shares canonical JSON comparison across pack diffs, orchestration setup and profile grouping, and typed enum selection/validation. Object key insertion order does not change equality; arrays retain their order and optional undefined object fields follow wire serialization.

Outgoing lifecycle and directive observations use `IngressMessage::deduplicated` to stamp the command-owned identity and enqueue time. Hosts retain their shutdown, telemetry, and publication failure policies.

`Value::merge_overlay` owns recursive object overlays used by model deserialization and workflow reference expansion. Arrays, scalars, and null replace the target; null never implies deletion. Reference resolution and graph validation keep their own error policies.

JSON diff generation belongs to the Command Center core. The Vue table renders its rows, which retain readable display paths and use escaped JSON pointers as identities, including keys containing dots, brackets, slashes, and tildes.

`ScheduleExclusions` owns blackout membership and bounded searches for the next allowed occurrence. Workflow and pipeline persistence share this calendar policy through parsed inputs; exclusion JSON is decoded once per search, and malformed policies fail before candidate evaluation.

Package handlers and inline foreign code share the package-runtime invocation pipeline. Trusted
active-profile policy applies before executable preparation. The Kubernetes executor consumes the
shared preparation plan and runner protocol; it is separate from worker provisioning. Engine
retries and settlement remain authoritative. See [container executors](help/container-executors.md).
