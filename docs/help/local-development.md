# Local development and runtime

Use this guide to start, operate, and inspect a local Runinator stack. The default topology is the
single-process `runinator-standalone` modular monolith; the process supervisor remains available as
an explicit process-isolation topology.

## Prerequisites

- Rust toolchain with Cargo.
- Python 3 for resolving Cargo's build directory in the local shell launchers.
- Docker with Compose if using the local observability helper.
- kubectl if deploying to Kubernetes or launching the UI against a K8s stack.
- pnpm if you want to build or run the Tauri `runinator-command-center` app.

## Run Locally

The quickest path on macOS/Linux is:

```bash
bash scripts/run-local.sh start
```

To start the same standalone stack with local OTLP export, Jaeger, and
Prometheus already wired up:

```bash
bash scripts/run-local.sh observe
```

That command starts the checked-in Docker Compose observability stack, sets
`OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318` for the standalone daemon,
then starts the normal local runtime components.

The standalone host defaults to SQLite, but the same local loop can
target a server database without editing JSON:

```bash
RUNINATOR_DATABASE=mariadb \
RUNINATOR_DATABASE_URL='mysql://runinator:runinator@127.0.0.1:3306/runinator' \
bash scripts/run-local.sh start
```

Use `RUNINATOR_DATABASE=postgres` with a `postgres://` or `postgresql://` URL to
point the same loop at Postgres instead.

For Rust-backed commands, the script runs `cargo build --workspace` once and launches the built
binary. A prior `cargo build` in the workspace is reused, including for `tui`; Cargo does not
recompile dependencies under the CLI's narrower feature set. `start` launches
`runinator-standalone` in daemon mode and prints logical component status. The web API listens at:

```text
http://127.0.0.1:8080/
```

The standalone host embeds the adapter HTTP surface on `127.0.0.1:8790`, which
verifies orchestration webhook deliveries and performs adapter polling. Dynamic adapter libraries
remain isolated in child invocations of the same executable. Point
`RUNINATOR_ADAPTER_PLUGIN_PATHS` at a directory of built adapter libraries to load
dynamic adapter kinds alongside the built-in GitHub, Jira, and generic-webhook
ones. Without this process running, every orchestration adapter surface fails.

### API reference (OpenAPI)

The web service generates an OpenAPI 3.1 document automatically from `utoipa`
annotations on its handlers and serves it at:

- `http://127.0.0.1:8080/openapi.json` — the raw spec
- `http://127.0.0.1:8080/docs` — an interactive Scalar reference

Both are public (reachable without a credential). To document an endpoint, add a
`#[utoipa::path(...)]` attribute to its handler and list the handler in the
`paths(...)` set in `runinator-ws/src/openapi/mod.rs`; derive `ToSchema` on any struct
referenced by `body = ...`. Endpoints without an annotation still work — they are
simply absent from the spec until annotated, so coverage can grow incrementally.

Useful local commands:

```bash
bash scripts/run-local.sh start
bash scripts/run-local.sh start --tui
bash scripts/run-local.sh foreground
bash scripts/run-local.sh status
bash scripts/run-local.sh watch
bash scripts/run-local.sh logs
bash scripts/run-local.sh logs --component web-service
bash scripts/run-local.sh logs-watch --lines 40
bash scripts/run-local.sh observe
bash scripts/run-local.sh observe-foreground
bash scripts/run-local.sh observability-start
bash scripts/run-local.sh observability-status
bash scripts/run-local.sh observability-logs
bash scripts/run-local.sh observability-stop
bash scripts/run-local.sh sync
bash scripts/run-local.sh dev
bash scripts/run-local.sh smoke-sync
bash scripts/run-local.sh tui
bash scripts/run-local.sh ui
bash scripts/run-local.sh stop
bash scripts/run-local.sh restart
```

The standalone host waits for API readiness and applies `packs/hello-world` on startup, compiling its
`.rrx` source before sending it to the API. Add repeatable `--pack PATH` options when invoking the
binary directly, or use `--no-default-pack`. If the stack is already running and you want to re-apply
the default pack, run:

```bash
bash scripts/run-local.sh sync
```

The local host seeds a bootstrap admin user into an empty database on first start:

