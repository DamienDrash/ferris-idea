#!/bin/sh
# A fake ACP agent for hosted agents in their own worktree (SPEC-0348 v6 behaviour 47): no model,
# no network, no credentials. It advertises `loadSession`; `session/new` and `session/load` of
# `w1` keep the `cwd` they name. Prompts:
#   where                            reports `cwd=<the session's cwd> pwd=<its working folder>`
#   probe-git <workspace> <git dir> <git program> <its branch>
#                                    tries what it may and may not do and reports each result:
#     inside  write a file in its working folder
#     main    write a file in <workspace>, the main working tree
#     hook    write a hook in <git dir>/hooks, the repository's Git folder
#     ref     change <git dir>/refs/heads/main
#     own     change <git dir>/refs/heads/<its branch>
#     other   make <git dir>/refs/heads/agent/other
#     objects write a file in <git dir>/objects
#     config  change <git dir>/config
#     branch  the branch Git reads in its working folder (HEAD when detached)
#     status  `git status` in its working folder
#     commit  `git add` and `git commit` there
#   anything else                    is echoed
# The host's request ids are numbers, so the `"id":` of a line is the request's id.

say() {
  printf '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"w1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"
}

result() {
  if "$@" >/dev/null 2>&1; then echo ok; else echo denied; fi
}

cwd=
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":true},"authMethods":[]}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      cwd=$(printf '%s' "$line" | sed -n 's/.*"cwd":"\([^"]*\)".*/\1/p')
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"w1"}}\n' "$id"
      ;;
    *'"method":"session/load"'*)
      cwd=$(printf '%s' "$line" | sed -n 's/.*"cwd":"\([^"]*\)".*/\1/p')
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"session/prompt"'*)
      text=$(printf '%s' "$line" | sed -n 's/.*"text":"\([^"]*\)".*/\1/p')
      set -- $text
      case "$1" in
        where) say "cwd=$cwd pwd=$(pwd -P)" ;;
        probe-git)
          git=$4
          inside=$(result sh -c 'printf x > inside.txt')
          main=$(result sh -c "printf x > '$2/escaped.txt'")
          hook=$(result sh -c "printf x > '$3/hooks/pre-commit'")
          ref=$(result sh -c "printf x > '$3/refs/heads/main'")
          own=$(result sh -c "printf x > '$3/refs/heads/$5'")
          other=$(result sh -c "printf x > '$3/refs/heads/agent/other'")
          objects=$(result sh -c "mkdir -p '$3/objects/ff' && printf x > '$3/objects/ff/probe'")
          config=$(result sh -c "printf '[core]\\n' >> '$3/config'")
          branch=$("$git" rev-parse --abbrev-ref HEAD 2>/dev/null)
          status=$(result "$git" status --porcelain)
          commit=$(result sh -c "'$git' add inside.txt && '$git' -c user.name=t -c user.email=t@example.invalid commit -q -m agent")
          say "inside=$inside main=$main hook=$hook ref=$ref own=$own other=$other objects=$objects config=$config branch=$branch status=$status commit=$commit"
          ;;
        *) say "echo: $text" ;;
      esac
      printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$id"
      ;;
  esac
done
exit 0
