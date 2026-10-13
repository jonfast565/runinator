# Runinator Enhancement Roadmap

> Historical planning record. Entries describe the repository when they were written; use
> `AGENTS.md`, `docs/architecture.md`, and the current code for active architecture. In particular,
> historical MySQL and MongoDB references do not describe supported backends today.

## Context

This is an advisory survey, not a single implementation task. It tracks the remaining gaps in **operational maturity**, **frontend polish/accessibility**, and **runtime/product completeness**, ordered by priority rather than by the survey that discovered them.

Item IDs are **stable** — an item keeps the number it was first filed under (5.3, 6.3, …) even as its priority moves, so "do 6.3" keeps meaning the same thing. The ordering lives in the priority bands below; the tier numbers are just names.

The guiding constraint from `AGENTS.md`: keep dependency direction services→shared-contracts, keep changes scoped to the crate that owns the behavior, and thread any shared-contract change through every broker backend, mapper, and config file.

**Latest source audit:** 2026-09-04; items 10.1–10.20 below.

**Last reprioritized:** 2026-09-04, after the systems-inspired product review (11.1–11.4).

**Unified code packages — Command Center:** Functions and Providers share one Packages catalog,
with version-specific callable schemas, authentication, runtime/environment configuration, immutable
versions, promoted aliases, and observed per-worker preparation status. Provider names remain
visible authoring identities alongside canonical package references. Runtime-only contracts remain
read-only catalog entries. Source editing uses files/CLI; normal calls generate preparation telemetry,
and stale or absent observations never imply readiness.


---

## Priority at a glance

| # | Item | Band | Owning crates |
|---|------|------|---------------|
| 10.1–10.7 | Audit: durability and execution correctness | **P1** | archiver, broker, worker, engine, database |
| 10.8–10.19 | Audit: scale, availability, and listing correctness | **P2** | runtime, ws, worker, broker, engine, deploy |
| 10.20 | Audit: waker contract documentation | **P3** | waker, docs |
| 8.1 | Narrow persistence contracts | **shipped 2026-08-22** | store, engine, ws-* |
| 8.2 | Application-service boundary for HTTP | **shipped 2026-08-22** | engine, ws-* |
| 8.3 | Restore broker-only waker | **shipped 2026-08-22** | waker, service-bootstrap |
| 6.8 | Secret expiry warnings | **P1** | engine, utilities |
| 9.1 | Replay safety planner | **P1** | engine, ws-runtime, command-center |
| 9.2 | Approval routing and escalation | **P1** | models, runtime, engine, REXRAP, command-center |
| 9.3 | Published workflow I/O contracts | **P1** | models, store/database, REXRAP, pack, ws-authoring |
| 8.4 | Decouple UI event publication from engine | **shipped 2026-08-22** | comm, broker-core, engine, ws-core |
| ~~8.5~~ | ~~Separate provider metadata from executors~~ | **declined 2026-08-22** | provider-catalog, pack, lsp, ctl, worker |
| 5.3 | Inbound webhook triggers | **P2** | ws, models |
| 6.5 | Cross-run analytics | **P2** | database, ws, command-center |
| 6.9 | Shareable run forms | **P2** | ws, command-center |
| 9.4 | Durable outbound event subscriptions | **P2** | models, engine, ws-runtime, command-center |
| 9.5 | Dead-letter remediation | **P2** | store/database, engine, ws-runtime, command-center |
| 9.6 | Editor-first workflow tests | **P2** | workflows, REXRAP, ctl, command-center |
| 11.1 | Named outputs and lifecycle disposition | **P2** | models, blob, engine, REXRAP, command-center |
| 11.2 | Structured execution outcomes | **P2** | models/comm, workflows, engine, worker, REXRAP |
| 11.4 | Durable workflow state and mailboxes | **P2** | models, store/database, runtime, engine, REXRAP |
| 8.6 | Split the utilities catch-all | **shipped 2026-08-22** | observability, secrets, platform, pack-wire, data-export |
| 5.6 | AI cost & token accounting | **shipped 2026-09-16** | provider-ai, comm/models, database, command-center |
| 5.2 | AI-assisted REXRAP authoring | **P3** | command-center, provider-ai |
| 5.7 | Pack environments + promotion | **P3** | ctl, ws, settings store |
| 9.7 | Pack provenance and signing | **P3** | pack, pack-wire, ctl, ws-authoring, database |
| 9.8 | End-to-end trace propagation | **P3** | observability, comm, engine, worker, ws |
| 11.3 | Single-resource atomic action batches | **P3** | provider-db, provider catalog, worker, REXRAP |
| 7.1–7.8 | Loop / iteration semantics | **shipped 2026-08-13** | models, reducer, workflows, REXRAP, command-center |
| 6.6 | Workload classes, priority, and fairness | **P4** | models, store/database, engine, worker |
| 6.7 | Retention & redaction policy | **P4** | archiver, database, models |
| 1.2 / 2.2 / 2.3 / 2.1 | Continuous quality track | parallel | varies |

---

## 2026-09-04 codebase audit — items 10.1–10.20

Source audit dated 2026-09-04. These are open findings from static inspection, not reproduced
incidents or benchmark results. The review sampled orchestration, persistence, broker transports,
worker execution, authorization, API listing, artifact lifecycle, and deployment configuration;
it is not an exhaustive security or correctness audit. No builds, tests, or deployments were run.

Priorities within this audit: **P1** = possible data loss, duplicate side effects, or stranded execution;
**P2** = scalability, availability, or user-visible correctness; **P3** = contract/documentation drift.
The acceptance checks below describe future implementation work, not checks performed during this audit.
These findings supplement the historical items; shipped entries are not being reopened wholesale.

### Durability and execution correctness

#### 10.1 — P1 — Make archive files durable before deleting source rows

- [x] Fix archive finalization in [runinator-archiver/src/archive_writer.rs](runinator-archiver/src/archive_writer.rs),
  `write_archive_jsonl_files` and `archive_one_batch`.

`GzEncoder::finish()` returns a `BufWriter<File>`, but that writer is immediately dropped. Errors
flushing its final buffered bytes are therefore not propagated. The temporary file is renamed and
the corresponding database rows are deleted without explicitly syncing the file or directory.
A final write failure or host crash can leave an incomplete/missing archive after source deletion.
Explicitly flush and check the returned writer, sync the file, rename, and sync the directory before
allowing deletion. Add fault-injection coverage for final-buffer write errors and interrupted
finalization; database rows must remain recoverable whenever durable archive completion is uncertain.

Implemented 2026-09-06: final buffered writes and flushes are checked, files are synced before
rename, and Unix directory entries are synced before deletion. Writer failure injection and a
SQLite failure/retry regression cover error propagation and source retention. Power-loss testing
has not been performed; non-Unix directory durability is documented in `runinator-archiver/RETENTION.md`.

#### 10.2 — P1 — Track contiguous Kafka acknowledgements per partition

- [ ] Replace individual offset commits in
  [runinator-broker/src/adapters/kafka.rs](runinator-broker/src/adapters/kafka.rs), `ack_pending`.

Every acknowledgement commits that message's `offset + 1`, although the
[worker](runinator-worker/src/effect_worker.rs) and [waker](runinator-waker/src/lib.rs) process multiple
deliveries concurrently. If offset 11 finishes before offset 10, committing 12 also skips unfinished
offset 10 after a crash/rebalance. `take_pending` additionally removes retry information before the
commit succeeds, and `nack_pending` seeks a consumer that may have other deliveries in flight.
Track completion gaps per assigned partition, commit only the contiguous completed prefix, and
preserve pending state across failed commits. Verify out-of-order completion, commit failure,
nack with concurrent work, and rebalance/restart against a real Kafka backend.

#### 10.3 — P1 — Route Kafka targeted work independently of partition ownership

- [ ] Reconcile target routing with Kafka consumer groups in
  [kafka.rs](runinator-broker/src/adapters/kafka.rs), `KafkaChannel::build_consumer` and `nack_pending`,
  and [the Broker defaults](runinator-broker-core/src/lib.rs), `receive_effect_for`/`receive_agent_for`.

Agents share `runinator.agents`; Kafka workers normally share `runinator-workers`
([worker config](runinator-worker/src/config.rs)). A target mismatch is handled by seeking the
same partition back to the same offset. That does not transfer the partition to the matching
replica. A partition assigned to an incompatible worker/agent can repeatedly redeliver the same
command while its intended recipient remains idle. Introduce routing that accounts for consumer
capabilities/replica identity, or explicitly reject unsupported targeted configurations. Verify
two differently labeled workers and two targeted agents while partition assignments remain stable.

#### 10.4 — P1 — Separate execution ownership from the logical effect identity

- [ ] Strengthen reservations across [effect_worker.rs](runinator-worker/src/effect_worker.rs),
  `process_provider_effect`, and
  [delivery.rs](runinator-database/src/operations/delivery.rs), `claim_idempotency_key`.

Workers pass `command.effect_id` as the reservation owner. The SQL claim treats an unfinished
reservation already owned by that ID as acquired, so two replicas processing the same effect both
qualify. The `in_flight` duplicate guard is process-local. This is reachable during a slow action:
the [in-memory broker](runinator-broker-core/src/in_memory.rs) reclaims deliveries after 30 seconds
and the broker contract has no lease-renewal operation. Reservation API errors also deliberately
fall through to provider execution; provider-native idempotency is not universally guaranteed.
Use a distinct execution-attempt lease owner/fencing token, maintain it during execution, and
define when execution may proceed without a reservation. Verify two workers receiving the same
effect during a long action and an API outage; duplicate settlement protection alone is insufficient.

#### 10.5 — P1 — Persist and retry deadline-wake publication

- [ ] Make deadline publication recoverable in
  [effect_deadline.rs](runinator-engine/src/effect_deadline.rs), `arm_with_grace`, and
  [loops.rs](runinator-engine/src/loops.rs), `run_workflow_effect_dispatcher`.

A failed `publish_wake` is logged and swallowed; the dispatcher then marks the effect dispatch
published. A crash after effect publication but before deadline publication has the same gap.
If the worker dies or no worker matches, the effect can remain waiting without its promised
backstop. Persist the deadline intent alongside the durable effect/dispatch and retry it through a
separate durable publication state, preserving the requirement that wake failure must not suppress
provider dispatch. Verify wake-channel failure and crashes between each publication/marking step.

#### 10.6 — P1 — Prevent future wakes from starving already-due wakes

- [ ] Correct scheduling fairness between [waker_loop/handle_wake](runinator-waker/src/lib.rs) and
  [InMemoryBroker::nack_wake](runinator-broker-core/src/in_memory.rs).

The waker reserves one of 32 default slots before receiving, sleeps up to 20 seconds for a future
wake, then nacks it. The in-memory backend puts that wake at the **front** of the queue. If all slots
hold distant-future wakes, each released slot can immediately receive the same future work while
due wakes behind it remain blocked. This contradicts the stated guarantee that concurrency avoids
head-of-line blocking. Add due-time-aware delivery or a fair delayed queue, and bound timer churn
on other backends too. Verify more than the concurrency limit of far-future wakes followed by an
already-due wake; its latency must not depend on the distant deadlines.

