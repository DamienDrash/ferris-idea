#!/bin/sh
# A fake ACP agent for the overview's window tests (SPEC-0392): no model, no network, no
# credentials. On any prompt it asks to run the command in `command.json` of its folder (a JSON
# string or list), one request after the other for each prompt, and reports the answer as a
# message: "answered <request>: <optionId>". The prompt `edit` asks to edit notes.txt.

update() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":%s}}\n' "$1"
}

ask() {
  printf '{"jsonrpc":"2.0","id":%s,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":%s,"options":[{"optionId":"yes","name":"Approve","kind":"allow_once"},{"optionId":"always","name":"Always","kind":"allow_always"},{"optionId":"no","name":"Deny","kind":"reject_once"}]}}\n' "$1" "$2"
}

n=900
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
      n=$((n + 1))
      case "$line" in
        *'"text":"edit"'*)
          ask $n '{"toolCallId":"e1","title":"Write the notes","kind":"edit","content":[{"type":"diff","path":"notes.txt","oldText":"hello\n","newText":"bye\n"}]}'
          ;;
        *)
          ask $n "{\"toolCallId\":\"c$n\",\"title\":\"Clean up\",\"kind\":\"execute\",\"rawInput\":{\"command\":$(cat command.json)}}"
          ;;
      esac
      while IFS= read -r reply; do
        case "$reply" in
          *"\"id\":$n,"*)
            opt=$(printf '%s' "$reply" | sed -n 's/.*"optionId":"\([^"]*\)".*/\1/p')
            update "{\"sessionUpdate\":\"agent_message_chunk\",\"content\":{\"type\":\"text\",\"text\":\"answered $n: ${opt:-cancelled}\"}}"
            break
            ;;
        esac
      done
      printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
      ;;
  esac
done
exit 0
