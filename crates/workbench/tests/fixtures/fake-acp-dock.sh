#!/bin/sh
# A fake ACP agent for the request dock tests of SPEC-0363 r2: no model, no network, no
# credentials. Started with the argument `yes` it is signed in; else it opens its session only
# after a sign-in: method `browser` waits until the file
# `.signed` exists in its folder, `refused` fails, `key` succeeds at once. Then it acts on the
# prompt text:
#   edit       a request to edit src/parser.rs with a diff of 300 lines; its options carry the
#              agent's own labels and a standing approval
#   command    a request to run `rm -r target`
#   two        two requests at once; with the file `.third` a third one follows
#   many       two hundred finished read calls
#   anything   echoes the prompt
# Every answer is reported as a message: "answered <request>: <optionId>".

update() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":%s}}\n' "$1"
}

say() {
  update "{\"sessionUpdate\":\"agent_message_chunk\",\"content\":{\"type\":\"text\",\"text\":\"$1\"}}"
}

options='[{"optionId":"yes","name":"Approve","kind":"allow_once"},{"optionId":"always","name":"Always","kind":"allow_always"},{"optionId":"no","name":"Deny","kind":"reject_once"}]'

ask() {
  printf '{"jsonrpc":"2.0","id":%s,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":%s,"options":%s}}\n' "$1" "$2" "$options"
}

await() {
  while IFS= read -r reply; do
    case "$reply" in
      *"\"id\":$1,"*)
        opt=$(printf '%s' "$reply" | sed -n 's/.*"optionId":"\([^"]*\)".*/\1/p')
        say "answered $1: ${opt:-cancelled}"
        return 0
        ;;
    esac
  done
  exit 0
}

signed=${1:-no}
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[{"id":"browser","name":"Log in with the browser","description":"Opens your browser on the sign-in page"},{"id":"refused","name":"Company account"},{"id":"key","name":"API key"},{"id":"device","name":"Device code"}]}}\n' "$id"
      ;;
    *'"method":"authenticate"'*)
      case "$line" in
        *'"refused"'*)
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"the sign-in page was closed"}}\n' "$id"
          ;;
        *'"browser"'*)
          # Inside the sandbox `open` is Ferris IDEA's stand-in (SPEC-0348 behaviour 44).
          open 'https://example.test/sign-in?state=1' >/dev/null 2>&1
          while [ ! -f .signed ]; do sleep 0.1; done
          signed=yes
          printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
          ;;
        *)
          signed=yes
          printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
          ;;
      esac
      ;;
    *'"method":"session/new"'*)
      if [ "$signed" = no ]; then
        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"Authentication required"}}\n' "$id"
      else
        printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1"}}\n' "$id"
      fi
      ;;
    *'"method":"session/prompt"'*)
      text=$(printf '%s' "$line" | sed -n 's/.*"text":"\([^"]*\)".*/\1/p')
      case "$text" in
        edit)
          old=""
          new=""
          n=1
          while [ $n -le 150 ]; do
            old="${old}old line $n\\n"
            new="${new}new line $n\\n"
            n=$((n + 1))
          done
          ask 901 "{\"toolCallId\":\"e1\",\"title\":\"Write the parser\",\"kind\":\"edit\",\"content\":[{\"type\":\"diff\",\"path\":\"src/parser.rs\",\"oldText\":\"$old\",\"newText\":\"$new\"}]}"
          await 901
          ;;
        command)
          ask 902 '{"toolCallId":"c1","title":"Clean up","kind":"execute","rawInput":{"command":["rm","-r","target"]}}'
          await 902
          ;;
        two)
          ask 903 '{"toolCallId":"t1","title":"First step","kind":"execute","rawInput":{"command":"cargo test -p parser"}}'
          ask 904 '{"toolCallId":"t2","title":"Second step","kind":"execute","rawInput":{"command":"cargo build"}}'
          while [ ! -f .third ]; do sleep 0.1; done
          ask 905 '{"toolCallId":"t3","title":"Third step","kind":"execute","rawInput":{"command":"cargo doc"}}'
          left=3
          while [ $left -gt 0 ] && IFS= read -r reply; do
            case "$reply" in
              *'"id":90'[345]','*)
                n=$(printf '%s' "$reply" | sed -n 's/.*"id":\(90[345]\),.*/\1/p')
                opt=$(printf '%s' "$reply" | sed -n 's/.*"optionId":"\([^"]*\)".*/\1/p')
                say "answered $n: ${opt:-cancelled}"
                left=$((left - 1))
                ;;
            esac
          done
          ;;
        many)
          n=1
          while [ $n -le 200 ]; do
            update "{\"sessionUpdate\":\"tool_call\",\"toolCallId\":\"m$n\",\"title\":\"read\",\"kind\":\"read\",\"status\":\"completed\",\"locations\":[{\"path\":\"src/file$n.rs\"}]}"
            n=$((n + 1))
          done
          ;;
        *) say "echo: $text" ;;
      esac
      printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
      ;;
  esac
done
exit 0