#### 10.7 — P1 — Fence dispatch completion and keep batch leases valid

- [ ] Rework batch dispatch in [loops.rs](runinator-engine/src/loops.rs),
  `run_workflow_effect_dispatcher`/`run_correlated_orchestration_reducer`, and dispatch marking in
  [workflow_vm.rs](runinator-database/src/operations/workflow_vm.rs).

Loops lease an entire batch and process it serially. Defaults allow 100 claims with 60-second
dispatch/reducer leases ([server settings](runinator-models/src/server_settings.rs)); slow broker or
database calls can exhaust later items' leases before processing begins. Dispatch success/failure
updates match only the dispatch ID, not the current lease owner, so a stale publisher can clear a
new owner's claim. The effect dispatcher also reuses the batch's original `now` when constructing
expiry times. Claim close to execution, renew bounded in-flight leases, and fence updates with an
owner/token. Verify a slow first item with two publishers, including failed publication after takeover.

### Scale and availability

#### 10.8 — P2 — Isolate failures within a claimed VM batch

- [ ] Change [WorkflowVmHost::drive_runnable](runinator-runtime/src/workflow_vm_host.rs) to return
  per-continuation outcomes and release or otherwise recover unprocessed claims promptly.

The host claims a batch for a fixed 30 seconds, then uses `drive_claimed(...).await?` in a serial loop.
One bad continuation aborts the batch, discards already accumulated outcomes, and leaves later
claims untouched until expiry. Slow batches also outlive their leases. Continuation revision CAS
helps protect persistence but does not prevent wasted work or latency. Add independent error
handling and a bounded execution/lease policy. Verify a failing first/middle continuation does not
block healthy neighbors or suppress handling of outcomes already committed.

#### 10.9 — P2 — Apply bounded pagination to every workflow-run query

- [ ] Unify listing in [get_workflow_runs](runinator-ws-runtime/src/handlers/runs.rs) and the
  [run](runinator-database/src/operations/runs.rs)/[engine](runinator-database/src/operations/engine.rs)
  store queries.

Only the unfiltered recent-run branch applies the 200 default/1,000 maximum limit. Supplying
`status`, `name`, or `workflow_id` returns before that logic and loads all matching rows.
`fetch_workflow_runs_for_workflow` also loads execution state separately for every returned run.
Opening a long-lived workflow can therefore create a large response and an additional query per
historical run. Add cursor pagination and consistent limit validation to all branches, with compact
list projections and detail fetched separately. Verify all filter combinations against large histories.

#### 10.10 — P2 — Apply authorization before the recent-run limit

- [ ] Move visibility into the bounded query used by
  [get_workflow_runs](runinator-ws-runtime/src/handlers/runs.rs) and
  [fetch_recent_workflow_runs](runinator-database/src/operations/runs.rs).

The handler fetches the newest runs globally and only then calls `filter_runs`. If other tenants
own the newest 200 rows, a user receives an empty list despite having visible history. Increasing
the limit only moves the cutoff; there is no cursor to reach omitted records. Filter by authorized
resources before ordering/limiting, through the owning store contract. Verify interleaved tenant
history returns a full page of the caller's visible runs without exposing unauthorized records.

#### 10.11 — P2 — Replace catalog-wide authorization scans with scoped queries

- [ ] Optimize [AuthzChecker::visible_resource_ids/resource_permission](runinator-ws-middleware/src/authz.rs)
  and the corresponding RBAC store contract.

For each non-admin listing, `visible_resource_ids` loads every ownership row for a resource type,
then serially calls `resource_permission`. That refetches ownership and, for eligible resources,
effective grants. Even a tenant with a handful of workflows pays for the global catalog on every
request; workflow-run listing does this before selecting its query branch. Add tenant/principal-scoped
visibility queries or bulk permission evaluation while preserving ownership, role, and token-ceiling
semantics. Measure query counts as unrelated tenants grow and verify equivalent deny-by-default results.

#### 10.12 — P2 — Make the function cache safe for concurrent invocations

- [ ] Add coordinated publication and usage leases to
  [PackageCache::stage/evict_to_fit/unpack_with_limits](runinator-worker/src/function_cache.rs).

The shared cache has no per-digest staging lock: concurrent misses both download/unpack, and each
publisher removes the existing target before renaming its staging directory. Eviction recursively
deletes entries without checking active users or excluding other staging directories. A returned
path can disappear before invocation mounts it, and deleting files is not made safe merely by an
existing directory mount. Capacity admission also counts compressed incoming bytes against expanded
on-disk usage. Coordinate duplicate downloads, publish without deleting a live winner, pin entries
through invocation, and account for expanded size. Verify concurrent same-digest misses and eviction
while an invocation is starting/running.

#### 10.13 — P2 — Move function-cache disk and decompression work off async threads

- [ ] Isolate blocking work in
  [PackageCache::stage](runinator-worker/src/function_cache.rs).

After its async download, `stage` synchronously hashes the archive, scans directory trees, deletes
cache entries, decompresses ZIP files, and writes the ready marker. Supported limits reach 256 MiB
compressed and 512 MiB expanded per archive. Concurrent cache misses can occupy Tokio executor
threads needed for cancellation, broker handling, and other work. Put the blocking phase behind a
bounded `spawn_blocking` boundary and coordinate it with cache admission. Verify large cold-cache
invocations leave async heartbeat/cancellation latency bounded.

#### 10.14 — P2 — Bound and coalesce UI-event publishing

- [ ] Replace one detached task per event in
  [UiEventPublisher::emit](runinator-broker-core/src/ui_events.rs) with a bounded publisher queue.

Every state change spawns an independent broker publication task with no shared concurrency limit,
coalescing, or shutdown drain. When publication slows, pending tasks and cloned event payloads can
grow with the mutation rate despite the events being best-effort refresh hints. Use a bounded queue,
coalesce repeated resource changes, and define overflow/resync behavior and metrics. Verify a stalled
broker does not cause unbounded publisher memory/task growth and reconnect still refreshes clients.

#### 10.15 — P2 — Bound the built-in broker and make its durability limits explicit

- [ ] Define capacity/backpressure and recovery guarantees for
  [InMemoryBroker](runinator-broker-core/src/in_memory.rs) and its
  [standalone TCP/HTTP server](runinator-broker/src/bin/main.rs).

The standalone server always constructs `InMemoryBroker`; changing transport does not add durable
storage. Work queues/in-flight maps have no configured capacity, share one state mutex, and are
lost on process restart. A successful publish can already have caused a durable dispatch to be
marked published, or a worker to acknowledge after publishing its result, before that loss.
Treat this as an explicit local/development tradeoff rather than equivalent durability to an
external broker. Add bounded admission and document/enforce topology requirements; durable use
requires persistence or reconciliation of accepted-but-lost messages. Verify queue saturation and
restart behavior, including infrastructure wakes and completed provider results.

#### 10.16 — P2 — Reject rate-limit values that cannot construct a valid quota

- [x] Align [RateLimitConfig::validate/quota](runinator-ws-middleware/src/rate_limit.rs).

Validation says RPS must be greater than zero but accepts `0.0` through the inclusive range
`0.0..=1_000_000_000.0`. `quota_for` then computes `Duration::from_secs_f64(1.0 / rps)`, which cannot
represent infinity. Extremely small positive RPS can also produce an unrepresentable duration.

The [router](runinator-ws/src/router.rs) constructs the limiter even when it is disabled. Validate
strict positivity and representable refill intervals, returning a configuration error instead of
panicking. Cover zero, negative zero, subnormal positive values, and disabled configurations.

Implemented 2026-09-06: validation and construction share one quota conversion. It rejects zero,
non-finite values, unrepresentable intervals, and burst refill durations that overflow Governor's
nanosecond representation. Regression tests cover invalid inputs and valid fractional/boundary quotas.

#### 10.17 — P2 — Keep rate-limit maintenance off the per-request hot path

- [ ] Bound maintenance in [RateLimiter::check](runinator-ws-middleware/src/rate_limit.rs).

Once the keyed store exceeds 10,000 entries, every request calls `retain_recent()`. With more than
10,000 active/non-evictable keys, each request continues to trigger maintenance; this threshold
does not impose a hard memory cap. The same code serves the always-on login/enrollment throttle.
Schedule maintenance at a bounded cadence and define admission/overflow behavior for key churn
without resetting active clients' limits. Verify sustained traffic above the threshold has bounded
maintenance frequency and preserves throttle enforcement.

#### 10.18 — P2 — Scale execution services using backlog and latency signals

- [ ] Extend [deploy/k8s/base/autoscaling.yaml](deploy/k8s/base/autoscaling.yaml) beyond CPU-only
  autoscaling for workers and wakers.

Both HPAs target 70% CPU, but worker concurrency can be exhausted by waiting on external services
and waker slots by sleeping on timers. Their queues can grow while CPU remains low, so adding an
HPA does not by itself scale these bottlenecks. Expose and use ready backlog/oldest-work age,
in-flight saturation, and overdue-wake lag, retaining explicit replica limits. Verify an I/O-bound
worker backlog and overdue wakes trigger scaling without needing artificial CPU load; distinguish
future timers from work that is actually due.

#### 10.19 — P2 — Give uploaded blobs a recoverable lifecycle

- [ ] Add lifecycle tracking and reconciliation across
  [artifact_storage.rs](runinator-engine/src/artifact_storage.rs),
  [WorkflowFiles::store_file](runinator-engine/src/services/workflow_files.rs),
  [artifact uploads](runinator-ws-runtime/src/handlers/artifacts.rs), and
  [the archiver](runinator-archiver/src/main.rs).

Artifact upload creates a fresh UUID object before the worker reports metadata; a lost response,
failed result publication, or retry can leave unreferenced objects. Workflow-file upload similarly
puts bytes before `insert_file`, with no cleanup if insertion fails. Archive processing removes
output/file rows while retaining their JSON, but does not define a corresponding byte-retention
transition. `delete_artifact_bytes` has no production caller in the reviewed tree. Introduce durable
upload identities, staged-object expiry, and retryable deletion/reconciliation. Explicitly preserve
bytes referenced by retained archives. Verify upload/metadata failure windows and retention without
either orphan growth or broken archive references.

### Contract consistency

#### 10.20 — P3 — Update the documented waker contract to match its actual payloads

- [ ] Reconcile [runinator-waker/AGENTS.md](runinator-waker/AGENTS.md),
  [docs/architecture.md](docs/architecture.md), and waker module/function documentation with
  [settle](runinator-waker/src/lib.rs).

The guides describe a waker that always relays a prebuilt `WsIngressCommand::SettleEffect` verbatim.
The implementation also recognizes `orchestration_intent` and `timer_interrupt` payloads and builds
their corresponding ingress commands. This is still a broker-only relay, but its documented
contract is narrower than the implemented protocol and can mislead future transport/consumer
changes. Describe all supported wake variants, their dedupe/timestamp behavior, and the boundary
between relaying an engine decision and making one. Review the docs against the shared `WakeCommand`
and ingress variants without adding another timer-settlement path.

---

## P1 — close correctness and boundary gaps