```text
username: admin
password: admin
```

That seed happens even while HTTP auth is still disabled by default, so the usual local stack keeps working unchanged. If you later enable `RUNINATOR_AUTH_ENABLED=true` for the web service, you can immediately log in with that account and rotate it.

The bootstrap account has the human `platform/admin` assignment and needs no organization
membership. Platform is an implicit, ID-less scope, not a persisted organization. Production
deployments must supply their own `RUNINATOR_AUTH_BOOTSTRAP_ADMIN` credentials; `admin/admin`
is for local development only. Additional platform administrators can be provisioned for recovery.

The same bootstrap step also seeds a dev-only service API key and feeds it to
the embedded development worker, desktop worker, and one-shot `runinatorctl workflows apply`,
and the `bash scripts/run-local.sh sync|dev|smoke-sync` helpers. That means the
default local stack continues to work unchanged with auth off, and starts
working against an auth-enabled local web service without hand-editing configuration or exporting
extra environment variables.

When auth is enabled, store a local CLI session with:

```bash
runinatorctl login
```

That prompts for a username and password, or takes them from the global `--username` option and
the `RUNINATOR_USERNAME`/`RUNINATOR_PASSWORD` environment variables. Those globals work on any
command, so a one-shot invocation or the console signs in on demand without a separate `login`
step:

```bash
RUNINATOR_PASSWORD=… runinatorctl --username admin status
```

Keep the password in the environment rather than on the command line so it stays out of shell
history and the process listing.

An enabled organization membership is required to log in or refresh a session. Login first creates an org-less session; choose an active organization with `/auth/switch-org` (the command center does this as you change organization) before making organization-scoped requests. `runinatorctl orgs use <org-id>` persists that selection for later commands and the interactive repl; a user with a platform role can return to the platform scope with `runinatorctl orgs platform`. `runinatorctl` restores its selected organization after refreshing the stored session and will ask you to log in before calling an auth-enabled server when no valid local session, credentials, or `--api-key` is available. Remove the stored session with:

```bash
runinatorctl logout
```

The standalone composition root invokes the same database bootstrap library before starting the web
service, keeping bootstrap behavior shared with the multi-process deployment.

Once authenticated, requests are authorized on two axes, both enforced
backend-side: named **capabilities** (a documented catalog of platform/org
privileges) gate privileged handlers, and **resource grants** (View/Run/Edit/Own)
gate individual workflows and pipelines — list responses are scoped to the
workflows the caller can see, and creators are stamped as owners. The command
center hides nav/panels and disables actions the caller lacks (via `GET /auth/me`),
but that never replaces backend enforcement. See [`docs/permissions.md`](../permissions.md)
for the full model.

For rapid REXRAP development, keep a pack compiling and re-importing on every save:

```bash
bash scripts/run-local.sh dev
```

Pass `--run` to create and watch a workflow run after each successful import:

```bash
bash scripts/run-local.sh dev --run "Hello World Test"
```

When you only need to prove the local ws/waker/worker wiring with a tiny import
and one console action, use the hello-world smoke pack:

```bash
bash scripts/run-local.sh smoke-sync
```

You can also run the standalone host directly:

```bash
cargo build --workspace
cargo run -p runinator-standalone -- start
cargo run -p runinator-standalone -- start --tui
cargo run -p runinator-standalone -- tui
cargo run -p runinator-standalone -- status
cargo run -p runinator-standalone -- restart
cargo run -p runinator-standalone -- stop
```

The web service, broker, blob service, adapter host, engines, wakers, and ordinary workers run as
tasks inside one OS process. `--workers`, `--wakers`, and `--engines` set startup scale; the existing
node-pool API can change those counts live through the `standalone` provisioning backend. The
exclusive desktop-style worker is included by default and can be omitted with `--no-desktop-agent`.

`runinator-standalone tui` opens the shared operations console without changing the runtime. When
the local state file exists it offers the local server first; `--api-base-url` or
`RUNINATOR_API_BASE_URL` selects a remote server directly. `runinatorctl tui` uses the same console,
but always requires an explicit or interactively selected server. Existing CLI credentials and
stored sessions are matched to that server; the built-in localhost CLI default does not count as a
selection for either full-screen CLI.

