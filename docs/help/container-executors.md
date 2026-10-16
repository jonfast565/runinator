# Container executors

Package invocations and inline foreign code share verified source normalization, preparation,
process services, and ordinary effect results. The active Distributed profile forces container
execution, including authored host packages. Policy lookup, preparation, collection, and executor
failures remain errors; none enable host execution. The engine owns retries and settlement.

## Docker workers

Native workers default to `RUNINATOR_CONTAINER_BACKEND=docker`. Docker must be installed and its
daemon accessible to the unprivileged worker account. Build the coordinated release images:

```sh
docker build -f deploy/Dockerfile --target package-runner -t runinator-package-runner:RELEASE .
docker build -f deploy/Dockerfile --target execution-tools -t runinator-execution-tools:RELEASE .
```

`RUNINATOR_PACKAGE_RUNNER_IMAGE` selects the trusted runner image; `RUNINATOR_EXECUTION_TOOLS_IMAGE`
selects the pinned CLI/tool image used by built-in CLI packages. Defaults use the worker build
version. `scripts/dev-command-center.sh` builds the runner image for the current workspace
version when Docker is running and that tag is missing. A development `RUNINATOR_PACKAGE_RUNNER` may name a trusted local Linux binary. Container
preparation has no credential/profile/workspace mounts. Invocation uses read-only source and root,
dropped capabilities, enforced resource limits, and invocation-private mounts.

## Kubernetes workers

Build workers with `--features kubernetes`. Kubernetes manifests select this backend explicitly.
Use separate Linux execution and BuildKit namespaces. The executor node pool requires an enforced
pod PID cap (256 by default), a functioning enforcing network plugin, and supported rootless
BuildKit isolation. Readiness actively verifies allowed then denied connectivity and the PID
ceiling. `RUNINATOR_EXECUTOR_LIMITS_VERIFIED=true` records the operator's pool configuration; it
cannot bypass those probes. Requests below the verified PID ceiling fail before preparation. Ordinary package defaults retain
their historical PID budget (128); select `limits.pids: 256` or higher for the default Kubernetes
pool. The coordinated built-in releases already select 256.

| Worker setting | Purpose/default |
| --- | --- |
| `RUNINATOR_CONTAINER_BACKEND` | `kubernetes` |
| `RUNINATOR_EXECUTOR_NAMESPACE` | Invocation namespace; `runinator-executions` |
| `RUNINATOR_EXECUTOR_BUILD_NAMESPACE` | Isolated build namespace; `runinator-builds` |
| `RUNINATOR_EXECUTOR_REGISTRY` | Required OCI repository for prepared images |
| `RUNINATOR_EXECUTOR_REGISTRY_HTTP` | Local development registry only; `false` |
| `RUNINATOR_EXECUTOR_REGISTRY_CREDENTIALS` | Worker control-session Docker config directory |
| `RUNINATOR_PACKAGE_RUNNER_IMAGE` | Required coordinated Linux runner image |
| `RUNINATOR_EXECUTION_TOOLS_IMAGE` | Coordinated execution tool image |
| `RUNINATOR_EXECUTOR_BUILDER_IMAGE` | Required rootless BuildKit image; pin a digest in production |
| `RUNINATOR_EXECUTOR_BUILD_STORAGE_MB` | Bounded BuildKit cache/output scratch; `16384` |
| `RUNINATOR_EXECUTOR_BUILDCTL` | Absolute control client; `/usr/local/bin/buildctl` |
| `RUNINATOR_EXECUTOR_IMAGE_PULL_SECRET` | Pull secret name, available in both executor namespaces |
| `RUNINATOR_EXECUTOR_NODE_SELECTOR` | JSON selector; `{"runinator.io/executor":"true"}` |
| `RUNINATOR_EXECUTOR_PID_CAP` | Verified pool ceiling; `256` |
| `RUNINATOR_EXECUTOR_LIMITS_VERIFIED` | Defaults `false`; configure after verifying the pool |

Execution and build Jobs select Linux and one architecture (the worker architecture by default;
set `kubernetes.io/arch` in the selector to choose another supported pool). The platform selector is
part of preparation identity.