### 8.1 Narrow persistence contracts — shipped 2026-08-22
- **Delivered:** `runinator-engine` now depends on `runinator-store` in production and reserves `runinator-database` for SQLite-backed tests. Repository and loop bounds use their owning role traits; `BackgroundEngineStore` names the durable background-loop slice.
- **HTTP boundary:** `runinator-ws-middleware`, `runinator-ws-identity`, `runinator-ws-authoring`, and `runinator-ws-runtime` no longer declare a concrete-database dependency. Authentication uses `AuthStore + RbacStore`; `AuthorizationStore` and `RunOperationsStore` name the genuine cross-domain authorization and run-operation use cases, while CRUD and single-domain endpoints bind directly to role contracts.
- **Composition rule:** `DatabaseImpl` remains only the full-store composition contract, used for schema initialization and composition roots. SQL implementations and dialect mapping remain in `runinator-database`.

### 8.2 Application-service boundary for HTTP — shipped 2026-08-22
- **Owning crates:** `runinator-engine`, `runinator-ws-core`, `runinator-ws-identity`, `runinator-ws-authoring`, `runinator-ws-runtime`.
- **Delivered:** `runinator-engine::services` now owns the command/query seams for workflow authoring, runs, pipelines, scheduling, replicas, packages, functions, artifacts, notifications, console execution, debugging, catalog operations, and automation. Their handlers translate HTTP and perform authorization, then call an injected service; durable publication, broker control, and optional embedded-engine nudges occur only after the service's persistence work succeeds.
- **Boundary:** each service binds only the store roles and capability ports it needs. The three WS domain crates no longer re-export engine implementation modules, and `runinator-ws-middleware` resolves a run parent through its own engine-store bound rather than an engine repository compatibility alias. The `runinator-ws` source lint ratchets both requirements across every handler crate.
- **Identity exception:** direct store access remains intentionally limited to thin identity/tenancy/billing CRUD, credentials, VM operator rows, catalog startup seeding, and readiness. The closed allowlist in `runinator-ws/src/store_access_tests.rs` documents and tests those exceptions; the runtime does not orchestrate them, so an `IdentityAdmin` facade would add indirection without owning a cross-domain transaction.

### 8.3 Restore the waker's broker-only boundary — shipped 2026-08-22
- **Delivered:** `runinator-waker` now starts directly from `ProcessResources` plus a
  `BrokerConsumerProfile::Waker` broker client. Its identified broker consumer (`client_id` and
  shared wake consumer group) consumes `wake` and publishes settles to `ingress`; it has no API
  client, API URL/key settings, or HTTP registration retry policy. Its availability, heartbeat,
  and clean shutdown now travel through the same broker ingress lifecycle protocol as workers,
  background engines, and archivers. A
  ten-second broker health heartbeat verifies the transport without emitting a durable work
  message; it records success/failure metrics and never changes relay behavior. Liveness remains
  local while broker lifecycle observations supply fleet visibility.
- **Bootstrap cleanup:** the unused API-client resource was removed from
  `runinator-service-bootstrap`, so the waker no longer transitively links `runinator-api`.
- **Verification:** a process-level TCP-broker test starts no web service and proves a waker can
  consume and settle a due wake. The in-memory relay tests remain the behavioral contract for the
  core loop.

### 6.8 Secret expiry warnings
- **Owning crates:** `runinator-engine` (settings store), `runinator-secrets` (credential store).
- **Problem:** The creds-sync pack copies credentials on a cron, but nothing warns **before** one expires — the first signal is a failed job.
- **Approach:** Optional expiry metadata on settings-store secrets and a scan that raises a notification ahead of expiry.
- Delivered through the shipped notification-policy layer (**6.1**, Appendix B); it is the cheapest proof that layer generalizes beyond run failures.

### 9.1 Replay safety planner
- **Implemented in 0.15.644:** frozen-snapshot planning, conservative action/idempotency evidence, receipt-backed ancestor seeding, and fingerprint-bound acknowledgement through the API, CLI, and command center. Stateful or incomplete ancestry is blocked. See [replay and contract guidance](docs/help/replay-and-contracts.md).
- **Owning crates:** `runinator-engine` (debug/run operations), `runinator-ws-runtime`, `runinator-command-center`.
- **Problem:** A replay is deliberately capable of re-running external effects. The engine already refuses a restart point whose ancestry crosses stateful control flow, but the operator sees only a generic confirmation and cannot tell which prior outputs will be seeded, which actions will execute again, or whether their idempotency keys make that safe.
- **Approach:** Add a read-only replay-plan endpoint that returns the frozen definition, selected restart point, seeded ancestor receipts, actions that will execute, each action's declared/resolved idempotency posture, and a `safe` / `review` / `blocked` verdict. The command center presents this plan and requires an explicit unsafe acknowledgement where appropriate; the existing replay command remains the sole mutating path.
- **Boundary note:** The classification belongs beside `repository::debug`, not in the UI. Model it as a typed `ReplayPlan` and derive it only from the frozen run snapshot and durable receipts, never from the workflow's current definition.

### 9.2 Approval routing and escalation
- **Owning crates:** `runinator-models`, `runinator-runtime`, `runinator-engine`, `runinator-rexrap-*`, `runinator-command-center`.
- **Problem:** The current approval node has a prompt/type and waits for one approve-or-reject decision. Real operational approvals need a named assignee or role, delegation, a quorum, reminder cadence, an escalation target, and a durable record of why a human acted.
- **Approach:** Introduce a typed approval policy with recipients (users, teams, or role scopes), quorum/any-one rules, expiry behavior, reminders, escalation stages, delegation, and optional decision comments. Freeze the resolved policy with the approval effect; arm reminders/escalations as engine-owned wakes, then deliver them through the existing notification-policy machinery.
- **Boundary note:** Authorization and recipient resolution must occur in the engine/service layer, with every decision audited. Do not implement escalation as command-center timers or direct provider calls; it must survive a week-long parked run and replica failover.

### 9.3 Published workflow I/O contracts
- **Implemented in 0.15.644:** persisted declared output types (undeclared outputs remain `Any`), structural compatibility and direct-dependent impact, major-version enforcement with authorized audited overrides, and atomic head/revision/audit publication for saves and pack imports. Revision history previews contract impact; existing runs retain their frozen modules.
- **Owning crates:** `runinator-models`, `runinator-store`/`runinator-database`, `runinator-rexrap-sema`, `runinator-rexrap-codegen`, `runinator-pack`, `runinator-ws-authoring`, `runinator-command-center`.
- **Problem:** REXRAP can declare a workflow return shape, but stored definitions only persist input schema; when the authoring service builds signatures for existing workflows it assigns the output `Any`. Published subflows consequently lose a type boundary, and revision history cannot explain whether a change is breaking.
- **Approach:** Persist a declared/inferred output contract with each workflow revision, use it for subflow typing, and classify input/output changes as compatible or breaking. Add an impact view for direct subflow/pipeline dependents and require an intentional semver bump or override before importing a breaking revision.
- **Boundary note:** This is a shared model and pack-wire migration. Runtime runs continue to use their frozen module snapshot; compatibility checks govern publication and import, never a run already in flight.

---

## P2 — extend reach and clarify cross-process contracts

### 8.4 Decouple UI event publication from the engine — shipped 2026-08-22
- **Delivered:** `runinator-broker-core::UiEventPublisher` owns best-effort broker fan-out publication for `UiEvent`s. The engine and web service share it, while `runinator-ws-core::EventBus` now owns only its per-replica WebSocket broadcast bridge.
- **Signals:** `EmbeddedEngineSignals` separates VM-work and agent-directive latency nudges from publication. The web-service composition root creates and wires them only when embedding an engine; the standalone engine passes no signals and remains correct through durable polling.
- **Boundary cleanup:** `runinator-ws-core` no longer depends on `runinator-engine`. Replica-directive persistence likewise returns before its HTTP transport layer emits UI hints or optional local nudges.
- **Verification:** broker-core fan-out, retained-signal, WS-core bridge, engine, and web-service test suites cover the split.

### ~~8.5 Separate provider metadata from provider executors~~ — declined 2026-08-22
- **Owning crates:** `runinator-provider-catalog`, `runinator-pack`, `runinator-lsp`, `runinator-ctl`, `runinator-worker`, `runinator-desktop-agent`.
- **Decision:** not pursuing. The catalog continues to derive metadata from the executable provider registry.

### 5.3 Inbound webhook *triggers* (start a run)
- **Owning crates:** `runinator-ws` (`handlers/webhook.rs`, trigger materialization), `runinator-models` (triggers).
- **Verified 2026-08-04:** still open. `WorkflowTriggerKind` remains exactly three variants — `Cron`, `Manual`, `Chained` (`runinator-models/src/workflows.rs:196-229`). `handlers/webhook.rs` only *wakes/signals an already-parked run*; there is no way to **start** one from an inbound event.
- **Approach:** Add a `trigger webhook "..."` header declaration that mints a signed inbound URL to start a new run, with a payload-mapping expression into workflow inputs. Reuse the existing pack-managed-trigger materialization path (`metadata.managed_by = "rexrap"`).
- **Boundary note:** a new trigger kind is a shared-contract change — thread through `runinator-models` triggers, ctl REXRAP compile, mappers, and the command-center trigger catalog.
- **Ranking note:** the highest-reach item for *new* work. The shipped per-workflow concurrency policy (**6.2**, Appendix B) makes it meaningfully safer — an unthrottled inbound webhook is precisely the source that makes such a policy mandatory.

### 6.5 Cross-run analytics
- **Owning crates:** `runinator-database` (aggregate queries), `runinator-ws`, `runinator-command-center`.
- **Verified 2026-08-04:** still open — there are **zero** stats/analytics routes in `runinator-models/src/api_routes.rs`. Per-run Gantt (5.5) and per-replica telemetry exist, but nothing aggregate.
- **Approach:** Success rate and p50/p95 duration by workflow, failure clustering by node/provider, flakiest-node ranking, queue-wait vs. execution time. Mostly a query layer over data already persisted on `workflow_node_runs` (`started_at` / `finished_at` / `attempt` / status) — no new writes. Surfaces "provider X times out 8% of the time".
- **Boundary note:** aggregate SQL belongs in `runinator-database`, not in handlers.

### 6.9 Shareable run forms
- **Owning crates:** `runinator-ws`, `runinator-command-center`.
- **Problem:** The `input` node kind exists, but starting a run requires an authenticated command-center user who understands workflows.
- **Approach:** A signed, scoped "run this workflow" URL that renders the workflow's `input_schema` as a form for non-authors. Opens the platform beyond its authors.
- **Boundary note:** a public-ish surface — reuse the existing capability/resource-grant model (`docs/permissions.md`) rather than adding a bypass path.