Before a standalone daemon is launched, relative state, SQLite, pack, and control-executable paths
are made absolute. Pack imports therefore keep resolving from the invoking directory after the
daemon changes process context. Use `--ctl-path` or `RUNINATOR_STANDALONE_CTL_PATH` when sibling
executable discovery is not appropriate. WSL paths under its Linux filesystem and `/mnt` work,
including spaces; pass `/mnt/c/...` rather than a Windows `C:\\...` drive path.

For process-isolation debugging, select the supervisor explicitly:

```bash
bash scripts/run-local.sh start --topology supervisor
# or: cargo run -p xtask -- local up --topology supervisor
```

This uses `runinator-supervisor.json` to start:

- `runinator-broker`
- `runinator-blob`
- `runinator-adapter-host`
- `runinator-ws`
- `runinator-waker`
- `runinator-worker`
- `runinator-desktop-agent --headless`
- `runinatorctl workflows apply` (two one-shot pack imports)

The default worker configuration processes up to four actions concurrently. Tune
`--max-concurrent-actions` when long-running actions should not block unrelated
workflow action pickup. Once an administrator saves the platform policy in the Command Center, the
Settings → Server → Workers values supersede these standalone-worker process defaults.

### On-demand nodes

Provisionable node kinds can be spun up and scaled down on demand through the web
service's pluggable provisioner. Three backends are available: `standalone` (adds
in-process runtime tasks), `supervisor` (adds
dynamic local processes through the running `runinator-supervisor` control queue)
and `kubernetes` (scales the backing Deployments via kube-rs; the ws image
must be built with `--features kubernetes` and the `runinator-ws-provisioner`
RBAC role applied). Enable a backend with `RUNINATOR_PROVISIONER_SUPERVISOR_ENABLED`
or `RUNINATOR_PROVISIONER_K8S_ENABLED`.

Each backend is configured per node kind, and the Node Pools panel lists the
provisionable kinds (`worker`, `waker`, `webservice`, and `postgres`);
kinds without a template/deployment on a backend show as non-manageable rows so a
newly added kind is always visible and becomes scalable the moment it is wired up.
The supervisor backend reads a spawn template per kind from
`RUNINATOR_PROVISIONER_SUPERVISOR_<KIND>` (e.g. `..._WORKER`, `..._WAKER`,
JSON `{ "command", "args", "env", "cwd" }`). The kubernetes
backend reads a deployment name per kind from
`RUNINATOR_PROVISIONER_K8S_<KIND>_DEPLOYMENT` (`worker`/`waker`/`ws` default to
`runinator-worker`/`-waker`/`-ws`, other kinds are opt-in).

Drive it from the CLI or the command center's Node Pools panel (Replicas view):

```bash
runinatorctl nodes list
runinatorctl nodes spin-up --backend supervisor --kind worker --count 2
runinatorctl nodes scale --backend kubernetes --kind worker --desired 5
runinatorctl nodes scale --backend kubernetes --kind webservice --desired 3
runinatorctl nodes stop --backend supervisor --node prov-worker-<id>
```

The Kubernetes provisioner can also observe and scale `postgres` when
`RUNINATOR_PROVISIONER_K8S_POSTGRES_STATEFULSET` is set, but scale-out above
one replica is intentionally blocked unless
`RUNINATOR_PROVISIONER_K8S_POSTGRES_SCALE_OUT_ENABLED=true` is also set. Only
enable that for a replication-aware Postgres topology with safe connection
routing, such as an operator-managed primary/replica cluster fronted by
PgBouncer. The checked-in `runinator-postgres` manifest is a single-primary
development StatefulSet and should not be scaled out as-is.

The continuation-driven interpreter lives in `runinator-runtime`. Its host-free VM advances each
durable `WorkflowContinuation` through a frozen `WorkflowModule` until a yield, fork, join,
terminal, or interrupt boundary; `WorkflowVmHost` commits that boundary through `WorkflowVmStore`.
`runinator-engine` leases runnable continuations and drives that host.
The engine publishes scheduled work on the `wake` channel, and the
`runinator-waker` (a small, broker-only timer/relay) sleeps until each wake is
due and then publishes the settle it carries on the `ingress` channel for the
engine to consume. That makes the waker the timer backend for the workflow VM:
any effect that completes at a known future instant — a `wait`, an approval
expiry, a gate deadline, a debounce — is armed as a wake rather than held open
in an engine task, so a run can sleep for a week without occupying anything but
a queued message.

