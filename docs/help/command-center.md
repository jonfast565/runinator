# Command center

Use this guide to run the Tauri command center against a local stack or a Kubernetes deployment, and to understand its role as a control-plane client.

## Build Command Center

`runinator-command-center` is a Tauri client. Run it against the local stack with:

```bash
bash scripts/run-local.sh ui
```

In the packaged Personal edition, open Command Center directly. It starts the included standalone
runtime if needed and reconnects to one that is already running. Closing Command Center leaves
the runtime running; use `runinator-standalone stop` when you want to stop it. **Start task** asks
for a goal, source, and agent. The folder picker resolves a local Git repository to its current
commit, which means uncommitted files are not included. A review screen appears before work starts.
After a successful run, **Save as recipe** makes the generated task reusable.

The default local stack advertises and serves the API on `127.0.0.1:8080`.
For Kubernetes, gossip is disabled and the web service is available through the
`runinator-ws` Service instead. Use the K8s UI launcher to create the
port-forward and pass the concrete API URL:

```bash
bash scripts/run-k8s.sh ui
```

The command center checks `RUNINATOR_COMMAND_CENTER_SERVICE_URL`,
`RUNINATOR_SERVICE_URL`, then `WS_API_BASE_URL` before falling back to gossip.
It is a pure client and does not execute workflow actions itself; use the
desktop agent below to run actions on your own machine.

## Workflow run timing

The Workflow Runs detail view includes an analog elapsed-time clock. Its hour, minute, and second hands start at 12 and tick each second while the run is active, including waits and pauses. After the run finishes, the clock stays visible at the recorded final duration. The numeric hours/minutes/seconds display preserves total hours beyond one dial revolution. Queued runs stay at zero until they start; completed runs without timing data show “Timing unavailable.”

## Timeline categories

The backend labels workflow run events by semantic category. Authored node entry, retry, and failure
activity is **User**, while runtime-managed workspace, branch-fork, and interrupt lifecycle activity
is **System**. Category chips above the step list control visibility in both the step list and
proportional timeline, and the choice is stored in the browser. When the backend adds another
non-empty `timeline_category`, the command center humanizes it and gives it the same visibility
control automatically. Internal continuation transitions and duplicate effect request/settlement
boundaries remain available in the VM journal without becoming separate timeline rows.


## Native local development and testing

Run `bash scripts/dev-command-center.sh` from the repository root. The launcher builds and restarts
`runinator-standalone`, stages checksum-pinned Python, and opens the native Tauri development app
against `http://127.0.0.1:8080/`. Node/npm, Rust, and PowerShell (for staging Python) are required.
An explicit `RUNINATOR_PYTHON` development override can use an existing Python 3.14.7 installation.
State, SQLite, toolchains, and artifacts live in ignored `.runinator-dev/`. Personal mode uses the
local owner and requires no login or Docker. The in-process worker advertises package execution.

Use Packages to edit source, dependencies, and runtime setup, publish a new release, then invoke
an export or run a workflow to verify execution. Schemas regenerate from Python/Rust types or source contract comments for all supported languages during
publication and the REXRAP catalog refreshes. Rerun the launcher after backend changes; frontend
changes reload through Vite. Stop the local stack with
`target/debug/runinator-standalone --state-dir .runinator-dev stop`.
Use Docker for container-only behavior or external database checks and cluster port forwarding
only when testing a cluster.

The top bar shows one connection indicator. Select it to see the endpoint and live update status;
individual process names remain in the Dev runtime view.