### 9.4 Durable outbound event subscriptions
- **Owning crates:** `runinator-models`, `runinator-store`/`runinator-database`, `runinator-engine`, `runinator-ws-runtime`, `runinator-command-center`.
- **Problem:** Run and automation events are retained and the command center receives them over an internal fan-out channel, but external systems have no durable subscription surface. Integrators must poll resources or build provider-specific side effects into every workflow.
- **Approach:** Let an org create a scoped subscription selecting run, approval, artifact, and audit milestones; send signed CloudEvents-shaped payloads to an HTTPS endpoint through a durable delivery record with retry, backoff, observability, and dead-letter handling. Support selectors, payload projections, secret-backed signing keys, and a test delivery.
- **Boundary note:** This is deliberately outbound and distinct from **5.3**'s inbound webhook trigger. Reuse delivery semantics, but do not expose the broker's internal `events` channel as a public API or let an unscoped subscription bypass resource grants/redaction.

### 9.5 Dead-letter remediation
- **Owning crates:** `runinator-store`/`runinator-database`, `runinator-engine`, `runinator-ws-runtime`, `runinator-command-center`, `runinator-ctl`.
- **Problem:** Dead letters are persisted and visible to admins, but the store/API only lists them. An operator must manually reconstruct a failed delivery, which loses correlation and invites an unsafe raw republish.
- **Approach:** Add typed inspection plus retry, discard, and narrowly-scoped repair operations. Retry only recognized, version-compatible envelopes after validating their original target, expiry, and authorization; record a remediation audit event linking the new attempt to its dead letter. The UI should show why an entry cannot be replayed and never offer a generic "publish this JSON" button.
- **Boundary note:** Keep parsing and replay policy in the engine, one adapter per message family. Add a dedicated capability such as `deadletters:manage`; a platform-wide reader must not automatically gain the power to reissue work.

### 9.6 Editor-first workflow tests
- **Owning crates:** `runinator-workflows`, `runinator-rexrap`, `runinator-ctl`, `runinator-command-center`.
- **Problem:** The simulation testkit already runs offline and is soundly side-effect-free, but suites are JSON bodies embedded in `tests { ... }` and are mainly exercised from `runinatorctl workflows test`. That makes fixtures and branch expectations harder to discover, review, and maintain than workflow code.
- **Approach:** Add a readable REXRAP test DSL and an editor panel for cases, input/config fixtures, mocked action/park outcomes, branch/output expectations, failures, and coverage-by-node. Let CI request JUnit/JSON output and let pack policy require a green suite before import; retain the existing JSON syntax as a compatibility input.
- **Boundary note:** Tests must remain atop `SimulationEnv` and may never publish provider effects, acquire credentials, or reach a live worker. Unsupported concurrency constructs should remain explicit failures until the simulator can model them faithfully.

### 11.1 Named outputs and lifecycle disposition
- **Owning crates:** `runinator-models`, `runinator-blob-core`/`runinator-blob`, `runinator-engine`, `runinator-rexrap-*`, `runinator-command-center`, `runinator-archiver`.
- **Problem:** Artifacts are durable once recorded, but an author cannot declare the role or lifecycle of an output. Downstream consumers must discover opaque artifact IDs, while retention is a service-wide concern rather than part of the published workflow contract. Failed attempts and successful runs also need different retention behavior without provider-specific cleanup code.
- **Approach:** Let a workflow publish a small set of typed, named outputs backed by immutable artifact identities, with disposition policies such as retain for a duration, retain on failure, expire after successful handoff, or promote to a stable alias. Resolve aliases to immutable versions so a consumer never observes bytes changing in place. Record producer run, node, checksum, media type, schema, and disposition decision as provenance; expose the names through subflow outputs and the command center.
- **Boundary note:** This borrows the useful part of batch data disposition without introducing devices, record formats, or a mainframe dataset catalog. The engine owns metadata and lifecycle transitions; bytes remain in the object store, and providers never delete shared objects directly. Recoverable staged uploads and reconciliation are prerequisites: user-authored retention policy cannot safely build on an upload lifecycle that can orphan bytes or metadata.
- **Acceptance shape:** A downstream workflow can bind `outputs.report` without copying an object ID; success/failure/cancel paths apply deterministic, audited disposition; replay cannot silently retarget a stable alias; archives either preserve referenced bytes or materialize an explicit tombstone.

### 11.2 Structured execution outcomes
- **Owning crates:** `runinator-models`, `runinator-comm`, `runinator-workflows`, `runinator-runtime`, `runinator-engine`, `runinator-worker`, provider crates, `runinator-rexrap-*`.
- **Problem:** The VM correctly distinguishes success, failure, rejection, timeout, and cancellation, but provider-specific failure details remain largely unstructured. Authors cannot portably route on an external process exit code, termination signal, retry hint, or stable provider reason without parsing messages or designing a custom output convention for every action.
- **Approach:** Add a shared `ExecutionOutcome` envelope containing the existing terminal class plus optional stable reason code, process exit code or signal, retryability hint, provider details, and a redacted human diagnostic. Preserve the terminal class as the engine's settlement authority; additional fields explain the outcome and support typed REXRAP route predicates such as a declared reason-code set or exit-code range. Provider catalogs declare which outcome details an action may emit so the editor and semantic analyzer can validate routes.
- **Boundary note:** Do not import JCL condition-code conventions or collapse transport/runtime failures into an integer. The envelope crosses every effect-result transport and must round-trip through all broker backends and database mappers. Retry remains an engine policy evaluated from the frozen action definition and trusted classification, never an unchecked provider request to retry forever.
- **Acceptance shape:** Shell and foreign-code actions preserve exit status without turning stderr into an API; HTTP/database providers can expose stable domain reasons; secrets are redacted before persistence; old providers that return only a terminal class remain wire-compatible through optional fields.

### 11.4 Durable workflow state and mailboxes
- **Owning crates:** `runinator-models`, `runinator-store`/`runinator-database`, `runinator-workflows`, `runinator-runtime`, `runinator-engine`, `runinator-rexrap-*`, `runinator-ws-runtime`, `runinator-command-center`.
- **Problem:** Signals resume a known parked continuation, emitted events describe milestones, artifacts hold immutable bytes, and broker queues transport internal commands. None is an author-facing durable coordination resource for state shared across runs or for ordered work that an independent consumer can claim and acknowledge. Workflows currently approximate these patterns through external databases, provider-specific queues, or polling conventions with inconsistent recovery and authorization.
- **Approach:** Add two typed, organization-scoped resources. A **state collection** stores named records for repeated read/update/delete with schema validation, compare-and-swap revision, optional TTL, and an audited lifecycle. A **mailbox** appends immutable messages and supports partition-key ordering, deduplication keys, bounded claim leases, explicit ack/nack, retry delay, retention, and dead-letter disposition. REXRAP declarations bind a workflow to existing resources and lower operations to engine-owned infrastructure effects; optional mailbox triggers may start a workflow through the ordinary durable trigger/admission path.
- **Boundary note:** These are control-plane resources, not public broker topics and not wrappers around backend-specific queue APIs. Store traits own their portable contracts, SQL backends own persistence and claim transactions, and the engine owns authorization, leasing, trigger admission, and settlement. State sharing is deny-by-default and explicitly scoped; arbitrary global names are not available. Mailbox delivery is at-least-once: an ack may follow an external side effect, so consumers still need `@idempotent` keys or upstream idempotency rather than an exactly-once claim.
- **Acceptance shape:** A process restart cannot lose an acknowledged state revision or an unacknowledged message; an expired claimant cannot ack over a newer lease; FIFO is defined and tested within one partition rather than promised globally; duplicate publishes with the same scoped key create one logical message; poison messages reach a visible remediable dead-letter state; quotas and retention prevent either resource from growing without bound.

---

## P3 — AI, lifecycle, and dependency cleanup

### 8.6 Split the `runinator-utilities` catch-all — shipped 2026-08-22
- **Delivered:** all direct consumers now depend only on their required capability: `runinator-observability` owns logging, OpenTelemetry, and host/GPU telemetry; `runinator-secrets` owns authenticated encryption, expiry envelopes, and atomic secret files; `runinator-platform` owns application paths, process lifecycle, liveness, shell, and FFI helpers; `runinator-pack-wire` owns the compiled-pack ZIP wire format; and `runinator-data-export` owns CSV/XLSX table output.
- **Boundary:** pack compilation remains in `runinator-pack`; only its compiled-artifact transport format belongs in `runinator-pack-wire`. `runinator-platform` can compose observability during process startup, but the observability crate has no reverse dependency on application paths or process lifecycle.
- **Result:** the retired `runinator-utilities` package has no compatibility facade, so its old aggregate dependency surface cannot be accidentally pulled back into a consumer.

### 5.6 AI cost & token accounting — shipped 2026-09-16
- **Delivered in 0.37.761:** Claude Code and Codex normalize terminal token usage into the additive effect-result contract without altering workflow output. The worker attaches usage exactly once to terminal settlement, including failed attempts, while sessions without machine-readable usage remain unaccounted.
- **Durability:** `workflow_ai_usage` records every retained attempt across SQLite, PostgreSQL, and MariaDB, deduplicates broker redelivery by terminal event, attributes the pinned VM node, and participates in run deletion and archival before its parent effect.
- **Pricing:** exact provider charges are authoritative. Otherwise the platform rate card matches provider/model and then provider wildcard prices, calculates in integer micro-USD, persists the source and amount immutably, and leaves unmatched usage explicitly unpriced.
- **Surface:** authorized run and workflow reports expose attempt records and run/node/provider/model rollups. Run detail, workflow overview, and Resources & Billing render priced and unpriced usage and provide a purpose-built platform AI pricing editor.

### 5.2 AI-assisted REXRAP authoring in the command center
- **Owning crates:** `runinator-command-center`, `runinator-provider-ai`.
- **Problem:** Authoring REXRAP/graphs is manual; new users face a blank canvas.
- **Approach:** Natural-language → REXRAP draft, generated against the live backend-driven node/edge/trigger **catalog metadata**. "Add a Slack notify after the approval fails" edits the draft graph in place. The catalog gives the model a constrained, validated tool surface so it emits well-formed graphs rather than free text. Draft stays the source of truth.
- **Unblocked:** the shipped `POST /workflows/simulate` (5.1) gives generated drafts a validation loop, which is what makes this tractable now.

### 5.7 Pack environments + promotion
- **Owning crates:** `runinator-ctl`, `runinator-ws` (packs), settings store.
- **Problem:** `semver.rs` exists but there is no dev→staging→prod lifecycle; a pack imports with one fixed set of config/secret bindings.
- **Approach:** Environment-scoped pack deployment with a diff/promote flow (`runinatorctl workflows promote <pack> staging→prod`) and per-environment config/secret binding, so the same compiled pack runs against different settings-store values per environment.
- **Unblocked** by 6.3 (shipped 2026-08-05) — `workflow_revisions` is the thing a promotion diffs against and rolls back to.

### 9.7 Pack provenance and signing
- **Owning crates:** `runinator-pack`, `runinator-pack-wire`, `runinator-ctl`, `runinator-ws-authoring`, `runinator-store`/`runinator-database`, `runinator-command-center`.
- **Problem:** Function archives are deterministic and content-addressed, but a compiled workflow pack has no recorded signer, trust policy, software bill of materials, or verification result. A digest proves byte identity, not who authorized those bytes for an organization.
- **Approach:** Add a signed pack manifest containing pack/workflow digests, function-package pins, provider requirements, and optional SBOM/provenance material. Manage trusted organization keys, verify signatures at import, persist the verification result with the created revisions, and expose provenance/diff data in the command center. Start with a single well-supported asymmetric signing scheme and explicit unsigned-pack policy rather than a generic plugin system.
- **Boundary note:** Signing and manifest verification belong at the pack-wire boundary shared by writers and the web-service reader. The web service verifies; it must not compile source or silently trust a client-supplied verification flag.

