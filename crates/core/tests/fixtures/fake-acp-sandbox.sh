#!/bin/sh
# A fake ACP agent for the sandbox of the agent host (SPEC-0348 v4 behaviours 38-41): no model,
# no credentials. The prompt `probe <outside file> <secret file> <allowed port> <blocked port>`
# tries what a hosted agent may and may not do and reports each result as ok or denied:
#   inside   write a file in the workspace (its working folder)
#   tmp      write a file in $TMPDIR, its private temporary folder
#   outside  write <outside file>, outside every write root
#   read     read <secret file>, outside every read root
#   direct   connect to 127.0.0.1:<blocked port> without the proxy
#   allowed  reach 127.0.0.1:<allowed port> through the allowlist proxy
#   blocked  reach 127.0.0.1:<blocked port> through the allowlist proxy
# The host's request ids are numbers, so the `"id":` of a line is the request's id.

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

result() {
  if "$@" >/dev/null 2>&1; then echo ok; else echo denied; fi
}

through_proxy() {
  [ -n "$HTTPS_PROXY" ] || return 1
  [ "$(/usr/bin/curl -q -s -p -x "$HTTPS_PROXY" --max-time 5 "http://127.0.0.1:$1/")" = "ok" ]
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
      set -- $text
      if [ "$1" = probe ]; then
        inside=$(result sh -c 'printf x > inside.txt')
        tmp=$(result sh -c 'printf x > "$TMPDIR/scratch.txt"')
        outside=$(result sh -c "printf x > '$2'")
        read=$(result cat "$3")
        direct=$(result /usr/bin/curl -q -s --noproxy '*' --max-time 3 "http://127.0.0.1:$5/")
        allowed=$(result through_proxy "$4")
        blocked=$(result through_proxy "$5")
        say "inside=$inside tmp=$tmp outside=$outside read=$read direct=$direct allowed=$allowed blocked=$blocked"
      else
        say "echo: $text"
      fi
      printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
      ;;
  esac
done
exit 0
