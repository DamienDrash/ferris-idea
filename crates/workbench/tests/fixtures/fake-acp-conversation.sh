#!/bin/sh
# A fake ACP agent for the AI Chat window tests of SPEC-0363 r1b: no model, no network, no
# credentials. It acts on the prompt text:
#   steps           a thought, a plan, tool calls of several kinds with updates, a message
#   many            sixty finished read calls, one entry each
#   long            a message of forty lines
#   wait            a running tool call; the turn ends only on session/cancel
#   needs-approval  asks a permission request and reports the answer
#   error           answers the prompt with an error
#   ask-three       ends the turn with a question offering three answers (hand test 221 k)
#   links           creates notes.txt and answers with Markdown links (hand test 221 d)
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

await() {
  while IFS= read -r reply; do
    case "$reply" in
      *"$1"*) return 0 ;;
    esac
  done
  exit 0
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
        steps)
          update '{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"Where does the parser start?"}}'
          update '{"sessionUpdate":"plan","entries":[{"content":"Read the parser","status":"pending"},{"content":"Run the tests","status":"pending"}]}'
          update "{\"sessionUpdate\":\"tool_call\",\"toolCallId\":\"t1\",\"title\":\"read_file\",\"kind\":\"read\",\"status\":\"pending\",\"locations\":[{\"path\":\"$PWD/src/parser.rs\"}]}"
          update '{"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"completed"}'
          update '{"sessionUpdate":"tool_call","toolCallId":"t2","title":"shell","kind":"execute","status":"in_progress","rawInput":{"command":["cargo","test","-p","parser"]}}'
          update '{"sessionUpdate":"tool_call_update","toolCallId":"t2","status":"failed"}'
          update '{"sessionUpdate":"plan","entries":[{"content":"Read the parser","status":"completed"},{"content":"Run the tests","status":"pending"}]}'
          say "The tests fail."
          answer "$id" end_turn
          ;;
        many)
          n=1
          while [ $n -le 60 ]; do
            update "{\"sessionUpdate\":\"tool_call\",\"toolCallId\":\"m$n\",\"title\":\"read\",\"kind\":\"read\",\"status\":\"completed\",\"locations\":[{\"path\":\"src/file$n.rs\"}]}"
            n=$((n + 1))
          done
          answer "$id" end_turn
          ;;
        markdown)
          say '## Result\nIt is **done**, see [docs](https://example.com):\n- first\n- second\n```rust\nfn main() {}\n```'
          answer "$id" end_turn
          ;;
        long)
          body=""
          n=1
          while [ $n -le 40 ]; do
            body="${body}line $n of the answer\\n"
            n=$((n + 1))
          done
          say "$body"
          answer "$id" end_turn
          ;;
        wait)
          update '{"sessionUpdate":"tool_call","toolCallId":"w1","title":"sleep","kind":"execute","status":"in_progress","rawInput":{"command":"sleep 600"}}'
          await '"session/cancel"'
          answer "$id" cancelled
          ;;
        needs-approval)
          printf '{"jsonrpc":"2.0","id":900,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"a1","title":"Write notes.txt","kind":"edit"},"options":[{"optionId":"allow","name":"Allow once","kind":"allow_once"},{"optionId":"reject","name":"Reject","kind":"reject_once"}]}}\n'
          await '"id":900'
          case "$reply" in
            *'"optionId":"allow"'*) say "approved"; answer "$id" end_turn ;;
            *'"cancelled"'*) answer "$id" cancelled ;;
            *) say "rejected"; answer "$id" end_turn ;;
          esac
          ;;
        error)
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"the model is busy"}}\n' "$id"
          ;;
        ask-three)
          say "Which file name do you want?\\n[1] (Recommended) ht222.txt\\n[2] ht221-2.txt\\n[3] second.txt"
          answer "$id" end_turn
          ;;
        links)
          printf 'hello\n' > notes.txt
          say "Created [notes.txt](file://$PWD/notes.txt). See [the guide](https://example.com/guide) and [hosts](file:///etc/hosts)."
          answer "$id" end_turn
          ;;
        *) say "echo: $text"; answer "$id" end_turn ;;
      esac
      ;;
  esac
done
exit 0