### 9.8 End-to-end trace propagation
- **Owning crates:** `runinator-observability`, `runinator-comm`, `runinator-engine`, `runinator-worker`, `runinator-waker`, `runinator-ws`, `runinator-command-center`.
- **Problem:** The effect command already carries a W3C trace-context map and workers re-parent their work to it, but engine-created effects initialize that carrier empty. This breaks the useful trace from an HTTP request through engine dispatch, broker delivery, worker/provider execution, result settlement, and timed wakes.
- **Approach:** Capture the active trace context when creating an effect, preserve it across retry/result/wake paths, and re-parent consumer spans in the engine and waker. Persist a safe trace identifier on run/effect records and let the command center link to a configured trace explorer. Add process-level tests spanning engine → broker → worker and engine → wake → ingress.
- **Boundary note:** Keep the carrier to standard trace propagation fields and treat it as observability metadata, never a place for credentials, arbitrary baggage, or tenant data. Every broker backend must round-trip it unchanged.

### 11.3 Single-resource atomic action batches
- **Owning crates:** `packages/builtin/db`, `runinator-provider-catalog`, `runinator-worker`, `runinator-models`, `runinator-rexrap-*`.
- **Problem:** Saga compensation is the correct default across remote systems, but several calls against one transactional resource sometimes need all-or-nothing behavior. Expressing those calls as separate workflow effects creates externally visible intermediate states and cannot be repaired by making the surrounding continuation commit transactionally.
- **Approach:** Introduce an opt-in provider capability for an atomic batch executed as one worker effect. Start with the database provider: a batch contains parameterized operations and local data dependencies, and the provider owns begin, commit, rollback, isolation selection from an administrator-approved set, timeout, and result assembly. REXRAP may add `atomic using <binding> { ... }` sugar only after the provider contract exists; lowering must produce one effect rather than several parked continuations.
- **Boundary note:** This is deliberately not a distributed transaction manager. A batch may name one provider instance and cannot contain waits, approvals, subflows, parallel branches, arbitrary provider calls, or code whose effects escape that resource. Providers advertise support and exact limits through catalog metadata; the compiler rejects unsupported blocks instead of degrading them into a saga.
- **Acceptance shape:** A crash before commit leaves no partial resource update; a committed result uses the ordinary durable effect-settlement path; retry and idempotency behavior are explicit; cancellation is best-effort while executing but rollback is attempted before the provider reports cancellation.

---

## P4 — when scale or customer data makes them urgent

### 6.6 Workload classes, priority, and fairness
- **Owning crates:** `runinator-models`, `runinator-store`/`runinator-database`, `runinator-engine`, `runinator-worker`, `runinator-command-center`.
- **Problem:** One `map` fan-out of 5,000 items can starve an interactive run behind it on a shared consumer group. A raw per-action priority would replace that accident with a different one: noisy tenants could label everything urgent, low-priority work could starve forever, and broker-specific priority support would make behavior vary by deployment.
- **Approach:** Define a small administrator-controlled set of workload classes such as interactive, standard, batch, and background. Each class supplies a bounded share, admission limit, and optional worker-label requirements. The engine selects durable, unpublished effect dispatches with weighted fairness across organization and class, including age-based promotion; the broker transports work only after admission. Per-workflow policy selects from classes allowed by the organization rather than assigning an arbitrary numeric priority.
- **Boundary note:** Keep scheduling before publication so Kafka, RabbitMQ, TCP, HTTP, and the in-memory broker do not need equivalent priority semantics. Once admitted, an effect retains ordinary delivery, lease, retry, timeout, and settlement behavior. Organization quota is a hard ceiling; workload class changes ordering and reserved capacity, not entitlement. Use **6.5** analytics to validate weights and expose queue age, admission delay, and starvation counters before enabling custom policies.
- **Acceptance shape:** Interactive work remains bounded-latency during a large batch; every continuously queued class makes measurable progress; one organization cannot consume another's reserved share; failover reconstructs the same admission state from durable dispatch rows rather than broker ordering.

### 6.7 Retention & redaction policy
- **Owning crates:** `runinator-archiver`, `runinator-database`, `runinator-models`.
- **Problem:** `runinator-archiver` ages data out, but run parameters, outputs, and logs are stored raw. There is no field-level redaction and no per-org retention policy.
- **Approach:** Declarable sensitive fields redacted at persist time, plus per-org retention windows honored by the archiver. Becomes urgent the moment customer data lands in a run.

---

## P2 — loop / iteration semantics

Filed 2026-08-12 from a survey of the `loop` node across the runtime, type, language, and editor
layers and completed 2026-08-13. The notes below retain the original problem statements alongside
the shipped behavior.

### 7.1 Loop result accumulation — shipped 2026-08-13
- **Shipped:** loop frames snapshot resolved items and accumulate one body result per lap;
  `LoopOutput.results` exposes the ordered array and a bound `node r <- for …` collects it.
- **Owning crates:** `runinator-models`, `runinator-runtime`, `runinator-workflows`, `runinator-rexrap-codegen`.
- **Problem:** a `for` loop cannot collect per-iteration results. `MapOutput` carries
  `outputs: Vec<Value>` (`runinator-models/src/workflow_outputs.rs`); `LoopOutput` carries only
  `last`. A bound loop (`node r <- for …`) does not collect either — `control_value_expr`
  (`runinator-rexrap-codegen/src/lower/mod.rs`) returns `path_expr(["prev"])` for everything but
  `parallel`, so the synthetic collector node just re-emits the last body node's output.
- **Approach:** a `results: Vec<Value>` accumulator on `LoopFrame`, exposed as
  `steps.<loop>.output.results` typed `T[]`, with `node r <- for …` binding it.
- **Boundary note:** this is also the change that justifies moving the resolved item list into the
  frame the way `MapFrame` does. The frame deliberately does *not* hold `items` today, because it is
  rewritten every lap and parking a large array in `workflow_runs.state` per write buys nothing
  while items are re-resolved per drive anyway. An accumulator makes the frame item-resident, at
  which point resolving once on entry becomes the cheaper option too.

### 7.2 Round-trippable loop variable names — shipped 2026-08-13
- **Shipped:** loop and map binding names are preserved in `metadata.rexrap.control_vars` and restored
  by decompile, including nested shadowing.
- **Owning crates:** `runinator-rexrap-codegen`.
- **Problem:** `emit_loop` calls `self.fresh_var()` (`decompile/mod.rs`), which always yields
  `item`/`item2`/`item3`. The author's identifier only ever existed as a lowering scope key
  (`lower/blocks.rs`), so any graph-editor save — which regenerates the REXRAP pane via decompile —
  rewrites `for ticket in …` to `for item in …`. This is the single largest legibility loss in the
  loop surface: after one canvas round trip, `packs/sdlc/rexrap/sdlc-deploy.rrx` reads
  `for item in tickets.issues { … item.key … }`.
- **Approach:** record the name in the existing `metadata.rexrap` sidecar, exactly as `control_ids` and
  `type_hints` already are (written in `lower/mod.rs`, read back via `MetadataReader`,
  `decompile/metadata.rs`), and prefer it over `fresh_var()`. Same fix applies to `emit_map`.

### 7.3 REXRAP surface for loop position — shipped 2026-08-13
- **Shipped:** `for ticket, i in …` binds the zero-based runtime index; it formats, type-checks,
  lowers to `LoopOutput.index`, and round-trips through graph metadata.
- **Owning crates:** `runinator-rexrap-syntax`, `runinator-rexrap-sema`, `runinator-rexrap-codegen`.
- **Problem:** the loop variable binds only to `["item"]`. `index`, `count`, `has_next`, and `last`
  are emitted by the runtime and — since the type-contract fix — now type-check, but they have no
  surface syntax: a ref to them decompiles to a raw node id (`decompile/expr.rs` falls through to
  `self.dotted(node_id, output)`), and the id is generated (`"for_loop"`), so it is not nameable.
- **Approach:** an index binding (`for ticket, i in …`, grammar `for_stmt` in `rexrap.pest`) and/or a
  position accessor.

### 7.4 Loop-aware reference picker in the command center — shipped 2026-08-13
- **Shipped:** reverse-adjacency filtering offers upstream outputs only, loop-local fields are
  confined to the body region, output shapes come from the backend catalog, `interrupt` is a root,
  and sample contexts retain each node's output history.
- **Owning crates:** `runinator-command-center`.
- **Problem:** `src/core/utils/workflow-references.ts` iterates the node *array* and skips anything
  that is not `kind === "action"`, so `loop`, `map`, `transform`, `parallel`, `join`, `subflow`,
  `input`, and `collect` outputs are never offered and the loop item is unreachable in the graph
  editor. It also does no graph walk — the only positional rule is `node.id !== currentNodeId`, so
  *downstream* nodes are offered as if their output were available. No reverse adjacency exists
  anywhere in `src/`; the Tarjan SCC pass in `src/core/workflow/index.ts` is the only cycle-aware
  code and it feeds layout only.
- **Approach:** derive loop-body scope with the `interrupt-regions.ts` walk pattern (`nodeTargets`
  plus the `nodes.has(id)` cycle guard, already back-edge safe), build reverse adjacency for
  upstream-only filtering, and source non-action output types from the backend catalog.
- **Boundary note:** `runinator-rexrap-ide/src/completion.rs` already does correct loop-scope
  element-type inference for the *text* editor, including the shadowing rule. The canvas should
  reach parity with it, not reimplement it.
- **Also here:** `interrupt` is missing from `STATIC_ROOTS` despite being a real lowered root;
  `buildSampleContext` overwrites `steps[node_id]` per node run, so a loop body's "resolved against
  last run" preview only ever shows the final pass.

### 7.5 Loop edge slots and stale `parameters.target` cleanup — shipped 2026-08-13
- **Shipped:** the catalog names `transitions.next` as “Loop body” and `on_success` as “Loop exit”;
  layout, validation, and fixtures no longer read or emit `loop.parameters.target`.
- **Owning crates:** `runinator-workflows`, `runinator-command-center`.
- **Problem:** `loop` declares no `edge_slots` (`node_kinds/control_flow/loop.rs`), unlike `map`. The
  body edge therefore renders as "Next" and the exit as "Success" (`transitionLabel`,
  `src/core/workflow/index.ts`), and nothing marks the body region on the canvas. Three frontend
  sites still read a `parameters.target` that `loop` never emits — layout and validation in
  `src/core/workflow/index.ts`, plus `__tests__/catalog-fixtures.ts`, which means the frontend tests
  validate loop behavior against a shape production never produces.

### 7.6 Editor/compiler parity for loop-variable typing — shipped 2026-08-13
- **Shipped:** completion shows local types and uses union element inference, `for x: T in …`
  provides an explicit fallback, strict action results are closed, strictness controls iterable
  diagnostics, nested blocks retain `prev`, and completion includes a map snippet.
