#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
usage: scripts/package-macos-backend-apps.sh [--release] [--profile <profile>] [--skip-build] [--out-dir <path>] [--verbose]

Creates macOS .app bundles for the Runinator runtime binaries and desktop agent using cargo-packager.

Options:
  --release            Package target/release binaries.
  --profile <profile>  Package a custom cargo profile. Defaults to dev/debug.
  --skip-build         Do not build before packaging.
  --out-dir <path>     Output directory. Defaults to target/macos-apps.
  --verbose            Enable verbose cargo-packager logging.
  -h, --help           Show this help.
USAGE
}

profile="dev"
skip_build=0
out_dir=""
verbose=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --release)
      profile="release"
      shift
      ;;
    --profile)
      if [[ $# -lt 2 ]]; then
        echo "--profile requires a value." >&2
        exit 2
      fi
      profile="$2"
      shift 2
      ;;
    --skip-build)
      skip_build=1
      shift
      ;;
    --out-dir)
      if [[ $# -lt 2 ]]; then
        echo "--out-dir requires a value." >&2
        exit 2
      fi
      out_dir="$2"
      shift 2
      ;;
    --verbose)
      verbose=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "macOS app bundles can only be created on macOS." >&2
  exit 1
fi

if ! cargo packager --version >/dev/null 2>&1; then
  echo "cargo-packager is required. Install it with: cargo install cargo-packager --version 0.11.8 --locked" >&2
  exit 1
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
workspace_dir="$(cd "$script_dir/.." && pwd)"
source "$workspace_dir/scripts/lib/workspace-binary.sh"
cd "$workspace_dir"

if [[ -z "$out_dir" ]]; then
  out_dir="$workspace_dir/target/macos-apps"
elif [[ "$out_dir" != /* ]]; then
  out_dir="$workspace_dir/$out_dir"
fi

icon_path="$workspace_dir/runinator-command-center/src-tauri/icons/icon.icns"

if [[ ! -f "$icon_path" ]]; then
  echo "missing icon: $icon_path" >&2
  exit 1
fi

if [[ "$skip_build" -eq 0 ]]; then
  runinator_build_workspace "$workspace_dir" "$profile"
else
  runinator_resolve_bin_dir "$workspace_dir" "$profile"
fi
target_dir="$RUNINATOR_BUILD_BIN_DIR"

# command sources in an approved execution profile run inside the desktop agent's launch
# environment, which does not inherit a developer shell's PATH. Build the host-only Keychain
# collector here so the desktop .app can carry its own deterministic copy.
keychain_export="$workspace_dir/tools/keychain-export/.build/release/keychain-export"
if [[ ! -x "$keychain_export" ]]; then
  if ! command -v swift >/dev/null 2>&1; then
    echo "missing keychain-export and no Swift toolchain is available to build it" >&2
    exit 1
  fi
  swift build -c release --package-path "$workspace_dir/tools/keychain-export"
fi
if [[ ! -x "$keychain_export" ]]; then
  echo "keychain-export build did not produce $keychain_export" >&2
  exit 1
fi

mkdir -p "$out_dir"
config_dir="$(mktemp -d "${TMPDIR:-/tmp}/runinator-packager.XXXXXX")"
trap 'rm -rf "$config_dir"' EXIT

apps=(
  "runinator-blob|Runinator Blob|dev.runinator.blob|Runinator object storage service."
  "runinator-broker|Runinator Broker|dev.runinator.broker|Runinator broker service."
  "runinator-ws|Runinator Web Service|dev.runinator.web-service|Runinator HTTP API service."
  "runinator-waker|Runinator Waker|dev.runinator.waker|Runinator waker service."
  "runinator-worker|Runinator Worker|dev.runinator.worker|Runinator worker service."
  "runinator-archiver|Runinator Archiver|dev.runinator.archiver|Runinator archive service."
  "runinator-bootstrap|Runinator Bootstrap|dev.runinator.bootstrap|Runinator database bootstrap tool."
  "runinator-engine-worker|Runinator Engine Worker|dev.runinator.engine-worker|Runinator durable orchestration engine service."
  "runinator-adapter-host|Runinator Adapter Host|dev.runinator.adapter-host|Runinator inbound adapter host."
  "runinator-desktop-agent|Runinator Desktop Agent|dev.runinator.desktop-agent|Runinator exclusive desktop worker and tray application."
  "runinatorctl|Runinator Control|dev.runinator.ctl|Runinator control and pack-import CLI."
  "runinator-standalone|Runinator Standalone|dev.runinator.standalone|Runinator single-process local cluster."
  "runinator-supervisor|Runinator Supervisor|dev.runinator.supervisor|Runinator local stack supervisor."
)

for app in "${apps[@]}"; do
  IFS="|" read -r binary product_name identifier description <<< "$app"
  binary_path="$target_dir/$binary"
  app_out_dir="$out_dir/$binary"
  config_path="$config_dir/$binary.toml"

  if [[ ! -x "$binary_path" ]]; then
    echo "missing executable: $binary_path" >&2
    exit 1
  fi

  mkdir -p "$app_out_dir"

  cat > "$config_path" <<EOF
name = "$binary"
product-name = "$product_name"
version = "${RUNINATOR_VERSION:-0.61.1094}"
identifier = "$identifier"
description = "$description"
formats = ["app"]
out-dir = "$app_out_dir"
binaries-dir = "$target_dir"
icons = ["$icon_path"]

[[binaries]]
path = "$binary"
main = true
EOF

  if [[ "$verbose" -eq 1 ]]; then
    cargo packager -vv --config "$config_path"
  else
    cargo packager --config "$config_path"
  fi

  if [[ "$binary" == "runinator-ws" || "$binary" == "runinator-worker" || "$binary" == "runinator-desktop-agent" || "$binary" == "runinator-standalone" || "$binary" == "runinatorctl" ]]; then
    app_path="$(find "$app_out_dir" -type d -name "$product_name.app" -print -quit)"
    if [[ -z "$app_path" || ! -x "$target_dir/python/bin/python3" ]]; then
      echo "missing app bundle or managed Python; stage the interpreter with scripts/stage-managed-python.ps1" >&2
      exit 1
    fi
    mkdir -p "$app_path/Contents/Resources"
    cp -R "$target_dir/python" "$app_path/Contents/Resources/python"
  fi

  if [[ "$binary" == "runinator-desktop-agent" ]]; then
    app_path="$(find "$app_out_dir" -type d -name "$product_name.app" -print -quit)"
    if [[ -z "$app_path" ]]; then
      echo "desktop agent app bundle was not created under $app_out_dir" >&2
      exit 1
    fi
    mkdir -p "$app_path/Contents/Resources"
    install -m 755 "$keychain_export" "$app_path/Contents/Resources/keychain-export"
    install -m 755 "$target_dir/runinator-adapter-host" "$app_path/Contents/Resources/runinator-adapter-host"
  fi
done
