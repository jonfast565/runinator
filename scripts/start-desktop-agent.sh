#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$ROOT_DIR/scripts/lib/workspace-binary.sh"

runinator_build_workspace "$ROOT_DIR"
cd "$ROOT_DIR"
exec "$RUNINATOR_BUILD_BIN_DIR/runinator-desktop-agent" "$@"