The execution namespace enforces restricted Pod Security. The separate build namespace permits
rootless BuildKit's required user-namespace/seccomp/AppArmor configuration. Builds receive source,
adapters, and SDK bytes over a build-control session. Registry authentication stays in that session;
it is never a build argument, source file, or package mount. Workers need control-plane credentials
and scoped Jobs/Pods/exec/log/port-forward/Lease/NetworkPolicy permissions. Payloads and builders
receive no service-account token, host mount, or worker home directory.

Render operator resources without contacting a cluster:

```sh
cargo run -p xtask -- k8s executor-install --render-only \
  --worker-namespace runinator --namespace runinator-executions \
  --build-namespace runinator-builds --runner-image REGISTRY/runinator-package-runner:RELEASE
```

On an explicitly authorized test/production cluster, use the same `xtask` command without
`--render-only`. Use `xtask k8s deploy` for worker releases. Configure registry and pool values in
the operator overlay. The checked-in worker defaults intentionally remain unready until this setup
is verified. Installing RBAC and NetworkPolicies alone does not demonstrate enforcement.

Preparation identities include source, handler where relevant, runtime, base and runner image
digests, builder identity, adapter ABI, SDK, platform, and release version. Filesystem leases protect
local receipts; renewable Kubernetes Leases serialize registry builds across workers. Failed,
canceled, or expired builds do not publish readiness. Cache hits verify the registry digest. Images
are invoked by digest. Registry manifests are byte-bounded and checked against their digest.
Registry credentials may be sent only to a token endpoint on the registry's own origin, or Docker
Hub's official authentication origin. Other external token endpoints must support anonymous token
exchange; cross-origin credential forwarding fails explicitly. Prepared-image registry settings must
name an explicit registry/repository without a tag or digest. Jobs annotate their prepared-image
reference; retain registry images while Jobs or build leases refer to them. Local receipt eviction does not delete registry blobs. Operators
must use conservative registry retention/GC after those references drain.

Each effect attempt has one Job with one completion, `restartPolicy: Never`, `backoffLimit: 0`, and a
remaining-deadline-derived lifetime. An unknown create result is recovered by deterministic name
and verified invocation identity and isolation settings. A renewable effect-attempt lease serializes
staging and collection across duplicate deliveries. Recovery checks the complete Job and Pod
boundary (including admission mutations), ownership UIDs, resource limits, and NetworkPolicy rules
before staging credentials. Conflicting resources fail closed. Sidecar injection and mutations that
change that boundary are unsupported in executor namespaces. The invocation Pod's PID ceiling is
checked before staging. A recovered started invocation is collected without launching its handler
again. At-least-once engine delivery still applies. Authenticated exec streams stage bounded native
workspace archives into private volumes. Events are streamed through the worker; artifact bytes
are retrieved before their event is forwarded. Workspace collection returns to the existing fenced
save path. Nested workspace/profile/artifact directories retain their own container mappings.
Workspace restoration materializes the complete replacement before moving existing contents;
replacement failures attempt rollback and retain recovery files if rollback cannot finish. Completed
runner results and collected exec files publish atomically. Pods never publish engine state directly.

Completion, cancellation, and timeout delete the owned Job and dependent NetworkPolicy. Job
deadlines and a finished-Job TTL bound orphan lifetimes after worker loss. Scheduling, pull, registry,
build, transfer, and collection failures remain visible invocation errors. API and registry operations
share the effect deadline and cancellation token; cleanup requests have a separate bounded timeout.
Log traffic cannot starve terminal controls, completion polling, or cancellation.

## Rollout and acceptance

Drain and stop old workers before the coordinated 0.62 server/worker upgrade. Additive export
migrations preserve existing versions, artifacts, bindings, and active-run snapshots; the one
exception is retired handler `std.code` pins, which startup moves to the newest inline std release.
Existing promoted aliases are retained; explicitly promote the new std release or pin its version
when recompiling.

Run focused unit/API tests, all SQL dialects, SDK conformance, actual host/Docker invocations, and
workspace/frontend checks. Kubernetes acceptance requires an explicitly authorized Linux test pool
with registry, PID and network enforcement. Exercise interpreted/compiled handlers, SDK processes,
artifacts/workspaces/terminal controls, cancellation, deadlines, scheduling/pull/build failures,
worker loss, duplicate delivery, collection failure, cleanup, and cache retention while images are
in use. Deployment commands and live acceptance must go through `xtask`.
