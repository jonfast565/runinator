#!/usr/bin/env bash
set -euo pipefail
adapter=$1
environment=$2
mkdir -p "$environment/beams"
cd "$adapter"
erlc -Werror -o "$environment/beams" .runinator-sdk/erlang/runinator.erl
while IFS= read -r file; do erlc -Werror -o "$environment/beams" "$file"; done < <(find . -path './.runinator-sdk' -prune -o -name '*.erl' ! -name 'runinator-api.*' -type f -print | sort)
