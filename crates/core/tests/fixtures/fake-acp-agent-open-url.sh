#!/bin/sh
# A fake ACP agent for SPEC-0348 v5.3 behaviour 44 (a sign-in that opens the browser inside the
# sandbox): no model, no network, no account. Its one sign-in method `browser` calls `open` from
# its PATH, as agents do, with a file address and with a web address, waits, then signs in. After
# the session is open, a prompt calls `open` once more (outside a sign-in).

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

signed=no
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[{"id":"browser","name":"Sign in with the browser"}]}}\n' "$id"
      ;;
    *'"method":"authenticate"'*)
      open 'file:///etc/passwd' >/dev/null 2>&1
      open 'https://example.test/sign-in?state=1&redirect_uri=http%3A%2F%2Flocalhost%3A1%2Fcb' >/dev/null 2>&1
      sleep 3
      signed=yes
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      if [ "$signed" = yes ]; then
        printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1"}}\n' "$id"
      else
        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"sign in first"}}\n' "$id"
      fi
      ;;
    *'"method":"session/prompt"'*)
      open 'https://example.test/after' >/dev/null 2>&1
      say "open is $(command -v open)"
      printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
      ;;
    *'"method":"session/cancel"'*) ;;
  esac
done
