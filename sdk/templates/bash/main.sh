set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/.runinator-sdk/bash/runinator.sh"
greet() {
 local name
 name=$(runinator_get_string "$1" name)
 runinator_message 'Preparing greeting'
 jq -cn --arg name "$name" '{message:("Hello "+$name)}'
}
runinator_register greet greet
runinator_run