- **Owning crates:** `runinator-rexrap-ide`, `runinator-rexrap-syntax`, `runinator-rexrap-sema`.
- **Problem:** three parity gaps. (a) completion offers the loop var with `detail: "local"` and no
  type at all (`completion.rs`), so `tic<tab>` inside a loop offers `ticket` labelled only "local".
  (b) completion's loop inference uses `element_type()` without the `union_element_type()` fallback
  that sema's `check_iterable` and `higher_order_item_type` both use, so the editor is strictly
  weaker than the compiler on unions. (c) `ForStmt.var` is a bare `String` (`ast/statements.rs`) —
  there is no `for x: T in …` annotation, so when inference degrades to `Any` the only remedy is
  retyping the *source* node.
- **Related:** action `results_type()` builds an **open** struct (`runinator-models/src/providers.rs`),
  so a typo'd field types as `Any`, the loop over it never errors, and the whole body loses
  checking. `TypePolicy::Strict` (`runinator-rexrap-sema/src/options.rs`) gates action config, subflow,
  and array-literal homogeneity checks, but is **not** consulted in `check_iterable`.

### 7.7 Unify the two iteration bounds — shipped 2026-08-13
- **Shipped:** `WorkflowNode::iteration_limit` is the shared runtime contract over the two legacy
  wire locations; both reducer paths use it, and generic reentry visits are now cursor-scoped.
- **Owning crates:** `runinator-runtime`, `runinator-models`.
- **Problem:** `max_iterations` (loop-only, cursor-scoped) and `reentry.max_visits`
  (`runinator-models/src/workflows/nodes.rs`; generic, counted **run-wide** and including
  failed/canceled runs, exits via `on_exhausted`) are unrelated mechanisms for the same concern.
  `while`/`until` lower to the second, `for` to the first, so the two loop forms cannot be reasoned
  about uniformly.

### 7.8 Loops are excluded from dry-run simulation — shipped 2026-08-13
- **Shipped:** the dry-run walker models cached loop items, lap position, `last`, accumulated
  results, iteration caps, body routing, and exhaustion routing.
- **Owning crates:** `runinator-workflows`.
- **Problem:** `GraphRole::STEP.reentrant().not_simulatable()` (`node_kinds/control_flow/loop.rs`);
  `simulate.rs` reports loop/parallel/join/map/race/try/subflow as unsupported. A workflow whose
  interesting behavior is inside a loop cannot be dry-run at all, which blunts **5.1**.

### Smaller loop-adjacent defects (fold into 7.x as convenient)
- **Fixed 2026-08-13:** `while c limit none` is grammatically legal (`for_limit` in `rexrap.pest` accepts `"none"`) but
  `parse_while` does `first_inner(inner)?` and the inline `"none"` literal produces no child pair,
  so it fails with the opaque `RexRapError::lower("expected child node")`. The `for` path is fine
  because `limit_none` is a named atomic rule.
- `while`/`until` bind no iteration variable and expose no state.
- **Fixed 2026-08-13:** `prev` resets to `Any` at every block boundary (`runinator-rexrap-sema/src/sema/types.rs`), so
  `for x in prev.items` inside a nested block is untyped. `runinator-rexrap-ide/src/lib_tests.rs` has a
  test (`prev_has_no_fields_after_control_flow`) that *asserts* this gap.
- **Fixed 2026-08-13:** There is no `map` snippet in the completion `CONSTRUCTS` list, though `for`/`while`/`if`/`match`/
  `toggle`/`split`/`parallel`/`try` all have one.
- **Fixed 2026-08-13:** `TryOp` reads its body output through `latest_succeeded_output_excluding`
  (`runinator-runtime/src/orchestration/control_flow.rs`), a run-wide reverse scan with the same
  fan-out defect the loop path was fixed for: a `try` region inside a `parallel` can pick up a
  sibling branch's output. Left alone in the loop pass to avoid altering `try` semantics
  unannounced; the loop path now uses a cursor-scoped lookup and `try` is the last caller.

---

## Continuous quality track (run in parallel, low risk)

These are unbounded-effort quality work rather than discrete features. None blocks anything; each can absorb spare capacity.

### 1.2 Accessibility pass
- **Verified 2026-08-04:** ~46 ARIA attributes across 62 components (up from 29, still thin). Remaining: `aria-label`/`title` on icon buttons, focus trapping in modals (`WorkflowStepEditorModal.vue`), text fallback for color-only status badges, semantic heading hierarchy.

### 2.2 Frontend test gaps
- **Verified 2026-08-04:** **0 test files across 21 components** in `runinator-command-center/src/ui/components/workflow/` (canvas, node, step editor — the most complex, highest-LOC components). Core utilities and Pinia adapters remain well covered; presentation components are not.

### 2.3 / 3.3 Panic hardening — narrowed
- **Shipped 2026-08-30:** `runinator-rexrap/src/parser.rs` remains **clean (0 `expect(` calls)**, and the production cluster in `runinator-ws/src/openapi/mod.rs` now uses defensive object normalization and fallible serialization. A malformed generated fragment no longer panics the web service while serving documentation.

### 2.1 Remaining backend test gaps
- **Further closed 2026-08-30:** the local-stack `wake_ingress_drive_smoke` test starts the broker,
  web service/embedded engine, and waker, then proves a `wait` is armed, relayed over
  `wake → ingress`, and driven to a successful run. Prometheus now alerts when the 5th-percentile
  `wake_lead_ms` falls below -30 seconds for two minutes, catching a sustained population of late
  wakes rather than relying only on the dashboard panel.
- **Verified 2026-08-22, partially closed:** `runinator-waker` now has eight tests (including the
  head-of-line `due_wake_is_not_blocked_by_a_not_yet_due_wake` regression and a broker-only
  process test) and metrics (`runinator_waker_wakes_received/driven/requeued_total`,
  `runinator_waker_drive_failures_total`, `runinator_waker_broker_heartbeats_total`,
  `runinator_waker_broker_heartbeat_failures_total`, `runinator_waker_wake_lead_ms`).
  `runinator-supervisor` has one test file. Still at zero: `runinator-bootstrap` and
  `packages/builtin/aws`.
- **Residual:** `runinator-bootstrap` still has no dedicated test files. AWS actions now live in
  `packages/builtin/aws` with Python pagination/export contract tests. The timer path has both
  a process-boundary regression test and a late-wake alert.

---

## Appendix A — Worker / job authoring pitfalls (reference, not a work queue)

These are footguns when creating new providers and workflow jobs, grounded in `runinator-worker/src/executor.rs` and `worker.rs`. They are **standing authoring guidance**, not scheduled work — they belong in a provider-authoring checklist so new jobs inherit the right defaults. (Formerly Tier 4. **6.4** has since converted the A.1/A.7 pair from pure convention into a platform guarantee for actions that declare `.idempotent(key: ...)` — the notes below still apply verbatim to actions that do not, and to the crash window no reservation can close.)

### A.1 Make every provider action idempotent (the big one)
- The executor lease (`claim_workflow_node_run_executor`) prevents *concurrent* duplicate execution, but it **fail-opens on a transport error** and only protects while held. A worker that crashes *after* a side effect but *before* `broker.ack` will redeliver and re-execute. Any action with external side effects (charges, posts, writes) must dedupe on its own key — `workflow_node_run_id` is available in the request and is a natural idempotency key. **Since 6.4**, a node can instead declare `.idempotent(key: <expr>)` and the platform reserves the key and replays a recorded success; the resolved key also arrives as `ProviderExecutionRequest.idempotency_key`, so a provider with native idempotency should forward it upstream rather than hand-rolling dedupe.

### A.2 A timeout stops *waiting*, not the work
- Provider code runs in `spawn_blocking` (`executor.rs:69`). On timeout the `CancellationToken` is cancelled, but a provider that never polls the token (or has no internal client timeout) keeps running on a blocking thread after the node is already marked `TimedOut`. Consequences: (a) Tokio blocking-pool thread leak (default 512 — exhaust it and the worker wedges), and (b) a "timed out" job still mutating the outside world. **Rule for new providers:** honor the cancellation token in any loop, and set an explicit client timeout ≤ `request.timeout_secs`.

### A.3 Don't model "wait for X" as a long-running task
- Each in-flight action pins one blocking thread *and* one concurrency permit for its whole duration. A task that sleeps/polls for an hour burns both the entire time. Use the `wait` / `gate` / `signal` node kinds, which park in the reducer with zero worker footprint. Tasks should be short, active work.

### A.4 Tune `max_concurrent_actions` per workload
- It is a single per-worker semaphore across *all* action types. One memory-heavy job × high concurrency can OOM the pod and starve light jobs queued behind it. For heterogeneous workloads, run separate worker deployments tuned per workload rather than one large pool.

### A.5 Consumer-group default differs by backend (horizontal-scaling gotcha)
- `broker_consumer_id` defaults to the shared group `runinator-workers` on **kafka**, but to a fresh per-worker `worker_id` UUID on **rabbitmq/http/tcp/in-memory** (`config.rs:90`). Whether N workers *compete* for actions or each receives *every* action depends on the backend's consumer-id→group mapping. **When scaling workers on a non-kafka backend, set `broker_consumer_id` explicitly to the same value across the fleet** so they compete instead of double-executing. Verify on the chosen backend before scaling past one worker.

### A.6 Secret resolution is on the job's critical path
- `resolve_secret_refs` runs per delivery. If the settings store is unavailable, the job publishes `Failed` and acks — it does *not* retry at the broker level. Jobs touching `secret://` refs should carry a node-level `retry` policy so a transient secret-store blip recovers. (**6.8** warns before the credential dies; this handles the store being briefly unreachable.)

### A.7 Result-publish failures redeliver the whole action
- If a job succeeds but `publish_status`/`flush` fails, the delivery is nacked and the entire action re-runs — looping back to A.1. **6.4 closes this for declared keys**: the result is recorded against the key *before* the publish, so the redelivery replays it instead of re-executing. Actions with no declared key still re-run, and A.1 remains the mitigation there.

---

## Appendix B — Retired (implemented)

Kept as a record of what the roadmap no longer covers. Item IDs stay stable, so a retired number is never reused.

### 7.10 Race inside a loop body — shipped 2026-08-13
- **Shipped:** every race visit now owns a fresh node run, and `race_winner_since` counts only
  contender runs created after that visit began. A previous lap's successful branch can no longer
  settle a later lap, including under the `all` policy.
- **Stragglers:** a winner retires its losing cursors. A delayed ready row remains addressed to the
  retired cursor and is discarded; cursor resolution no longer falls back by node id and binds that
  stale row to a same-named contender from the next lap.
- **Tests:** workflow predicate tests pin the per-visit history boundary. Reducer tests cover three
  repeated `first_success` laps, repeated `all` laps, and a first-lap loser arriving after the second
  lap has fanned out.

