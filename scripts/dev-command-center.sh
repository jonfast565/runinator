#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$ROOT_DIR/scripts/lib/workspace-binary.sh"
cd "$ROOT_DIR"
cargo build -p runinator-standalone -p runinator-ctl
runinator_resolve_bin_dir "$ROOT_DIR"

export RUNINATOR_STANDALONE_STATE_DIR="${RUNINATOR_STANDALONE_STATE_DIR:-$ROOT_DIR/.runinator-dev}"
export RUNINATOR_SQLITE_PATH="${RUNINATOR_SQLITE_PATH:-$RUNINATOR_STANDALONE_STATE_DIR/runinator.sqlite}"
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
export RUNINATOR_PORT="${RUNINATOR_PORT:-8080}"
export RUNINATOR_COMMAND_CENTER_SERVICE_URL="http://127.0.0.1:$RUNINATOR_PORT/"
export VITE_RUNINATOR_WS_URL="$RUNINATOR_COMMAND_CENTER_SERVICE_URL"
"$RUNINATOR_BUILD_BIN_DIR/runinator-standalone" restart --profile personal --no-default-pack --no-desktop-agent
"$RUNINATOR_BUILD_BIN_DIR/runinator-standalone" status
readiness_deadline=$((SECONDS + 120))
while ! curl --fail --silent --max-time 2 "${RUNINATOR_COMMAND_CENTER_SERVICE_URL}system/profile" >/dev/null; do
  if (( SECONDS >= readiness_deadline )); then
    echo "Standalone did not become ready. Check $RUNINATOR_STANDALONE_STATE_DIR/standalone.log." >&2
    exit 1
  fi
  sleep 1
done
cd runinator-command-center
if [[ ! -d node_modules ]]; then
  npm install --no-package-lock
fi
exec npm run tauri -- dev "$@"
