#!/bin/sh
# A fake ACP agent for the error, agent log and turn card tests of SPEC-0363 r2b: no model, no
# network, no credentials (the key below is a made-up test value). It acts on the prompt text:
#   plan   writes a coloured ERROR line with a key to standard error and answers the prompt with
#          Codex's "model not supported with a ChatGPT account" error
#   ask    ends the turn with a question
#   files  edits src/parser.rs through an edit call and creates tests/new.rs by a command
#   crash  writes an ERROR line to standard error and ends with exit code 3
#   other  echoes the prompt

update() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":%s}}\n' "$1"
}

say() {
  update "{\"sessionUpdate\":\"agent_message_chunk\",\"content\":{\"type\":\"text\",\"text\":\"$1\"}}"
}

answer() {
  printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"%s"}}\n' "$1" "$2"
}

while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[]}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1"}}\n' "$id"
      ;;
    *'"method":"session/prompt"'*)
      text=$(printf '%s' "$line" | sed -n 's/.*"text":"\([^"]*\)".*/\1/p')
      case "$text" in
        plan)
          printf '\033[2m2026-12-02T10:15:03Z\033[0m \033[31mERROR\033[0m codex_core::client: request failed with key sk-FAKEFAKEFAKEFAKEFAKEFAKE\n' >&2
          sleep 0.2
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32603,"message":"{\\"type\\":\\"error\\",\\"status\\":400,\\"error\\":{\\"message\\":\\"The %sgpt-6.2-sol%s model is not supported when using Codex with a ChatGPT account.\\"}}"}}\n' "$id" "'" "'"
          ;;
        ask)
          say "Which file should I change?"
          answer "$id" end_turn
          ;;
        files)
          update "{\"sessionUpdate\":\"tool_call\",\"toolCallId\":\"e1\",\"title\":\"edit\",\"kind\":\"edit\",\"status\":\"completed\",\"locations\":[{\"path\":\"$PWD/src/parser.rs\"}]}"
          printf 'pub fn parse() {}\npub fn list() {}\n' > src/parser.rs
          update '{"sessionUpdate":"tool_call","toolCallId":"x1","title":"shell","kind":"execute","status":"completed","rawInput":{"command":"touch tests/new.rs"}}'
          mkdir -p tests
          printf '#[test]\nfn new() {}\n' > tests/new.rs
          say "Done."
          answer "$id" end_turn
          ;;
        crash)
          printf '\033[31mERROR\033[0m codex_core::config: config file is broken. Fix it\n' >&2
          sleep 0.2
          exit 3
          ;;
        *) say "echo: $text"; answer "$id" end_turn ;;
      esac
      ;;
  esac
done
exit 0
