# Typed field access and invocation-scoped services for Bash packages.
runinator_sdk_directory="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
runinator_started_seconds=$SECONDS
runinator_action_names=()
runinator_action_functions=()
exec 3>&1

runinator_error() {
 local code=$1 key=$2 message=$3 target
 target="$(dirname "$RUNINATOR_OUTPUT")/error.json"
 jq -cn --arg code "$code" --arg key "$key" --arg message "$message" '{protocol:1,kind:"error",code:$code,key:$key,message:($message[0:8192])}' > "$target.partial"
 mv "$target.partial" "$target"
 printf '%s\n' "$message" >&2
 return 1
}
runinator_checkpoint() {
 local events timeout elapsed
 events=$(jq -er '.context.request.events_jsonl_path' "$RUNINATOR_INPUT") || return
 if [[ -f "$(dirname "$events")/cancel.signal" ]]; then runinator_error FUNC006 packages.invocation_canceled 'invocation canceled'; return 1; fi
 timeout=$(jq -er '.context.request.timeout_secs' "$RUNINATOR_INPUT") || return
 elapsed=$((SECONDS-runinator_started_seconds))
 if ! jq -en --argjson timeout "$timeout" --argjson elapsed "$elapsed" '$timeout > $elapsed' >/dev/null; then runinator_error FUNC005 packages.invocation_timeout 'invocation deadline expired'; return 1; fi
}
runinator_operation_key() {
 local key=${1:-}
 [[ -n "$key" ]] || key=$(jq -r '.context.request.idempotency_key // ""' "$RUNINATOR_INPUT")
 if [[ ! "$key" =~ [^[:space:]] ]]; then runinator_error FUNC001 packages.invalid_request 'an idempotency key is required'; return 1; fi
 printf '%s' "$key"
}
runinator_workspace() { jq -r '.context.request.workspace_path // empty' "$RUNINATOR_INPUT"; }
runinator_emit() { runinator_checkpoint || return; jq -cn --argjson event "$1" '{protocol:1,kind:"event",event:$event}' >&3; }
runinator_message() { local event; event=$(jq -cn --arg message "$1" '{type:"message",message:$message}') || return; runinator_emit "$event"; }
runinator_progress() { local event; event=$(jq -cn --arg kind "$1" --argjson payload "${2:-null}" '{type:"progress",kind:$kind,payload:$payload}') || return; runinator_emit "$event"; }
runinator_get_string() { jq -er --arg name "$2" '.[$name] | if type=="string" then . else error("expected string") end' <<< "$1"; }
runinator_get_integer() { jq -er --arg name "$2" '.[$name] | if type=="number" and floor==. then . else error("expected integer") end' <<< "$1"; }
runinator_get_boolean() { jq -er --arg name "$2" '.[$name] | if type=="boolean" then tostring else error("expected boolean") end' <<< "$1"; }
runinator_get_json() { jq -ce --arg name "$2" 'if has($name) then .[$name] else error("missing field") end' <<< "$1"; }
runinator_artifact() {
 local name=$1 source=$2 mime=${3:-application/octet-stream} root target event size
 if [[ -z "$name" || "$name" == '.' || "$name" == '..' || "$name" == */* || "$name" == *\\* ]]; then runinator_error FUNC001 packages.invalid_request 'artifact name must be a filename'; return 1; fi
 runinator_checkpoint || return
 root=$(jq -er '.context.request.artifact_dir' "$RUNINATOR_INPUT") || return
 mkdir -p "$root" || return
 target="$root/$name"
 (set -o noclobber; cat "$source" > "$target") || return
 size=$(wc -c < "$target")
 event=$(jq -cn --arg name "$name" --arg uri "$target" --arg mime "$mime" --argjson size "$size" '{type:"artifact",name:$name,uri:$uri,mime_type:$mime,size_bytes:$size,metadata:{}}') || return
 runinator_emit "$event" || return
 printf '%s' "$target"
}
runinator_exec() {
 local request=$1 id response events bytes
 runinator_checkpoint || return
 jq -e '.argv|type=="array" and length>0 and all(.[];type=="string" and (contains("\u0000")|not))' <<< "$request" >/dev/null || return
 events=$(jq -er '.context.request.events_jsonl_path' "$RUNINATOR_INPUT") || return
 id=$(printf '%08x%08x%08x%08x' "${BASHPID:-$$}" "$RANDOM" "$RANDOM" "$RANDOM")
 response="$(dirname "$events")/host-$id.json"
 jq -cn --arg id "$id" --argjson request "$request" '{protocol:1,kind:"host_request",id:$id,service:"process",argv:$request.argv,cwd:($request.cwd//null),environment:($request.environment//{}),remove_environment:($request.remove_environment//[])}' >&3 || return
 while [[ ! -f "$response" ]]; do runinator_checkpoint || return; sleep 0.02; done
 runinator_checkpoint || return
 bytes=$(wc -c < "$response")
 if ((bytes > 8*1024*1024)); then runinator_error FUNC001 packages.invalid_request 'host response exceeded 8 MiB'; return 1; fi
 jq -ce --arg id "$id" 'if .protocol!=1 or .kind!="host_response" or .id!=$id then error("invalid host response frame") elif has("error") then error(.error) else .result end' "$response"
 local status=$?
 rm -f "$response"
 return "$status"
}
runinator_register() {
 local name=$1 function=$2 index
 declare -F "$function" >/dev/null || return 1
 if (( ${#runinator_action_names[@]} > 0 )); then
  for index in "${runinator_action_names[@]}"; do [[ "$index" != "$name" ]] || return 1; done
 fi
 runinator_action_names+=("$name"); runinator_action_functions+=("$function")
}
runinator_run() {
 local handler=$RUNINATOR_HANDLER index function='' declaration schema input result output
 jq -e '.protocol==1 and .kind=="invoke" and (.input|type)=="object"' "$RUNINATOR_INPUT" >/dev/null || return
 for ((index=0;index<${#runinator_action_names[@]};index++)); do
  if [[ "${runinator_action_names[$index]}" == "$handler" ]]; then function=${runinator_action_functions[$index]}; break; fi
 done
 if [[ -z "$function" ]]; then runinator_error FUNC001 packages.invalid_request 'unknown export'; return 1; fi
 declaration=$(jq -ce --arg handler "$handler" '.exports[]|select(.handler==$handler)' "$RUNINATOR_PACKAGE/runinator-package.json") || return
 schema=$(jq -c '{type:"struct",fields:(.input|map({key:.name,value:({ty:.type,required:(.required//false)}+(if has("default_value") then {default_value:.default_value} else {} end))})|from_entries)}' <<< "$declaration") || return
 if ! input=$(jq -c '.input' "$RUNINATOR_INPUT" | jq -c --argjson schema "$schema" -f "$runinator_sdk_directory/validate.jq"); then runinator_error FUNC001 packages.invalid_request 'input does not match its declared type'; return 1; fi
 result=$("$function" "$input") || return
 output=$(jq -c 'if .==null then {} elif type=="object" then . else {result:.} end' <<< "$result") || return
 schema=$(jq -c '{type:"struct",fields:(.output|map({key:.name,value:{ty:.type,required:true}})|from_entries)}' <<< "$declaration") || return
 if ! jq -c --argjson schema "$schema" -f "$runinator_sdk_directory/validate.jq" <<< "$output" > "$RUNINATOR_OUTPUT"; then runinator_error FUNC007 packages.invalid_output 'result does not match its declared type'; return 1; fi
}