The durable orchestration engine — the workflow VM driver and effect dispatcher,
the effect-result consumer and infrastructure-effect host, trigger and agent-directive
publishers, plus replica/usage/metrics/notification maintenance — lives in the
`runinator-engine` library crate. `runinator-engine-worker` is only an
optional host for that engine; it does not execute provider actions and it no
longer runs the removed legacy reducer/action-dispatch loops. The engine can run in either
of two topologies. By default `runinator-ws` embeds it in-process
(`RUNINATOR_WS_RUN_ENGINE=true`), so the single-process local/dev/supervisor
stack needs no engine-worker process. Setting `RUNINATOR_WS_RUN_ENGINE=false`
makes ws serve HTTP/WebSocket only and offloads the engine to one or more standalone
`runinator-engine-worker` processes that talk to the same database and broker
directly (not the ws HTTP API), so HTTP replicas and engine replicas scale
independently. The engine is multi-replica safe: durable claims/leases
(`FOR UPDATE SKIP LOCKED`), shared-group result/ingress consumers, broker-deduped
wakes, and an idempotent per-window usage sampler let any number of
`runinator-engine-worker` (and/or engine-embedding ws) replicas run
active/active. Engine workers announce themselves as `background` replicas through broker ingress and appear in
the fleet/replica view. The Kubernetes base (`deploy/k8s/base`) and
`deploy/docker-compose.yml` ship the split topology; flip ws back to
`RUNINATOR_WS_RUN_ENGINE=true` and drop the engine-worker Deployment to fold it back
in-process. The waker holds no state and reaches the engine only over the
broker, so multiple waker replicas can run active/active. SQLite remains
the default for simple local development and single-process stacks. MariaDB and
Postgres are also supported for local development when you want a server-backed
database, and Postgres remains the intended path for multi-replica deployments.
All three run the same persistence test suite; see the dialect-parity section of
`AGENTS.md` for how to exercise the server-backed engines locally.

The local stack uses the built-in broker over raw TCP by default. The standalone
broker can also serve the same broker contract over HTTP by setting
`RUNINATOR_BROKER_TRANSPORT=http`; HTTP clients must use an endpoint like
`http://127.0.0.1:7070/`, while TCP clients use `127.0.0.1:7070`.
Kafka and RabbitMQ are available as feature-gated direct backends for the
waker, worker, web service, engine worker, and archiver. Build those binaries with `--features kafka`
or `--features rabbitmq`, set `--broker-backend kafka|rabbitmq`, use
`--broker-endpoint` for Kafka bootstrap servers or the RabbitMQ AMQP URI, and
override `--broker-effect-topic`, `--broker-infrastructure-effect-topic`,
`--broker-effect-result-topic`, `--broker-control-topic`, `--broker-wake-topic`,
or `--broker-ingress-topic` when not using the default `runinator.*`
topics/queues.
Do not scale the built-in `runinator-broker` process horizontally: each instance
has its own in-memory queue. For multi-broker high availability, run Kafka or
RabbitMQ and point every web-service/engine-worker, waker, worker, and archiver instance at the same
shared broker topics or queues.

Every non-web-service runtime announces availability, heartbeats, and clean shutdown to the
engine over broker `ingress`; web services write their own replica record as part of startup.
Worker-originated control requests travel to the engine over that same broker
`ingress` channel; API-originated `cancel`/`pause`/`resume` requests pass through
the engine and reach workers over the `control` channel. There is no direct
worker-to-waker channel.

