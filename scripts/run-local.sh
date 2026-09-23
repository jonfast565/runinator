#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SUPERVISOR_ARGS=(-p runinator-supervisor --)
STANDALONE_ARGS=(-p runinator-standalone --)
TOPOLOGY="${RUNINATOR_LOCAL_TOPOLOGY:-standalone}"
COMMAND="${1:-start}"
WORKFLOWS_FILE="${RUNINATOR_WORKFLOWS_FILE:-$ROOT_DIR/packs/hello-world}"
SMOKE_WORKFLOWS_FILE="${RUNINATOR_SMOKE_WORKFLOWS_FILE:-$ROOT_DIR/packs/hello-world}"
SMOKE_WORKFLOW="${RUNINATOR_SMOKE_WORKFLOW:-Hello World Test}"
LOG_COMPONENT=""
LOG_LINES="${RUNINATOR_LOG_LINES:-80}"
API_BASE_URL="${RUNINATOR_API_BASE_URL:-http://127.0.0.1:8080/}"
LOCAL_SERVICE_API_KEY_DEFAULT="${RUNINATOR_LOCAL_SERVICE_API_KEY:-localdev.runinator-local-dev-service-key}"
OBSERVABILITY_COMPOSE_FILE="${RUNINATOR_OBSERVABILITY_COMPOSE_FILE:-$ROOT_DIR/deploy/local-observability/compose.yaml}"
LOCAL_OTLP_ENDPOINT="${RUNINATOR_LOCAL_OTLP_ENDPOINT:-http://127.0.0.1:4318}"
DEV_ARGS=()
TUI_MODE=false

if [[ $# -gt 0 ]]; then
  shift
fi

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tui)
      TUI_MODE=true
      shift
      ;;
    --workflows-file)
      WORKFLOWS_FILE="${2:?--workflows-file requires a value}"
      shift 2
      ;;
    --smoke-workflows-file)
      SMOKE_WORKFLOWS_FILE="${2:?--smoke-workflows-file requires a value}"
      shift 2
      ;;
    --smoke-workflow)
      SMOKE_WORKFLOW="${2:?--smoke-workflow requires a value}"
      shift 2
      ;;
    --component)
      LOG_COMPONENT="${2:?--component requires a value}"
      shift 2
      ;;
    --lines)
      LOG_LINES="${2:?--lines requires a value}"
      shift 2
      ;;
    --topology)
      TOPOLOGY="${2:?--topology requires standalone or supervisor}"
      shift 2
      ;;
    *)
      if [[ "$COMMAND" == "dev" ]]; then
        DEV_ARGS+=("$1")
        shift
        continue
      fi
      echo "unknown option: $1" >&2
      echo "usage: bash scripts/run-local.sh [COMMAND] [--topology standalone|supervisor] [--workflows-file PATH] [--component NAME] [--lines N]" >&2
      exit 2
      ;;
  esac
done

cd "$ROOT_DIR"

if [[ "$TOPOLOGY" != "standalone" && "$TOPOLOGY" != "supervisor" ]]; then
  echo "invalid topology '$TOPOLOGY'; expected standalone or supervisor" >&2
  exit 2
fi

runtime_args=("${STANDALONE_ARGS[@]}")
if [[ "$TOPOLOGY" == "supervisor" ]]; then
  runtime_args=("${SUPERVISOR_ARGS[@]}")
fi

compose_command=()

