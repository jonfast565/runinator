#!/usr/bin/env bash

# Source this file, then call runinator_build_workspace or runinator_resolve_bin_dir.
# Both set RUNINATOR_BUILD_BIN_DIR to Cargo's actual output directory.
runinator_resolve_bin_dir() {
  local workspace_dir="$1"
  local profile="${2:-dev}"
  local target_dir

  target_dir="$(cargo metadata --no-deps --format-version 1 \
    --manifest-path "$workspace_dir/Cargo.toml" \
    | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
  if [[ "$profile" == dev ]]; then
    profile=debug
  fi
  RUNINATOR_BUILD_BIN_DIR="$target_dir/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}$profile"
}

runinator_build_workspace() {
  local workspace_dir="$1"
  local profile="${2:-dev}"
  local build_args=(build --workspace --manifest-path "$workspace_dir/Cargo.toml")

  if [[ "$profile" != dev ]]; then
    build_args+=(--profile "$profile")
  fi
  cargo "${build_args[@]}"
  runinator_resolve_bin_dir "$workspace_dir" "$profile"
}
