#!/bin/sh
# A fake ACP agent for the tests of the agent host (SPEC-0348): no model, no network, no
# credentials. It answers the host's requests line by line and acts on the prompt text:
#   needs-approval  asks a permission request and reports the answer
#   max-tokens      ends the turn with stop reason max_tokens
#   ask-question    asks through its own question tool, as Antigravity does, and ends the turn
#   fs              asks the host for fs/read_text_file and reports whether it was refused
#   env-of <NAME>   reports whether the variable NAME of the test process reached it
#   claude-token    says whether CLAUDE_CODE_OAUTH_TOKEN reached it (never its value)
#   vault-env       prints API_TOKEN as it is and in hex (a dummy value from the vault's tests)
#   claude-env      prints CLAUDE_CODE_EXECUTABLE and whether ANTHROPIC_BASE_URL reached it
#   session-env     prints its runtime folder, CARGO_TARGET_DIR, test database, DATABASE_URL and
#                   whether PGHOST reached it (SPEC-0365 v3)
#   db-write        appends bytes to its test database
#   shared-config   reports what of the project's shared agent configuration came with the prompt
#   usage           ends the turn with its use per model in `_meta` (`ferris-idea/usage`)
#   usage-usd       ends the turn reporting 4500 millionths of a US dollar in one entry
#   write-and-pay   writes notes.txt in its working folder, then ends as usage-usd
#   garbage         writes a line that is no JSON-RPC and leaves the turn open
#   hang            leaves the turn open without a sign of progress until `session/cancel`
#   crash           exits with code 3
#   link-calls      runs the Ferris IDEA server the host offered it in session/new, with its
#                   arguments (the link of SPEC-0349 v3), sends it each line of link-calls.jsonl of
#                   its working folder as a tools/call, one after the other, and writes the
#                   server's output to link-out.jsonl there
#   anything else   echoes the prompt
# The host's request ids are numbers and no other key of its requests is named `id`, so the
# `"id":` of a line is the request's id.

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

answer() {
  printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"%s"}}\n' "$1" "$2"
}