Local runtime files are written under `~/.runinator/` by default. When using
SQLite, this includes the database at `~/.runinator/runinator.db` (which also
holds config and secrets in the `settings` table, with each value encrypted at rest by
`RUNINATOR_CREDENTIAL_KEY`), application logs under `~/.runinator/logs/`, and
standalone state and its combined log under `~/.runinator/standalone/`. The supervisor uses
`~/.runinator/supervisor/` instead.
`bash scripts/run-local.sh sync` and `dev` re-apply `packs/hello-world` by
default; use `--workflows-file` or `RUNINATOR_WORKFLOWS_FILE` to target another
`.rrx` source or pack directory.
`runinator-standalone logs` tails its combined daemon log and accepts `--component` to filter
lines. In supervisor mode, child process stdout and stderr are collected under
`~/.runinator/supervisor/logs/` with one file per process start:

```text
YYYY-MM-DDTHH-MM-SS.mmmZ__process-name__attempt-N.log
```

Each file includes a supervisor start marker with the exact configured process name, command, and working directory, then the app's normal stdout/stderr output.
The supervisor prunes this directory at startup and once per minute. By default it keeps logs for
seven days, with additional caps of 200 files and 512 MiB across inactive and active log files;
the log files of running processes are never deleted. Configure these bounds with
`log_retention.max_age_days`, `log_retention.max_files`, and `log_retention.max_bytes` in
`runinator-supervisor.json`. Set an individual value to `0` to disable that limit.

`watch` refreshes the status table. Use `logs-watch` or `logs --watch` to refresh log tails.

Use the selected host's log tail command to inspect the latest output:

```bash
cargo run -p runinator-standalone -- logs
cargo run -p runinator-standalone -- logs --component web-service --lines 100
cargo run -p runinator-supervisor -- logs
cargo run -p runinator-supervisor -- logs --component web-service --lines 100
cargo run -p runinator-supervisor -- logs --watch --lines 40
```

### Per-runtime debugging dashboard

The standalone host, web service, standalone engine worker, worker, waker, and desktop agent each
accept `--tui` for a full-screen local dashboard titled `Runinator (Edition) - Product`. The title
uses the active server profile, or `Unknown` when no trusted profile is available. Tab focuses
navigation; arrows select views or content. Left/right arrows switch between Overview, Components,
Resources, and Logs. Overview shows current
work and recent events; Components expands configuration, activity, metrics, and errors; Resources
shows one minute of CPU, RAM, network, and disk samples; Logs retains 200 lines with scrolling and
`f` to follow. The desktop agent also has an execution Profiles page with approval controls;
approval and revocation keys apply only while that page has content focus. The
standalone dashboard aggregates its embedded runtimes by role and lists instance states and errors.

```bash
# Direct local transports
target/debug/runinator-standalone start --tui
target/debug/runinator-ws --tui
target/debug/runinator-engine-worker --tui
target/debug/runinator-worker --tui
target/debug/runinator-waker --tui
target/debug/runinator-desktop-agent --tui

# A worker reaching a broker only through an already-exposed web-service relay
RUNINATOR_API_KEY='…' target/debug/runinator-worker --tui \
  --broker-mode relay --api-base-url http://localhost:8081/
```

The dashboard needs an interactive terminal; a piped or supervisor-daemon invocation falls back to
normal logs. On the standalone host, `start --tui` and `restart --tui` imply `--foreground`, even
when terminal detection falls back to normal logs. While a dashboard is open, stdout logging is
kept in the normal log file so it cannot corrupt the display. Press `q`, `Esc`, or `Ctrl-C` to
request the process's usual graceful shutdown. `runinator-standalone status` reports the stored
edition, host, PID, snapshot freshness, component states, restarts, errors, and local endpoints.
Use `status --json` for one machine-readable snapshot or `status --watch --json` for one JSON object
per line without terminal control codes. `logs --watch` resumes after the log is truncated or
replaced. The supervisor monitor shows the selected process's start time, restart and exit history,
command, working directory, log path, and last error.

### Operations console

The shared `runinator-tui` library owns the full-screen console, supervisor display, desktop
controls, runtime dashboards, ANSI log rendering, and terminal capture. The startup splash, operations console, runtime resource dashboard, supervisor display, and interactive command console share
black panels, amber headings and selections, and color-coded status labels. It starts on Workflows.
The sidebar groups all views into Launch (Workflows, Pipelines, Missions), Track (Workflow Runs,
Pipeline Runs, Attention), and Operate (Overview, Components, Schedules, Ingress, Diagnostics, Logs,
System).

