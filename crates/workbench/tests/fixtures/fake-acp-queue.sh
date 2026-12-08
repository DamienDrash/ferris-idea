#!/bin/sh
# A fake ACP agent for the prompt queue tests of SPEC-0363 r3b: no model, no network, no
# credentials. Every prompt's text is appended to prompts.log in the working folder, in the order
# the agent got them. It acts on the prompt text:
#   hold            a running tool call; the turn ends when the file `release` appears (then it
#                   is removed), or stopped on session/cancel
#   needs-approval  asks a permission request; the turn ends after the answer
#   anything else   echoes the prompt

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
      printf '%s\n' "$text" >> prompts.log
      case "$text" in
        hold)
          update '{"sessionUpdate":"tool_call","toolCallId":"h1","title":"build","kind":"execute","status":"in_progress","rawInput":{"command":"cargo build"}}'
          # Never outlives the test by more than 60 s; the host kills it when it stops the agent.
          # (No signal to the parent to see whether it is gone: the sandbox allows none outside.)
          deadline=$(($(date +%s) + 60))
          while :; do
            [ "$(date +%s)" -lt "$deadline" ] || exit 0
            if [ -f release ]; then
              rm -f release
              update '{"sessionUpdate":"tool_call_update","toolCallId":"h1","status":"completed"}'
              answer "$id" end_turn
              break
            fi
            # A cancel ends the turn at once.
            if IFS= read -t 1 -r reply 2>/dev/null; then
              case "$reply" in
                *'"session/cancel"'*) answer "$id" cancelled; break ;;
              esac
            fi
            sleep 0.05
          done
          ;;
        needs-approval)
          printf '{"jsonrpc":"2.0","id":900,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"a1","title":"Write notes.txt","kind":"edit"},"options":[{"optionId":"allow","name":"Allow once","kind":"allow_once"},{"optionId":"reject","name":"Reject","kind":"reject_once"}]}}\n'
          while IFS= read -r reply; do
            case "$reply" in
              *'"id":900'*) break ;;
            esac
          done
          case "$reply" in
            *'"optionId":"allow"'*) say "approved"; answer "$id" end_turn ;;
            *'"cancelled"'*) answer "$id" cancelled ;;
            *) say "rejected"; answer "$id" end_turn ;;
          esac
          ;;
        *) say "echo: $text"; answer "$id" end_turn ;;
      esac
      ;;
  esac
done
exit 0
