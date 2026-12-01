#!/bin/sh
# A fake ACP agent for SPEC-0357 v4 (hand test 220): no model, no network, no credentials. Like
# Codex through codex-acp it opens its session only after a sign-in, answers the failed session
# with a JSON error object and a Rust debug suffix, starts in its mode "Full Access", answers the
# prompt `fail` with such an error and the prompt `models` with a raw model list.

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

signed=no
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[{"id":"browser","name":"Log in with the browser"},{"id":"key","name":"API key"}]}}\n' "$id"
      ;;
    *'"method":"authenticate"'*)
      signed=yes
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      if [ "$signed" = no ]; then
        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"{\\"type\\":\\"error\\",\\"error\\":{\\"message\\":\\"API key is missing\\"}} Some(Other)"}}\n' "$id"
      else
        printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1","modes":{"currentModeId":"full-access","availableModes":[{"id":"read-only","name":"Read Only"},{"id":"auto","name":"Default"},{"id":"full-access","name":"Full Access"}]}}}\n' "$id"
      fi
      ;;
    *'"method":"session/set_mode"'*)
      mode=$(printf '%s' "$line" | sed -n 's/.*"modeId":"\([^"]*\)".*/\1/p')
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"current_mode_update","currentModeId":"%s"}}}\n' "$mode"
      ;;
    *'"method":"session/prompt"'*)
      case "$line" in
        *'"text":"fail'*)
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32603,"message":"{\\"type\\":\\"error\\",\\"status\\":400,\\"error\\":{\\"message\\":\\"model_not_in_accessible_catalog\\"}} Some(Other)"}}\n' "$id"
          ;;
        *'"text":"models'*)
          say 'models: {\"availableModels\":[{\"modelId\":\"m1\"},{\"modelId\":\"m2\"},{\"modelId\":\"m3\"},{\"modelId\":\"m4\"},{\"modelId\":\"m5\"},{\"modelId\":\"m6\"},{\"modelId\":\"m7\"}]}'
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
          ;;
        *)
          say "done"
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
          ;;
      esac
      ;;
    *'"method":"session/cancel"'*) ;;
  esac
done
