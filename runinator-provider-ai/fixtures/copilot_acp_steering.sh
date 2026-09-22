#!/bin/sh

prompts=0
while IFS= read -r line; do
    case "$line" in
        *'"method":"initialize"'*)
            printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
            ;;
        *'"method":"session/new"'*)
            printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"fixture-session"}}'
            ;;
        *'"method":"session/cancel"'*)
            printf '%s\n' '{"jsonrpc":"2.0","id":10,"result":{"stopReason":"cancelled"}}'
            ;;
        *'"method":"session/prompt"'*)
            prompts=$((prompts + 1))
            if [ "$prompts" -gt 1 ]; then
                printf '%s\n' '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"fixture-session","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"steered response"}}}}'
                printf '%s\n' '{"jsonrpc":"2.0","id":11,"result":{"stopReason":"end_turn"}}'
            fi
            ;;
    esac
done