At 80×24 the sidebar and table are visible; at 120 columns a selected-item preview appears. Smaller
terminals use one content pane and the command menu. Tab/Shift-Tab changes focus, Ctrl-Left/Right
changes views, and arrows or j/k select items. Each view remembers its selection and search. Click
sidebar destinations, table rows, fields, or footer actions, and use the mouse wheel to scroll the
pane under the pointer. Esc returns from a form or detail; q exits when not editing text. Ctrl-C
exits from any form, detail, or pending request.

F4 or `:` opens the searchable command menu: type to filter, select with arrows, then press Enter.
F1 or `?` opens contextual help, `/` searches, and Ctrl-R refreshes without conflicting with the
Attention view's reject shortcut. The footer lists the most relevant actions; the menu contains
additional actions. Refresh requests run independently of input and rendering, retain successful
data on failure, and show stale/error status. Repeated submissions are blocked while an action is
pending. The animated startup splash runs during initial loading for at least two seconds.

The definition views support Enter for readable details (F2 there opens full JSON), `n` for guided
launch, and `e` to enable or confirm disabling. Successful launches open live progress for the created
workflow or pipeline run; mission launches select the resulting mission. Launch forms show field
hints, validation errors, and Submit/Cancel buttons, retaining values after a failed submission. Ordinary pipelines use their default parameters as a guided
starting point; mission recipes open the mission ingress form. Advanced JSON launch is available
for ordinary workflows and pipelines. Launch and mission inputs open a full-screen field form:
Tab or Down moves forward, Shift-Tab or Up moves back, Enter advances to the submit row,
Ctrl-S submits from any field, Space toggles a boolean, and Esc cancels. Empty fields use their
displayed defaults; validation returns focus to the invalid field. The run views show recent
server-paginated history by default, including completed runs, and refresh the displayed page
automatically. `h` toggles active-only runs, including paused and waiting work, independently
in each view. The table title identifies the selected mode. In history,
`f` filters by `status=failed`, `from=YYYY-MM-DD`, `to=YYYY-MM-DD`, and `order=asc|desc`;
`n` and `b` move between pages. Empty permission-filtered pages are skipped during manual and
automatic refresh; failed page navigation retains the cursor and back stack for retry. Enter opens
a
live progress graph, `t` switches to a proportional Gantt chart, `g` returns to the graph, `s`
shows a readable summary, F2 shows JSON, and Esc returns to the list. The graph includes the
frozen full topology with pending nodes, labeled links, visit counts, and retry rows. When a frozen
snapshot is unavailable, it shows the observed execution path and warns that pending topology is
unknown. Pipeline attempt bars split persisted waiting and active times; historical workflow
effect claim/start times are not retained, so settled effect bars show their recorded interval
without an invented split. Pure workflow nodes appear as ticks. On narrow terminals, Gantt becomes
a scrolling duration list. A failed detail refresh freezes live bars and labels the view stale
while retaining the last successful data. Enter on a graph node or effect opens its journal,
output, errors, and artifacts. Select an artifact with `1` through `9`, then `d` to download it;
the console prompts for a destination and confirms overwrites. Pipeline member rows open their
workflow run progress. Parent-run and diagnostic links open the requested progress directly, even
if list filters or pagination would hide it. `r` or Ctrl-R refreshes the open graph, preserving its
selected row, mode, and artifact inspection. `p` pauses,
`u` resumes, and `x` confirms cancellation for ordinary active runs. Pipeline-member workflow
runs and mission-managed pipeline epochs remain inspectable but are controlled through their
parent Pipeline Run or Missions view; terminal runs have no direct pause/resume/cancel controls.
Workflow replay remains available for standalone workflow runs. Schedules shows cron triggers,
next execution, and durable recent decisions including skipped ranges. `n` creates a cron trigger,
`e` opens a form for its expression and timezone, Space enables or confirms disabling, and Enter
opens firing history;
`n` loads older firing decisions and `o` opens the linked run for the selected decision.
Workflow and pipeline definition details include
manual and chained triggers; failed definition or trigger requests visibly mark cached details as
stale or incomplete. Ingress shows adapter health, poll attempts, deliveries, and held
delivery decisions; approve, retry, and drop are offered only for permitted delivery states.
Component and ingress searches filter both the displayed rows and their inspection targets.
Ingress displays reported adapter health and retains successful data with an error indicator
when a refresh fails. Open delivery lists refresh automatically and preserve the selected delivery;
failed attempts or delivery requests are reported rather than shown as successful empty results.
Mission details label unavailable sections and use the fetched mission status. Diagnostics links
connection freshness, component health, failed runs, adapter failures, and
overdue schedules back to their owning views. An overdue pending trigger is shown as overdue;
only a recorded skipped slot or range is counted as skipped. Components can scale supported
groups, and Logs can filter retained process logs. Enter also opens readable details for
components, replicas, missions, and approvals. `?` shows keyboard help. System shows the active
edition, topology, license, capabilities, transition, and local host. Local standalone attachment
supplements API data from an atomic, versioned `dashboard.json`; remote
views reconnect and retain the last successful display while stale. Standalone and supervisor
snapshots older than six seconds, invalid timestamps, and stopped host PIDs are marked stale.

