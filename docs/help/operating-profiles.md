# Operating profiles

Runinator uses one codebase and three explicit operating profiles. A profile is a runtime boundary,
not a license check: it decides which deployment shape and control-plane features exist. The active
profile is available from `GET /system/profile`, and changes take effect only after a restart.

## Personal

Personal is the default for `runinator-standalone`. It is the smallest useful agentic harness:

- one standalone process, SQLite by default, and loopback-only HTTP;
- no sign-in, organizations, users, teams, permissions, replicas, remote agents, or execution
  profiles;
- local machine execution through the embedded worker and desktop agent, without requiring Docker;
- mission-first Command Center navigation and a TUI cockpit for starting typed mission recipes,
  inspecting and steering missions, cancelling work, and resolving approvals.

Start it with `runinator-standalone start --tui`, or use `--foreground` without the TUI. Workflow
actions run from their ordinary configuration and local environment. A Personal server rejects
workflow bindings and packs that require named execution profiles instead of silently ignoring them.

## Team

Team is a shared, authenticated instance on one host. It uses the standalone binary and enables the
collaboration boundary: identity, organizations, execution profiles, remote agents, replica
observation, and replica scaling. It supports SQLite for a small installation or PostgreSQL when the
database needs independent operations and backup.

Set `RUNINATOR_OPERATING_PROFILE=team` (or `--profile team`) and provide
`RUNINATOR_AUTH_BOOTSTRAP_ADMIN=user:password` for the initial administrator. Team mode listens on
all interfaces unless the host network configuration says otherwise.

## Distributed

Distributed is the split-service deployment for multiple replicas and hosts. The `runinator-ws`
binary accepts only this profile; authentication is mandatory. Kubernetes manifests and the local
multi-process supervisor select Distributed explicitly. PostgreSQL and the configured broker/blob
services remain the normal production topology.

## Moving between profiles

Personal can be promoted to Team by restarting the standalone binary with the Team profile and an
initial administrator. Once a database has run in Team or Distributed, Runinator records that it has
crossed the collaboration boundary and refuses to reopen it as Personal. That refusal prevents an
auth-free process from exposing identities, organization-owned definitions, or execution-profile
credentials. To return to Personal, start with a new Personal data directory and explicitly import
only personal-safe workflows and packs.

The profiles deliberately share the workflow engine, durable state machine, providers, mission
model, APIs, and clients. They differ only at deployment and audience boundaries, keeping Personal
small without forking the product.
