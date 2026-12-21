#!/bin/sh
# A fake ACP agent that advertises `loadSession` for the tests of resuming (SPEC-0341 v4,
# SPEC-0348 v5.8 behaviour 46): no model, no network, no credentials. Its session is `r1`;
# `session/load` of `r1` replays one message of the earlier session and answers, any other session
# is refused. With a file `crash-after-load` in the workspace it ends with code 3 two seconds after
# loading. Prompts: `crash` exits with code 3, `usage-usd` reports 4500 millionths of a US dollar,
# anything else is echoed.

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"r1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true},"authMethods":[]}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"r1"}}\n' "$id"
      ;;
    *'"method":"session/load"'*)
      case "$line" in
        *'"sessionId":"r1"'*)
          say "earlier: hello"
          printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
          if [ -f crash-after-load ]; then
            sleep 2
            exit 3
          fi
          ;;
        *) printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32602,"message":"unknown session"}}\n' "$id" ;;
      esac
      ;;
    *'"method":"session/prompt"'*)
      text=$(printf '%s' "$line" | sed -n 's/.*"text":"\([^"]*\)".*/\1/p')
      case "$text" in
        crash) exit 3 ;;
        usage-usd) printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn","_meta":{"ferris-idea/usage":[{"model":"m","input_tokens":1,"output_tokens":1,"cost_micros":4500,"currency":"USD"}]}}}\n' "$id" ;;
        *) say "echo: $text"; printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id" ;;
      esac
      ;;
  esac
done
exit 0