resolve_compose_command() {
  if [[ ${#compose_command[@]} -gt 0 ]]; then
    return
  fi

  if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
    compose_command=(docker compose)
    return
  fi

  if command -v docker-compose >/dev/null 2>&1; then
    compose_command=(docker-compose)
    return
  fi

  echo "docker compose or docker-compose is required for the local observability helper" >&2
  exit 1
}

observability_compose() {
  resolve_compose_command
  "${compose_command[@]}" -f "$OBSERVABILITY_COMPOSE_FILE" "$@"
}

enable_local_observability_env() {
  export OTEL_EXPORTER_OTLP_ENDPOINT="${OTEL_EXPORTER_OTLP_ENDPOINT:-$LOCAL_OTLP_ENDPOINT}"
  export OTEL_RESOURCE_ATTRIBUTES="${OTEL_RESOURCE_ATTRIBUTES:-deployment.environment=local,service.namespace=runinator}"
}

print_observability_urls() {
  cat <<MSG

Observability:
  OTLP HTTP endpoint: ${OTEL_EXPORTER_OTLP_ENDPOINT:-$LOCAL_OTLP_ENDPOINT}
  Grafana (logs+dash): http://127.0.0.1:3000/
  Jaeger traces:      http://127.0.0.1:16686/
  Prometheus metrics: http://127.0.0.1:9090/
  Loki logs (raw):    http://127.0.0.1:3100/
  Collector metrics:  http://127.0.0.1:8888/metrics
  OTLP metrics:       http://127.0.0.1:8889/metrics

Useful commands:
  bash scripts/run-local.sh smoke-sync
  bash scripts/run-local.sh observability-logs
  bash scripts/run-local.sh observability-stop
MSG
}

start_observability() {
  observability_compose up -d
  enable_local_observability_env
  print_observability_urls
}

start_local_stack() {
  ensure_workflow_dir
  cargo build --workspace
  if [[ "$TUI_MODE" == true ]]; then
    cargo run "${runtime_args[@]}" start --tui
    return
  fi
  cargo run "${runtime_args[@]}" start
  cargo run "${runtime_args[@]}" status
}

start_local_foreground() {
  ensure_workflow_dir
  cargo build --workspace
  cargo run "${runtime_args[@]}" start --foreground
}

ensure_workflow_dir() {
  mkdir -p "$(dirname "$WORKFLOWS_FILE")"
}

sync_import() {
  ensure_workflow_dir
  local ctl_api_key="${RUNINATOR_API_KEY:-}"
  if [[ -z "$ctl_api_key" && "$API_BASE_URL" == "http://127.0.0.1:8080/" ]]; then
    ctl_api_key="$LOCAL_SERVICE_API_KEY_DEFAULT"
  fi
  RUNINATOR_API_KEY="$ctl_api_key" cargo run -p runinator-ctl -- \
    --api-base-url "$API_BASE_URL" \
    workflows apply "$WORKFLOWS_FILE"
}

smoke_sync() {
  WORKFLOWS_FILE="$SMOKE_WORKFLOWS_FILE"
  sync_import

  local output
  local ctl_api_key="${RUNINATOR_API_KEY:-}"
  if [[ -z "$ctl_api_key" && "$API_BASE_URL" == "http://127.0.0.1:8080/" ]]; then
    ctl_api_key="$LOCAL_SERVICE_API_KEY_DEFAULT"
  fi

  output="$(RUNINATOR_API_KEY="$ctl_api_key" cargo run -p runinator-ctl -- \
    --api-base-url "$API_BASE_URL" \
    workflows run "$SMOKE_WORKFLOW" \
    --name "hello-world-smoke")"
  printf '%s\n' "$output"

  local run_id
  run_id="$(printf '%s\n' "$output" | sed -n 's/.*workflow_run id=\([0-9][0-9]*\).*/\1/p' | tail -n 1)"
  if [[ -z "$run_id" ]]; then
    echo "failed to parse workflow run id from runinatorctl output" >&2
    exit 1
  fi

  RUNINATOR_API_KEY="$ctl_api_key" cargo run -p runinator-ctl -- \
    --api-base-url "$API_BASE_URL" \
    runs watch "$run_id" \
    --interval-seconds 1

  local summary
  summary="$(RUNINATOR_API_KEY="$ctl_api_key" cargo run -p runinator-ctl -- \
    --api-base-url "$API_BASE_URL" \
    runs show "$run_id")"
  printf '%s\n' "$summary"
  if ! grep -q 'status=succeeded' <<<"$summary"; then
    echo "hello-world smoke workflow run $run_id did not succeed" >&2
    exit 1
  fi
}

show_logs() {
  local watch_flag="${1:-}"
  local args=(logs --lines "$LOG_LINES")
  if [[ -n "$LOG_COMPONENT" ]]; then
    args+=(--component "$LOG_COMPONENT")
  fi
  if [[ "$watch_flag" == "watch" ]]; then
    args+=(--watch)
  fi
  cargo run "${runtime_args[@]}" "${args[@]}"
}

case "$COMMAND" in
  start)
    start_local_stack
    cat <<MSG

Runinator local stack is starting.

Web API:
  http://127.0.0.1:8080/

Useful commands:
  bash scripts/run-local.sh status
  bash scripts/run-local.sh watch
  bash scripts/run-local.sh logs
  bash scripts/run-local.sh logs --component web-service
  bash scripts/run-local.sh sync
  bash scripts/run-local.sh dev
  bash scripts/run-local.sh smoke-sync
  bash scripts/run-local.sh ui
  bash scripts/run-local.sh stop

  Add --tui to start for the full-screen terminal dashboard:
  bash scripts/run-local.sh start --tui

Command-center:
  Run the Tauri UI with bash scripts/run-local.sh ui.
  The standalone runtime imports packs/hello-world on startup. Use --topology supervisor for the multi-process stack.
  Use smoke-sync to import and run the tiny hello-world pack against an already running stack.
MSG
    ;;
  foreground)
    start_local_foreground
    ;;
  observe)
    start_observability
    start_local_stack
    cat <<MSG