# Reads lines until one carries `"id":<n>` and leaves it in $reply.
await() {
  while IFS= read -r reply; do
    case "$reply" in
      *"\"id\":$1,"* | *"\"id\":$1}"*) return 0 ;;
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
      offered=$line
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1"}}\n' "$id"
      ;;
    *'"method":"session/prompt"'*)
      text=$(printf '%s' "$line" | sed -n 's/.*"text":"\([^"]*\)".*/\1/p')
      case "$text" in
        needs-approval)
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","toolCallId":"t1","title":"Write notes.txt","kind":"edit","status":"pending"}}}\n'
          printf '{"jsonrpc":"2.0","id":900,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"t1","title":"Write notes.txt","kind":"edit"},"options":[{"optionId":"allow","name":"Allow once","kind":"allow_once"},{"optionId":"always","name":"Always allow","kind":"allow_always"},{"optionId":"reject","name":"Reject","kind":"reject_once"}]}}\n'
          await 900
          case "$reply" in
            *'"optionId":"allow"'*) say "approved"; answer "$id" end_turn ;;
            *'"cancelled"'*) answer "$id" cancelled ;;
            *) say "rejected"; answer "$id" end_turn ;;
          esac
          ;;
        write-files)
          printf 'hello\n' > notes.txt
          printf '\000\001' > Built.class
          say "wrote"; answer "$id" end_turn
          ;;
        edit-twice)
          printf '{"jsonrpc":"2.0","id":902,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"t2","title":"Edit notes.txt","kind":"edit","content":[{"type":"diff","path":"notes.txt","oldText":"hello\\n","newText":"hello world\\n"}]},"options":[{"optionId":"allow","name":"Allow once","kind":"allow_once"},{"optionId":"reject","name":"Reject","kind":"reject_once"}]}}\n'
          await 902
          printf '{"jsonrpc":"2.0","id":903,"method":"session/request_permission","params":{"sessionId":"s1","toolCall":{"toolCallId":"t3","title":"Edit notes.txt again","kind":"edit","content":[{"type":"diff","path":"notes.txt","oldText":"hello\\n","newText":"hi\\n"}]},"options":[{"optionId":"allow","name":"Allow once","kind":"allow_once"},{"optionId":"reject","name":"Reject","kind":"reject_once"}]}}\n'
          await 903
          say "asked twice"; answer "$id" end_turn
          ;;
        max-tokens) say "partial"; answer "$id" max_tokens ;;
        run-tool)
          # A made-up credential, put together at run time so no token-shaped text is in this file.
          fake="not-a-real-""credential-""value"
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","toolCallId":"t5","title":"Run curl","kind":"execute","status":"pending","rawInput":{"command":["curl","-H","Authorization: %s %s"]}}}}\n' "Bearer" "$fake"
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call_update","toolCallId":"t5","status":"completed"}}}\n'
          say "ran"; answer "$id" end_turn
          ;;
        calls-then-hang)
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","toolCallId":"t7","title":"Edit a.txt","kind":"edit","status":"completed","locations":[{"path":"a.txt"}]}}}\n'
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","toolCallId":"t8","title":"Edit b.txt","kind":"edit","status":"completed","locations":[{"path":"b.txt"}]}}}\n'
          while IFS= read -r reply; do
            case "$reply" in *'"session/cancel"'*) answer "$id" cancelled; break ;; esac
          done
          ;;
        ask-question)
          printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","toolCallId":"q1","title":"Run ask_question","kind":"other","status":"pending","rawInput":{"questions":[{"options":["a.txt","b.txt"],"question":"Which file name?"}]}}}}\n'
          say "Which file name do you want?\\n- [1] a.txt\\n- [2] b.txt\\n"
          answer "$id" end_turn
          ;;
        fs)
          printf '{"jsonrpc":"2.0","id":901,"method":"fs/read_text_file","params":{"sessionId":"s1","path":"/etc/hosts"}}\n'
          await 901
          case "$reply" in
            *'"error"'*) say "fs-refused" ;;
            *) say "fs-served" ;;
          esac
          answer "$id" end_turn
          ;;
        env-of\ *)
          name=${text#env-of }
          case "$name" in
            '' | [0-9]* | *[!A-Za-z0-9_]*) say "no variable name" ;;
            *) eval "v=\${$name+set}"; say "$name=${v:-unset}" ;;
          esac
          answer "$id" end_turn
          ;;
        session-env)
          say "dir=${FERRIS_IDEA_SESSION_DIR:-unset} target=${CARGO_TARGET_DIR:-unset} db=${FERRIS_IDEA_TEST_DATABASE:-unset} url=${DATABASE_URL:-unset} pg=${PGHOST:+set}"
          answer "$id" end_turn
          ;;
        db-write)
          if printf changed >> "$FERRIS_IDEA_TEST_DATABASE"; then say "db-written"; else say "db-denied"; fi
          answer "$id" end_turn
          ;;
        claude-env)
          say "claude=${CLAUDE_CODE_EXECUTABLE:-unset} base=${ANTHROPIC_BASE_URL:+set}"
          answer "$id" end_turn
          ;;
        claude-token)
          say "token=${CLAUDE_CODE_OAUTH_TOKEN:+set}"
          answer "$id" end_turn
          ;;
        vault-env)
          say "got ${API_TOKEN:-unset} as hex $(printf %s "${API_TOKEN:-}" | od -An -tx1 | tr -d ' \n')"
          answer "$id" end_turn
          ;;
        shared-config)
          r=no; s=no; k=no; h=no
          case "$line" in *frobnicate*) r=yes ;; esac
          case "$line" in *release-notes*) s=yes ;; esac
          case "$line" in *ghp_*) k=leaked ;; esac
          case "$line" in *hook-ran*) h=passed ;; esac
          say "rules=$r skills=$s ghp=$k hook=$h"
          answer "$id" end_turn
          ;;
        usage)
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn","_meta":{"ferris-idea/usage":[{"model":"claude-sonnet-5-5","input_tokens":12,"output_tokens":3,"cost_micros":4500,"currency":"USD","estimate":false,"billed":false},{"model":"x\\u0007 <b>","input_tokens":1,"output_tokens":2,"cost_micros":9,"currency":"dollars","billed":true},7]}}}\n' "$id"
          ;;
        usage-usd)
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn","_meta":{"ferris-idea/usage":[{"model":"m","input_tokens":1,"output_tokens":1,"cost_micros":4500,"currency":"USD"}]}}}\n' "$id"
          ;;
        write-and-pay)
          printf 'hello\n' > notes.txt
          printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn","_meta":{"ferris-idea/usage":[{"model":"m","input_tokens":1,"output_tokens":1,"cost_micros":4500,"currency":"USD"}]}}}\n' "$id"
          ;;
        garbage) echo "this is not json" ;;
        hang)
          while IFS= read -r reply; do
            case "$reply" in *'"session/cancel"'*) answer "$id" cancelled; break ;; esac
          done
          ;;
        crash) exit 3 ;;
        link-calls)
          cmd=$(printf '%s' "$offered" | sed -n 's/.*"command":"\([^"]*\)".*/\1/p')
          args=$(printf '%s' "$offered" | sed -n 's/.*"args":\[\([^]]*\)\].*/\1/p' | tr -d '"' | tr ',' ' ')
          : > link-out.jsonl
          n=1
          {
            printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fake-agent","version":"0"}}}\n'
            printf '{"jsonrpc":"2.0","method":"notifications/initialized"}\n'
            while IFS= read -r call; do
              n=$((n + 1))
              printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":%s}\n' "$n" "$call"
              # One call at a time: the next goes once this one is answered (at most 60 s).
              i=0
              until grep -q "\"id\":$n," link-out.jsonl || [ $i -ge 600 ]; do
                sleep 0.1
                i=$((i + 1))
              done
            done < link-calls.jsonl
          } | $cmd $args > link-out.jsonl 2>/dev/null
          say "link-calls done"; answer "$id" end_turn
          ;;
        *) say "echo: $text"; answer "$id" end_turn ;;
      esac
      ;;
  esac
done
exit 0