### 7.9 Fan-out inside a loop body — shipped 2026-08-13
- **Shipped:** a `parallel` inside a loop body now runs correctly on every lap. This took three
  fixes, each independently necessary — reverting any one of them fails
  `a_parallel_inside_a_loop_body_keeps_the_loop_position`
  (`runinator-runtime/src/orchestration/control_flow_tests.rs`) with a different symptom.
  1. **Branch cursors inherit their parent's frames.** `RunCursor::forked_from` replaces
     `RunCursor::forked` on the fan-out path, and `WorkflowExecutionState::fork_cursor` now takes the
     parent cursor id. The fan-out happens *inside* whatever loop or try region the parent stood in,
     and the forking cursor retires immediately, so that is the only moment its position can be
     carried. `speculative_from` had always done this; the real fan-out path had not. Reverting it:
     the loop restarts at index 0 on every lap and never terminates.
  2. **`parallel` re-fans-out on a fresh visit.** It read `ctx.latest` unconditionally, so *any*
     prior run meant "already fanned out". Now filtered through `is_reentry_stale`, the same
     freshness test twelve parking kinds already apply. Reverting it: only the first lap fans out.
  3. **`join` counts only the lap it is joining.** `join_satisfied` gained a `since` bound — the
     join's own last settled run — because branches keep their previous lap's `Succeeded` runs, so
     an unbounded read fired the join the moment one branch of the new lap arrived and let every
     branch through unjoined. This needed `ensure_node_run_for_visit` as well: recycling one node
     run across laps pins the bound to a fixed id, so the previous lap leaks back in from the third
     lap onward. Reverting it: branches over-run (4 runs across 3 laps).
- **Was:** the combination wedged. Before the loop-frame redesign a `parallel` in a loop spun
  against the inline step limit and reported a `Blocked` run; `packs/sdlc/rexrap/sdlc-deploy.rrx` nests
  its inner `for` inside a `parallel` branch, so it is on exactly this path.

### 6.3 Workflow revision history + diff + rollback — shipped 2026-08-05
- **Shipped:** a `workflow_revisions` table (all three dialects) holding an immutable capture of every accepted definition — definition + input schema + name + version, plus `source` (`ui`/`pack`/`api`/`duplicate`/`rollback`), actor, and an optional note. Three `DefinitionStore` operations back it (`insert_workflow_revision`, `fetch_workflow_revisions`, `fetch_workflow_revision`); the store assigns the per-workflow sequence number rather than the caller, under a unique `(workflow_id, revision)` index. Surfaced as `GET /workflows/{id}/revisions`, `GET /workflows/{id}/revisions/{n}`, and `POST /workflows/{id}/revisions/{n}/restore`; as `runinatorctl workflows revisions|revision|rollback`; and as a Revision history panel in the command center's Workflow Settings dialog that diffs any two revisions through the existing `JsonDiff.vue`.
- **The single chokepoint:** `repository::upsert_workflow` already funnelled every production write (the ws handler serving both `POST /workflows` and `PATCH /workflows/{id}`, pack import, and ctl via the API), so recording happens there and catches all of them. It gained a `&RevisionAuthor` parameter — deliberately a plain struct in `runinator-models` rather than `AuthContext`, mirroring `record_audit`, so the engine still does not depend on the web service's auth extraction.
- **Rollback semantics:** restoring is a *forward write*. The old definition is re-validated against today's provider catalog and saved as a new revision, so a definition referencing an action that has since been removed fails loudly instead of persisting something unrunnable, and the rollback itself stays in the history. It restores the graph only — the current org and enabled flag are preserved, since re-tenanting or re-enabling a deliberately disabled workflow would be a surprise. Gated on the workflow's `Permission::Edit` resource grant, not a new capability.
- **Two writes deliberately excluded:** `normalize_persisted_workflow` bypasses recording because it fires on a *read* and only canonicalizes a stored definition — a lazy migration, not an authored change. `duplicate_workflow` records a revision, but as the new row's own revision 1, since the copy diverges from the original from that point.
- **Unchanged saves record nothing:** the store compares the incoming name/version/definition/input-schema against the head revision and returns `None` on a match, so a pack applied on a cron does not bury real edits under identical rows. Recording is best-effort like the audit trail — failing a legitimate save because its history could not be written would be the worse outcome.
- **Was:** `workflows` was one mutable row per workflow with no history at all. In-flight runs were already insulated by `workflow_runs.workflow_snapshot`, but there was no way to see what changed, who changed it, or get back — and since `runinatorctl workflows apply` overwrites definitions wholesale, a bad apply was unrecoverable.
- **Tests:** 4 in `runinator-database/src/sqlite_tests/revisions.rs` (sequence assignment, dedupe including the rename-with-unchanged-graph case, lookup by number, removal with the workflow), a parity block in `mysql_tests.rs` covering the head read-back that is most likely to differ off sqlite, and 6 in `runinator-ws/src/tests/revisions.rs` (recording, pack attribution, unchanged re-apply, rollback-writes-forward, owner/enabled preservation, missing revision). 5 frontend tests in `workflow-revisions.test.ts`. Workspace: 95 test binaries green; command center 247 tests, build and lint clean.
- **Residual:** History is unbounded: there is no per-workflow cap and `workflow_revisions` is deliberately **not** registered with the archiver, since aging out the rollback target would defeat the feature. `RevisionSource::Ui` vs `Api` is inferred from principal kind (user token vs service key), which is a proxy — a human with a user token and curl records as `ui`; the distinction that matters, pack versus hand edit, is stamped by the import path itself. `workflow_runs` still has no `workflow_revision_id`, so "which revision did this run execute" is answerable only by comparing against `workflow_snapshot`. The command center diffs the JSON definition; diffing the decompiled REXRAP through the existing `POST /rexrap/decompile` would read closer to how workflows are actually authored.

### 3.4 DB migration parity tests — shipped 2026-08-05
- **Shipped:** one shared lifecycle body (`runinator-database/src/dialect_parity.rs`) that all three backends run — workflow upsert by insert/id/name, revision sequencing and dedupe, trigger upsert, the scheduler claim and its lease, result-event replay, idempotency keys, the action-dispatch outbox, notifications, settings, catalog, and automation records. `sqlite_lifecycle` runs it unconditionally; `postgres_full_lifecycle` and `mariadb_full_lifecycle` run the identical body against a live engine when `RUNINATOR_TEST_POSTGRES_URL` / `RUNINATOR_TEST_MYSQL_URL` are set, each provisioning and dropping its own throwaway database. `runinator-database/tests/docker-compose.yml` brings both engines up on ports that collide with neither a local install nor `packages/builtin/db`'s compose. Separately, `migration_parity_tests.rs` asserts the three migration directories carry the same version set with no database at all, so a migration written for one dialect and forgotten for another fails in a plain `cargo test` rather than on someone's first deploy.
- **Found two real bugs, both invisible to the previous suite:** the mysql `archive_marks` migration indexed a `TEXT` column with no prefix length, which MariaDB rejects — so **every mysql migration from 2026-06-21 onward had never applied**, and any mysql deployment was pinned to a schema eleven migrations behind. And `runinator-database` had no postgres coverage whatsoever. The mysql suite existed but was written before the archive work and had evidently not been run against a live engine since.
- **Was:** `mysql_tests.rs` held its own copy of a lifecycle test with no postgres counterpart, so the two server-backed dialects were covered by one unrun file and nothing respectively. Adding a store operation meant a sqlite test and, at best, remembering to hand-copy assertions into the mysql file.
- **Residual:** neither suite runs in CI — `.github/workflows/` has only `release-builds.yml`, so the live-engine runs still depend on a developer bringing docker up. The parity body covers the operations the dialects actually branch on, not all ~200 `DatabaseImpl` methods; a dialect-specific bug in an uncovered method still escapes. And `migration_parity_tests.rs` compares version *sets*, not the schemas the migrations produce — three files sharing a version number but declaring different columns would pass.

### 6.1 Failure alerting + SLA — shipped 2026-08-04
- **Shipped:** `notification_policies` + `notification_deliveries`, engine emission at the terminal transition plus a scanner for the duration events, the `notify on failure|retry_exhausted|sla|parked -> slack|email|app "<target>"` REXRAP header (pack-managed like triggers), a `notifications:manage` capability with CRUD endpoints, and the command-center Alert policies panel. Delivery reuses the action outbox via a new optional `ActionCommand.notification_delivery_id`, so alerts go out through the normal provider path and the engine holds no vendor client.
- **Was:** the `notifications` table, model, UI view, and API all existed, but the only writer was the inbound `POST` — a 3am cron failure stayed silent until somebody opened the Runs view, and there was no SLA concept in the models at all.
- **Residual:** slack/email delivery needs a `secret://slack/bot_token` (or an overriding `with { ... }`) in the settings store; a missing credential surfaces as a failed delivery row rather than a failed run.