Runinator local stack is starting with OTLP export enabled.

Web API:
  http://127.0.0.1:8080/
MSG
    ;;
  observe-foreground)
    start_observability
    start_local_foreground
    ;;
  observability-start)
    start_observability
    ;;
  observability-stop)
    observability_compose down
    ;;
  observability-status)
    observability_compose ps
    ;;
  observability-logs)
    observability_compose logs --tail "$LOG_LINES"
    ;;
  status)
    cargo run "${runtime_args[@]}" status
    ;;
  watch)
    cargo run "${runtime_args[@]}" status --watch
    ;;
  logs)
    show_logs
    ;;
  logs-watch)
    show_logs watch
    ;;
  tui)
    ctl_api_key="${RUNINATOR_API_KEY:-}"
    if [[ -z "$ctl_api_key" && "$API_BASE_URL" == "http://127.0.0.1:8080/" ]]; then
      ctl_api_key="$LOCAL_SERVICE_API_KEY_DEFAULT"
    fi
    RUNINATOR_API_KEY="$ctl_api_key" cargo run -p runinator-ctl -- \
      --api-base-url "$API_BASE_URL" tui
    ;;
  sync)
    sync_import
    ;;
  dev)
    ensure_workflow_dir
    ctl_api_key="${RUNINATOR_API_KEY:-}"
    if [[ -z "$ctl_api_key" && "$API_BASE_URL" == "http://127.0.0.1:8080/" ]]; then
      ctl_api_key="$LOCAL_SERVICE_API_KEY_DEFAULT"
    fi
    RUNINATOR_API_KEY="$ctl_api_key" cargo run -p runinator-ctl -- \
      --api-base-url "$API_BASE_URL" \
      workflows dev "$WORKFLOWS_FILE" \
      "${DEV_ARGS[@]}"
    ;;
  smoke-sync)
    smoke_sync
    ;;
  ui)
    pnpm --dir runinator-command-center tauri dev
    ;;
  stop)
    cargo run "${runtime_args[@]}" stop
    ;;
  restart)
    ensure_workflow_dir
    cargo build --workspace
    cargo run "${runtime_args[@]}" restart
    cargo run "${runtime_args[@]}" status
    ;;
  *)
    echo "usage: bash scripts/run-local.sh [COMMAND] [--topology standalone|supervisor] [--workflows-file PATH] [--component NAME] [--lines N]" >&2
    exit 2
    ;;
esac
