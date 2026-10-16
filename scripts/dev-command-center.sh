#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$ROOT_DIR/scripts/lib/workspace-binary.sh"
cd "$ROOT_DIR"
development_client=tauri
if [[ "${1:-}" == "--web" || "${1:-}" == "--backend-only" ]]; then
  development_client="${1#--}"
  shift
fi
cargo build -p runinator-standalone -p runinator-ctl
runinator_resolve_bin_dir "$ROOT_DIR"

export RUNINATOR_STANDALONE_STATE_DIR="${RUNINATOR_STANDALONE_STATE_DIR:-$ROOT_DIR/.runinator-dev}"
export RUNINATOR_SQLITE_PATH="${RUNINATOR_SQLITE_PATH:-$RUNINATOR_STANDALONE_STATE_DIR/runinator.sqlite}"
development_bin_dir="$RUNINATOR_STANDALONE_STATE_DIR/bin"
mkdir -p "$development_bin_dir"
for development_binary in runinator-standalone runinatorctl; do
  cp "$RUNINATOR_BUILD_BIN_DIR/$development_binary" "$development_bin_dir/.$development_binary.$$"
  mv -f "$development_bin_dir/.$development_binary.$$" "$development_bin_dir/$development_binary"
done
# Keep the pinned interpreter with local state, so cargo clean does not remove it.
if [[ -z "${RUNINATOR_PYTHON:-}" ]]; then
  development_python="$RUNINATOR_STANDALONE_STATE_DIR/python/bin/python3"
  expected_python="$(node -p 'JSON.parse(require("fs").readFileSync("scripts/managed-python.json", "utf8")).version')"
  if [[ ! -f "$development_python" ]] || [[ "$("$development_python" --version)" != "Python $expected_python" ]]; then
    command -v pwsh >/dev/null || {
      echo "Install PowerShell to stage managed Python, or set RUNINATOR_PYTHON explicitly." >&2
      exit 1
    }
    pwsh -NoProfile -File scripts/stage-managed-python.ps1 -Destination "$RUNINATOR_STANDALONE_STATE_DIR/python" -Cache "$RUNINATOR_STANDALONE_STATE_DIR/toolchains"
  fi
  export RUNINATOR_PYTHON="$development_python"
fi
# Container package execution extracts its runner from an image tagged with the worker build.
if [[ -z "${RUNINATOR_PACKAGE_RUNNER:-}${RUNINATOR_PACKAGE_RUNNER_IMAGE:-}" ]] \
  && command -v docker >/dev/null && docker info >/dev/null 2>&1; then
  workspace_version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
  runner_image="runinator-package-runner:$workspace_version"
  if ! docker image inspect "$runner_image" >/dev/null 2>&1; then
    echo "Building $runner_image for container package execution..."
    if docker build -f deploy/Dockerfile --target package-runner -t "$runner_image" .; then
      echo "Built $runner_image."
    else
      echo "Warning: building $runner_image failed; container package execution will be unavailable." >&2
    fi
  fi
fi
export RUNINATOR_PORT="${RUNINATOR_PORT:-8080}"
export RUNINATOR_COMMAND_CENTER_SERVICE_URL="http://127.0.0.1:$RUNINATOR_PORT/"
export VITE_RUNINATOR_WS_URL="$RUNINATOR_COMMAND_CENTER_SERVICE_URL"
"$development_bin_dir/runinator-standalone" restart --profile personal --no-default-pack --no-desktop-agent
"$development_bin_dir/runinator-standalone" status
# Ready means this process's API answers and its replicas started after it, so the first run
# does not race a worker whose API client is still failing or circuit-open.
standalone_replicas_ready() {
  node -e '
    const fs = require("fs");
    const dir = process.argv[1];
    const pid = Number(fs.readFileSync(`${dir}/standalone.pid`, "utf8").trim());
    const snapshot = JSON.parse(fs.readFileSync(`${dir}/dashboard.json`, "utf8"));
    const components = snapshot.pid === pid ? snapshot.components : [];
    const readiness = components.find((component) => component.id === "api-readiness");
    if (readiness?.status === "failed") process.exit(2);
    const workers = components.filter((component) => component.kind === "worker");
    process.exit(readiness?.status === "stopped" && workers.every((w) => w.status === "running") ? 0 : 1);
  ' "$RUNINATOR_STANDALONE_STATE_DIR" 2>/dev/null
}
readiness_deadline=$((SECONDS + 300))
while true; do
  replicas_status=0
  standalone_replicas_ready || replicas_status=$?
  if (( replicas_status == 0 )) \
    && curl --fail --silent --max-time 2 "${RUNINATOR_COMMAND_CENTER_SERVICE_URL}system/profile" >/dev/null; then
    break
  fi
  if (( replicas_status == 2 || SECONDS >= readiness_deadline )); then
    echo "Standalone did not become ready. Check $RUNINATOR_STANDALONE_STATE_DIR/standalone.log." >&2
    exit 1
  fi
  sleep 1
done
cd runinator-command-center
if [[ ! -d node_modules ]]; then
  npm install --no-package-lock
fi
echo "Command Center web UI: http://localhost:1420 (shared API: $RUNINATOR_COMMAND_CENTER_SERVICE_URL)"
if [[ "$development_client" == "backend-only" ]]; then
  exit 0
fi
if [[ "$development_client" == "web" ]]; then
  exec npm run dev -- "$@"
fi
exec npm run tauri -- dev "$@"