### 6.2 Per-workflow concurrency & misfire policy (absorbed 5.4) — shipped 2026-08-04
- **Shipped:** `concurrency <n> on_conflict skip|queue|cancel_previous|allow` (REXRAP header → `definition.metadata.concurrency`, so it versions with the workflow) and `trigger cron "..." catchup fire_once|fire_all|skip [grace <d>] [max <n>]` (→ the trigger's own `configuration.catchup`). Both are evaluated inside the claim transaction in `claim_due_workflow_trigger_firings`, which now returns a `TriggerFiringBatch` carrying the created runs, the runs a `cancel_previous` settled (the loop publishes their worker cancels), and per-policy declined counters. `queue` deliberately leaves the slot due instead of creating a run that parks — the schedule *is* the queue, which is the shape that avoids the 2026-07-13 wake flood. Firing rows gained an `outcome` column so a slot that produced no run is explainable after the fact.
- **5.4 shipped with it:** a `freeze_windows` table (workflow-, org-, or platform-scoped) excluded from the claim in SQL — frozen triggers keep their due slot, so catch-up decides what replays when the window lifts — plus `POST /workflow_triggers/{id}/backfill` (idempotent against already-fired slots via the same firing row, with a dry run and a hard cap), `runinatorctl freeze` / `runinatorctl triggers backfill`, and a command-center **Schedules** tab. Both surfaces are gated on the new `schedules:manage` capability.
- **Was:** `run_trigger_loop` unconditionally claimed and started a run for every due firing — no `singleton`, no `max_concurrent_runs`, no catch-up policy. The workaround was a `mutex` node *inside* the workflow, which **starts** the run and parks it: exactly the shape that produced the 2026-07-13 wake flood (thousands of parked creds-sync runs, a 9k-message wake queue, head-of-line blocking in the waker).
- **Residual:** concurrency is enforced per *workflow*, counted inside the claim transaction. Two triggers of the same workflow claimed concurrently on two replicas can each pass the count, so the cap is best-effort under that specific race; the firing row remains the exact gate against double-firing one slot. Pipeline cron triggers honor freeze windows but have no concurrency policy of their own — their member workflows do. On mysql, a locking read also locks rows scanned in subqueries, so the freeze-window `NOT EXISTS` can make a concurrent replica `SKIP LOCKED` past a trigger; the effect is a one-tick (1s) delay, never a lost slot.

### 1.4 Bulk actions, loading/empty states, error recovery — shipped 2026-08-04
- **Shipped (command center only; no backend change):** three separable pieces.
  - **Bulk actions.** `core/utils/bulk.ts` (`runBulk` + `describeBulkResult`) fans one operation over a selection with bounded concurrency and *collects* failures instead of propagating the first — the backend has no batch endpoints, so partial failure is the normal outcome, not an edge case. `ui/composables/useBulkSelection.ts` holds keyed selection (survives re-sort, prunes rows that leave the filtered list, shift-click ranges), rendered by `SelectCheckbox.vue` + `BulkActionBar.vue`. Wired into **Workflows** (enable / disable / delete) and **Runs** (cancel / replay). `DataTable.vue` and `RunTable.vue` both gained an opt-in `selectable` column and stay presentational — they report intent, the composable owns the state.
  - **Error recovery.** `Toast` gained an optional `action`; `ToastHost.vue` renders it as a button, and a toast carrying one no longer auto-dismisses (retracting the affordance mid-read). `runOperation` gained an opt-in `retryable` that attaches Retry to the error toast — opt-in, not automatic, because a retry re-sends the request: safe for reads and idempotent writes, wrong for a create that may have partially applied. Enabled on the ten list-refresh paths. A partially-failed bulk action reports through `setError` with a **"Retry N failed"** action that re-runs only the failed items.
  - **Loading/empty states.** `TableSkeleton.vue` replaces the centered spinner on a table's *first* load, holding the pane height and column rhythm so rows arrive in place instead of shifting the layout; a background refresh still dims the existing rows. Events/Gates/Resources moved from bare `"No records."` text (Events had **no** empty or loading state at all) to `EmptyState` with a search-aware title and a line explaining what would populate the table.
- **Was:** no multi-select anywhere; no bulk enable/disable/delete/rerun; errors surfaced as a toast that told you what broke and then expired. (The survey's "only one skeleton/loading affordance exists" was overstated — `EmptyState`/`LoadingPanel`/`LoadingSpinner`/`useOperationLoading` already existed and `DataTable` already distinguished first-load from refresh. What was missing was a *content-shaped* placeholder and coverage on three views.)
- **Fixed in passing:** `DataTable.keyForRow` stringified the row key whenever `rowKey` was a field name, so a numeric id never matched the caller's own keys — latent for `selectedKey`, and a hard break for selection. It now preserves string/number as-is.
- **Tests:** `bulk.test.ts` (11 — concurrency ceiling, abort, partial/total failure), `useBulkSelection.test.ts` (11 — ranges, re-sort survival, pruning, anchor reset), and 8 added to `DataTable.test.ts` (skeleton vs. dimmed refresh, checkbox rendering/labelling, colspan). 242 pass; `npm run lint` and `npm run build` clean.
- **Residual:** bulk work is **client-side fan-out** over per-item endpoints — N requests, not one transaction, so a large selection is N round trips and there is no server-side atomicity. Bulk **replay** deliberately offers no retry affordance (a replay creates a run; retrying a failure that surfaced after creation would double-start it), and runs at concurrency 2 so a wide selection cannot stampede the action queue. Bulk actions are gated only by the per-item backend permission check, so a mixed selection reports per-row 403s as ordinary failures rather than hiding the button. `BulkActionBar`/`SelectCheckbox`/`TableSkeleton` have no component tests of their own — they are covered indirectly through `DataTable`. Selection is not yet wired into the other nine `DataTable` views (Schedules, Pipelines, Notifications, …); the machinery is generic, so each is a small opt-in.

### 3.2 Heartbeat-driven executor-lease invalidation — shipped 2026-08-04
- **Shipped:** `claim_workflow_node_run_executor` gained a `heartbeat_stale_before` cutoff, and the lease predicate a third arm — a slot now frees when unclaimed, when the claim ages past the action deadline (as before), **or** when the holding replica is no longer live (`status <> 'offline' AND last_heartbeat_at >= ?` against `replicas`, as a correlated `NOT EXISTS`). Failover after a pod crash is now bounded by the heartbeat window rather than by the job's timeout. Graceful shutdown frees the lease too, via the `offline` status, without waiting for a heartbeat to lapse.
- **Where the cutoff is decided:** `runinator-engine/src/repository/node_runs.rs`, from the existing `REPLICA_STALE_SECONDS` (30s = three missed heartbeats at the worker's 10s interval), now `pub` in `repository/replicas.rs`. Liveness is a platform policy — a worker knows its own deadline but not how long *another* replica may go quiet — so deriving it server-side keeps one definition shared with replica listing and action routing, and keeps it off the claim's wire payload. **The HTTP contract is unchanged**; `WorkflowNodeRunExecutorClaimRequest` did not grow a field.
- **Was:** `EXECUTOR_LEASE_GRACE_SECONDS = 60` (`runinator-worker/src/worker.rs:37`) made `timeout_seconds + 60s` the *only* path back to a crashed worker's node run. With long job timeouts a pod crash stranded that node for the full timeout window. The deadline arm is retained as the backstop for a holder that is still live but has lost the action.
- **Tests:** `executor_lease_frees_when_the_holder_stops_heartbeating` (`sqlite_tests.rs`) covers all three: lease holds while the holder heartbeats even past a long deadline, frees once the heartbeat lapses, and frees on graceful offline with a fresh heartbeat. The existing mutual-exclusion test was kept on the deadline arm alone.
- **Residual:** the `NOT EXISTS` correlates `replicas` from an `UPDATE` on `workflow_node_runs`. That is valid on all three dialects (the mysql target-table restriction applies to selecting *from* the updated table, not to correlating against it), but it is exercised only by the sqlite suite — the mysql/postgres tests are `#[ignore]`d without a live server. `runinator-runtime/src/orchestration/action.rs:21` still keeps its own private copy of `REPLICA_STALE_SECONDS`; the two agree at 30s but are not yet one constant.

### 6.4 Declarative idempotency on action nodes — shipped 2026-08-04
- **Shipped:** `.idempotent(key: <expr>)` on an action node (REXRAP modifier → `WorkflowAction.idempotency_key`, so it versions with the workflow). The reducer resolves the expression per dispatch against the same run context the action's arguments see, qualifies it as `workflow:<workflow_id>:<key>`, and stamps it on a new optional `ActionCommand.idempotency_key`. The worker reserves that key before invoking the provider, via new `claim`/`complete`/`release` operations over the previously manual `idempotency_keys` table (now carrying `owner_effect_id` / `claimed_at` / `completed_at`, under the reserved `action` scope). The claim is a single upsert, so of two concurrent claimants exactly one acquires.
- **The guarantee, precisely:** once an execution *succeeds* under a key, any later delivery carrying it replays the recorded result instead of re-invoking. The result is recorded **before** the status publish, which is what fixes **A.7** — a failed publish/flush nacks the delivery, and the redelivery now replays rather than re-running the side effect. A concurrent claimant on a live reservation is dropped as a duplicate, the same way the executor lease drops one.
- **What it deliberately does not claim:** when a worker dies mid-invocation nothing can know whether the side effect landed, so the resolved key is also passed to the provider as `ProviderExecutionRequest.idempotency_key` for providers with native (stripe-style) idempotency. That is the honest boundary between what the platform can enforce and what **A.1** still asks of provider authors.
- **Failure semantics:** a failed attempt records nothing and *releases* the reservation, so the node's own `.retry(...)` — and every later run — is not blocked behind a reservation that no longer describes anything. A reservation whose holder died is takeable once it ages past the claimant's own action deadline. A key resolving to null or empty is treated as absent rather than as a shared empty key, since collapsing every run onto one key would silently skip real work.
- **Was:** the `idempotency_keys` table and `/idempotency_keys` endpoints existed but only as a manual store a workflow could call; the executor path never touched them, and A.1 asked every provider author to hand-roll dedupe as a convention.
- **Residual:** the claim/complete SQL is exercised only by the sqlite suite (`idempotency_claim_is_exclusive_and_replays_a_recorded_result`, `idempotency_reservation_frees_on_release_and_on_staleness`) — the mysql/postgres suites are `#[ignore]`d without a live server, and the mysql path is a two-statement read-back rather than a `RETURNING` upsert. The archive column list for `idempotency_keys` was left at the original five columns, so archived rows drop the reservation state. No command-center surface shows which keys are reserved or replayed; the `runinator_worker_actions_replayed_total` counter is the only signal.

### Earlier

- **Operational hardening** (former Tiers 1–2): tracing + `trace_id`, `/metrics`, DLQ/audit, retry backoff + jitter, rate limiting, `/health` + `/ready`, graceful shutdown, executor lease, per-node cancellation.
- **Runtime/language completeness:** poll/while, race-branch cancellation, plugin FFI cancellation, authorization phase 2.
- **1.1 Dark mode** — ✅ shipped. `:root[data-theme="dark"]` token set in `styles/base.css:101`, driven by the `displayPreferences` store through `ui/adapters/browser/theme.ts`, with a `system` mode that follows `prefers-color-scheme` live.
- **1.3 Live expression preview** — ✅ shipped. Backed by a server-side `POST /rexrap/evaluate` (`API_REXRAP_EVALUATE`) called through `core/services/expression.ts`; `ExpressionJsonEditor.vue` renders a debounced preview pane distinguishing a resolved result, an evaluation error, and a reference that is unresolved only because it is absent from the sample.
- **5.1 Workflow test harness + dry-run simulation** — ✅ shipped. `SimulationEnv` in `runinator-workflows` with a `MockEnv` (`testkit.rs`, driven by `tests` blocks in `.rrx` sources) and a `DbSimulationEnv` in `runinator-engine`. `simulate_workflow` reuses the graph transition evaluators and publishes no effects. `runinatorctl workflows test <pack>` runs suites offline; `POST /workflows/simulate` backs the command center's **Dry run** modal. Fan-out kinds (loop/parallel/join/map/race/try/subflow) report as unsupported rather than simulating incorrectly.
- **5.5 Run timeline / Gantt visualization** — ✅ shipped. `core/workflow/run-gantt.ts` (`buildGanttLayout`, unit-tested) + `ui/components/shared/RunGantt.vue`: proportional bars on a shared axis, dashed queued/parked segments, retry (`attempt`) badges, critical-path highlight, live count-up. No backend change.
- **Waker had zero tests** (former 3.1, the survey's "highest residual risk") — ✅ largely closed; see the continuous-track entry 2.1 for what remains.
- **`runinator-rexrap/src/parser.rs` panic cluster** (half of 2.3/3.3) — ✅ clean, 0 `expect(` calls.

---

## Verification (per area, when implemented)

- **Backend:** `cargo fmt --all --check`, `cargo test -p <crate>`, then `cargo test --workspace` for shared-contract changes. Confirm the local stack still runs: `cargo run -p runinator-supervisor -- start|status|stop`.
- **REXRAP changes:** round-trip an `.rrx` source through compile→decompile→format and confirm idempotency.
- **Frontend:** `npm test`, `npm run build`, `npm run lint` in `runinator-command-center`, plus the Tauri build path; verify keyboard/focus behavior and both themes manually.

---

## Note

This roadmap is a survey for prioritization — no single item is fully specified for execution yet. Pick one (e.g. "do 6.3") to get a detailed, file-by-file implementation plan.
