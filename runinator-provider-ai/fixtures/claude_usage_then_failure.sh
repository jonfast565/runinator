#!/bin/sh
# Stands in for the Claude CLI reporting usage on an attempt that then fails, so the provider can
# be checked for emitting terminal usage before it surfaces the exit code.
#
# This lives on disk rather than being written by the test. Creating an executable and running it
# in the same process races: a sibling thread that forks between the create and the exec inherits
# the still-open write descriptor, and Linux answers exec on a file open for writing with ETXTBSY.
printf '%s\n' '{"usage":{"input_tokens":7,"output_tokens":2},"total_cost_usd":0.000009}'
exit 1