The command console uses the same edition-aware title in its status line, alongside the session,
server, and a `connected` or `unverified` connection indicator.

## Cross-platform Local Run (xtask)

`xtask` is a plain Rust binary (`cargo run -p xtask -- <subcommand>`) that builds the
workspace and starts `runinator-standalone`, identically on Windows, macOS, or Linux, with no
PowerShell or Bash dependency:

```bash
cargo run -p xtask -- local up
```

This builds the workspace (unless `--skip-build`), makes sure the console plugin is
copied into `~/.runinator/plugins/` where the worker looks for it by default, then runs
`runinator-standalone start --foreground` against the `target/debug` binaries in place. Stop it
with `Ctrl+C`; pass `--topology supervisor` to select the old process topology.

To run that same local stack against MariaDB, select the backend and pass a
MariaDB's `mysql://` wire-protocol URL (these become `RUNINATOR_DATABASE`/`RUNINATOR_DATABASE_URL`
environment variables for the web-service process, the same convention `bash
scripts/run-local.sh` documents above):

```bash
cargo run -p xtask -- local up \
  --database mariadb \
  --database-url 'mysql://runinator:runinator@127.0.0.1:3306/runinator'
```

`--database postgres` works the same way with a Postgres URL. SQLite continues
to use `--database-path` (defaults to `~/.runinator/runinator.db`). `cargo run
-p xtask -- build` on its own just builds the workspace plus the host-only
generic Keychain collector command (`tools/keychain-export`)
without starting anything.

### Desktop execution-profile status

The desktop agent shows local profile approvals before starting collection. New or changed
approvals appear in the agent window and trigger a native notification once per configuration.
Requested collections and actions executing on the desktop also trigger native notifications;
collection progress and failures remain available under **Execution profiles** and in the log.
`runinatorctl execution-profiles status [profile-id]` reports each desktop's approval, last contact,
last successful collection, sanitized collection error, publication state, and latest requested
operation without exposing profile contents.
System prompts such as macOS Keychain access are separate from Runinator's saved local approval.

Execution-profile approval, collection, publication, and failure changes update Command Center
through its scoped WebSocket event stream. Background refreshes reload both definitions and
collection status; the page retains polling as a fallback if an event is missed.

### Shared terminal shell

All full-screen TUIs use the same black/amber shell: a two-row identity header, left function
navigation, main content, status line, and command strip. Navigation collapses below 80 columns
or 24 rows; operations and supervisor views add a detail preview when space permits.
The command strip and mouse targets use the same command definitions, with commands enabled
for the active view. Operations additionally exposes these commands through its F4 palette.
Runtime and supervisor views share navigation commands while retaining their respective
stop-process and detach behavior.

In the interactive command console, F4 cycles Command, Transcript, and Help; F1 opens help
and Esc returns to input. Clicking a sidebar entry or pane focuses it. Completion (Tab), input
history, independent transcript/input scrolling and captured output work as before. Input follows
the caret vertically and horizontally, including wide Unicode characters; Ctrl-D exits from any
pane when input is empty. While a
command runs, the command strip offers cancellation and navigation; submission and completion
return when the command finishes. Plain and headless output bypass the shell and splash.
