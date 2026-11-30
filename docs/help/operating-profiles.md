# Operating profiles

Runinator uses one engine and three product-facing operating profiles. Internally, each profile
resolves to explicit topology, access-mode, network-exposure, capability, and entitlement policy.
The active and effective policy is available from `GET /system/profile`. Personal and Team are
runtime-switchable boundaries in the standalone process; Distributed is a deployment topology
selected at startup.

## Personal

Personal is the default for `runinator-standalone`. It is the smallest useful agentic harness:

- one standalone process, SQLite by default, and an HTTP listener bound only to loopback;
- no sign-in, organizations, users, teams, permissions, replicas, remote agents, or execution
  profiles;
- local machine execution through the embedded worker and desktop agent, without requiring Docker;
- the shared Command Center navigation, led by Tasks, and a TUI cockpit for starting typed mission recipes,
  inspecting and steering missions, cancelling work, and resolving approvals.

All application-owned durable data defaults beneath `~/.runinator`: the SQLite database (including
settings and secrets), blobs, logs, workspaces, credentials, caches, and standalone process state.
Set `RUNINATOR_HOME` only when intentionally relocating that complete local data root.

The packaged Personal Command Center starts or reconnects to the bundled runtime automatically.
It leaves the runtime running when the window closes. Its Tasks page offers three direct starting
points: investigate a bug, make a small change, and review a repository. A local folder selection
uses its current committed Git revision in a managed copy; uncommitted changes remain in the
selected folder. The user reviews the source, agent, and phases before starting work.

For terminal use, start it with `runinator-standalone start --tui`, or use `--foreground` without the TUI. Workflow
actions run from their ordinary configuration and local environment. A Personal server rejects
workflow bindings and packs that require named execution profiles instead of silently ignoring them.

## Team

Team is a commercially licensed, shared, authenticated instance on one host. It uses the standalone binary and enables the
collaboration boundary: identity, organizations, execution profiles, remote agents, replica
observation, and replica scaling. It supports SQLite for a small installation or PostgreSQL when the
database needs independent operations and backup.

The default SQLite installation uses the same `~/.runinator` data root as Personal, which preserves
data when switching profiles. An explicitly configured PostgreSQL server remains externally
managed.

Install a signed Team or Enterprise license, then switch through
`POST /system/profile/transitions`. On the first activation, provide `admin_username` and
`admin_password` in the transition request. A startup selection remains available with
`RUNINATOR_OPERATING_PROFILE=team` (or `--profile team`) and
`RUNINATOR_AUTH_BOOTSTRAP_ADMIN=user:password` for the initial administrator. Team mode listens on
all interfaces unless the host network configuration says otherwise.

## Distributed

Distributed is the Enterprise-licensed split-service deployment for multiple replicas and hosts. The `runinator-ws`
binary accepts only this profile; authentication is mandatory. Kubernetes manifests and the local
multi-process supervisor select Distributed explicitly. PostgreSQL and the configured broker/blob
services remain the normal production topology.

## Package execution policy

`GET /system/profile` includes `execution_policy`: `allow_host` for Personal and Team, and
`container_only` for Distributed. Policy follows the active profile. Installing an Enterprise
license in Team does not force container execution. Personal and Team honor each runtime
selection; omitted modes retain the container default. Distributed overrides authored `host`
selections before preparation and invocation. An unavailable executor or failed policy lookup
cannot enable host execution.

Workers select Docker by default, or Kubernetes with `RUNINATOR_CONTAINER_BACKEND=kubernetes`
and the `kubernetes` build feature. See [container executors](container-executors.md) for setup.

## Moving between profiles

Read the stable installation identity at `GET /system/license/installation`, generate a license bound
to it (anyone can: `cargo run -p runinator-license -- grant <installation-id> <customer> team|enterprise [days]`,
signed with the open key in `licensing/open-signing-key.pem`), and install the signed token with `PUT /system/license`. Licenses are verified locally with
Ed25519 public keys. Team accepts Team and Enterprise licenses; Distributed requires Enterprise.
An expired license has a 14-day grace period and then enters restricted mode: existing work and
read-only administration remain available, but paid feature mutations and new work admissions are
blocked.

Trusted public keys are compiled from `licensing/trusted-keys.json`; operators may replace the set
at startup with `RUNINATOR_LICENSE_PUBLIC_KEYS`, a JSON object mapping key ids to PEM public keys.
The offline `runinator-license generate` and `runinator-license issue` commands create signing
material and issue installation-bound tokens. The `runinator-open-2026` signing key is published
in the repository on purpose; use `generate` and a private key if you want licenses only you can issue.

Personal promotes to Team immediately after its license and first administrator are ready. Team
returns to Personal by pausing new admissions and draining active workflow runs. The transition
fails and resumes Team admissions if it cannot drain within 30 minutes, and an operator can cancel
it with `DELETE /system/profile/transitions`. A successful switch revokes collaborative sessions
but retains users, organizations, credentials, and other collaborative data as dormant records for
a later Team reactivation.

Before changing modes, `GET /system/profile/transitions/preflight?target=personal|team` reports
active work and retained collaborative resources. Transition checkpoints are durable. If the
process stops mid-transition, startup records the interrupted operation as failed and resumes the
last committed profile with admissions enabled.

Personal uses an explicit machine-local owner principal instead of representing unauthenticated
requests as a service account. Its HTTP listener is bound to loopback and the request boundary also
checks peer connection metadata as defense in depth. Capability guards are attached to route
families through typed metadata rather than URL prefix inference; the same capability vocabulary
drives API discovery and client navigation. Runtime switches gracefully drain and rebind only the
HTTP edge while the engine, router, broker, and workers continue running. Distributed cannot be
entered or left through the runtime transition API.

The profiles deliberately share the workflow engine, durable state machine, providers, mission
model, APIs, and clients. They differ only at deployment and audience boundaries, keeping Personal
small without forking the product.

The standalone crate's default build includes SQLite and the providers normally used by local
software-development workflows. PostgreSQL and MariaDB remain explicit optional features. The AWS
provider and its SDK are also opt-in because they account for a large part of a static binary; build
with `--features aws` when needed, or `--features full` for every standalone database backend and
the AWS provider. Release builds use symbol stripping, thin LTO, and one code-generation unit to
reduce the shipped executable without changing panic semantics.

## Control-center experience

Personal presents the agent harness as Tasks, Runs, Approvals, and Connections, with the workflow
and infrastructure vocabulary available under Advanced. A first-task guide leads into the existing
recipe builder instead of introducing another durable task model. The recipe, pipeline, schedule,
and run remain the source of truth.

Shared-mode activation validates license and administrator readiness before it is offered. Returning
to local mode shows a preflight summary and live drain progress. License files can be imported from
the Command Center, while raw token entry remains an advanced offline path. Grace, restricted,
missing, and invalid licenses appear as persistent actionable banners.
