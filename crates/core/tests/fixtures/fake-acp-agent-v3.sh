#!/bin/sh
# A fake ACP agent for SPEC-0348 v3 (modes, models, signing in, MCP servers): no model, no
# network, no credentials. The session opens only after `authenticate` with method `browser`;
# then it offers the modes `ask` and `code` and the models `small` and `large`, reports whether
# the host passed an MCP server named `ferris-idea`, and echoes prompts. The prompt `which-model`
# sends the models notice of the Claude Agent's adapter (SPEC-0368 behaviour 30).

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

signed=no
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[{"id":"browser","name":"Sign in with the browser","description":"opens the provider page"}]}}\n' "$id"
      ;;
    *'"method":"authenticate"'*)
      signed=yes
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      if [ "$signed" = no ]; then
        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"Authentication required"}}\n' "$id"
      else
        printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1","modes":{"currentModeId":"ask","availableModes":[{"id":"ask","name":"Ask"},{"id":"code","name":"Code"}]},"models":{"currentModelId":"small","availableModels":[{"modelId":"small","name":"Small"},{"modelId":"large","name":"Large"}]}}}\n' "$id"
        case "$line" in
          *'"name":"ferris-idea"'*) say "mcp:ferris-idea" ;;
          *) say "mcp:none" ;;
        esac
      fi
      ;;
    *'"method":"session/set_mode"'*)
      mode=$(printf '%s' "$line" | sed -n 's/.*"modeId":"\([^"]*\)".*/\1/p')
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"current_mode_update","currentModeId":"%s"}}}\n' "$mode"
      ;;
    *'"method":"session/set_model"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"session/prompt"'*)
      text=$(printf '%s' "$line" | sed -n 's/.*"text":"\([^"]*\)".*/\1/p')
      if [ "$text" = "which-model" ]; then
        # The models notice of the Claude Agent's adapter (SPEC-0368 behaviour 30): another
        # session's first, then this session's with a control code in its header.
        printf '{"jsonrpc":"2.0","method":"_ferris-idea/model","params":{"sessionId":"s9","modelChosen":"x","modelUsed":"y","header":"other","warning":false}}\n'
        printf '{"jsonrpc":"2.0","method":"_ferris-idea/model","params":{"sessionId":"s1","modelChosen":"large","modelUsed":"large-2","header":"\\u001b[31mlarge-2 · chosen: large","warning":true}}\n'
      fi
      if [ "$text" = "my-usage" ]; then
        # The usage notice of the Claude Agent's adapter (SPEC-0368 behaviour 29): another
        # session's after this session's own.
        printf '{"jsonrpc":"2.0","method":"_ferris-idea/usage","params":{"sessionId":"s1","models":[{"model":"large-2","input_tokens":12345,"output_tokens":512,"cost_micros":12300,"billed":false}],"limits":[{"window":"seven_day","status":"allowed_warning","used_percent":73,"resets_at":1766930400}],"extra_usage":false}}\n'
        printf '{"jsonrpc":"2.0","method":"_ferris-idea/usage","params":{"sessionId":"s9","models":[{"model":"other"}],"limits":[{"window":"other","status":"rejected"}]}}\n'
      fi
      say "echo: $text"
      printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
      ;;
    *'"method":"session/cancel"'*) ;;
  esac
done
