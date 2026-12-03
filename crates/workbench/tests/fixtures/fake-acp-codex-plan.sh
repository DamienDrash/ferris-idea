#!/bin/sh
# A fake ACP agent for SPEC-0357 v4.1 (hand test 220 repeated with Ferris IDEA 1.5.1 and codex-acp
# 0.16.0): no model, no network, no credentials. Like Codex through codex-acp it offers modes but
# no list of models, writes coloured Rust log lines with JSON to stderr, answers the prompt
# `fail` with Codex's error for a model the plan does not include, the prompt `long` with forty
# lines, and the prompt `badjson` with a long error that ends "line 30 column 25".

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

log() {
  printf '\033[2m2026-12-01T20:15:03.123456Z\033[0m \033[31mERROR\033[0m \033[2mcodex_acp::thread\033[0m\033[2m:\033[0m %s\n' "$1" >&2
}

while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[]}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      log 'models: {"error":{"code":"model_list_unavailable","message":"no model list for this account"}}'
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1","modes":{"currentModeId":"auto","availableModes":[{"id":"read-only","name":"Read Only"},{"id":"auto","name":"Default"},{"id":"full-access","name":"Full Access"}]}}}\n' "$id"
      ;;
    *'"method":"session/set_mode"'*)
      mode=$(printf '%s' "$line" | sed -n 's/.*"modeId":"\([^"]*\)".*/\1/p')
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"current_mode_update","currentModeId":"%s"}}}\n' "$mode"
      ;;
    *'"method":"session/prompt"'*)
      case "$line" in
        *'"text":"fail'*)
          log "turn failed: {\"error\":{\"message\":\"The 'gpt-6.2-sol' model is not supported when using Codex with a ChatGPT account.\"}}"
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32603,"message":"{\\"type\\":\\"error\\",\\"status\\":400,\\"error\\":{\\"code\\":\\"model_not_in_accessible_catalog\\",\\"message\\":\\"The %sgpt-6.2-sol%s model is not supported when using Codex with a ChatGPT account.\\"}} Some(Other)"}}\n' "$id" "'" "'"
          ;;
        *'"text":"long'*)
          i=1
          text=''
          while [ "$i" -le 40 ]; do
            text="${text}line $i of the answer\\n"
            i=$((i + 1))
          done
          say "$text"
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
          ;;
        *'"text":"badjson'*)
          words='the configuration of the agent could not be read; it names a model, a provider, a profile, a sandbox and an approval policy, and one of them is not what the agent expects'
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32603,"message":"%s %s: expected value at line 30 column 25"}}\n' "$id" "$words" "$words"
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
