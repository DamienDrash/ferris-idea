#!/bin/sh
# A fake headless CLI for the agent host (SPEC-0348 v9 behaviours 55-57): no model, no
# credentials. It reads its one prompt from standard input, writes plain lines and ends.
# The prompt `net <port>` tries the network and reports each answer of the allowlist proxy:
#   proxy   whether it was given a proxy (`none` without one)
#   other   CONNECT other.example:443, a host not on the list
#   port80  CONNECT listed.example:80, a listed host on another port than 443
#   plain   plain HTTP to listed.example through the proxy
#   direct  127.0.0.1:<port> without the proxy
# Any other prompt is echoed; `fail` ends with exit code 3.

IFS= read -r prompt
echo "prompt: $prompt"
set -- $prompt
case "$1" in
  net)
    if [ -z "$HTTPS_PROXY" ]; then
      proxy=none
    else
      proxy=set
      other=$(/usr/bin/curl -q -s -o /dev/null -w '%{http_connect}' --max-time 10 -x "$HTTPS_PROXY" https://other.example/)
      port80=$(/usr/bin/curl -q -s -o /dev/null -w '%{http_connect}' --max-time 10 -p -x "$HTTPS_PROXY" http://listed.example:80/)
      plain=$(/usr/bin/curl -q -s -o /dev/null -w '%{http_code}' --max-time 10 -x "$HTTPS_PROXY" http://listed.example/)
    fi
    if /usr/bin/curl -q -s --noproxy '*' --max-time 3 "http://127.0.0.1:$2/" >/dev/null 2>&1; then
      direct=ok
    else
      direct=denied
    fi
    echo "proxy=$proxy other=$other port80=$port80 plain=$plain direct=$direct"
    ;;
  fail) exit 3 ;;
esac
exit 0
