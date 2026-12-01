#!/bin/sh
# A fake ACP agent for SPEC-0348 v3.1 (the outcome of a sign-in): no model, no network, no
# account, no credentials. It offers three ways to sign in:
#   refused  `authenticate` answers an error;
#   limited  `authenticate` succeeds, but `session/new` still fails (an account the agent does
#            not serve);
#   browser  `authenticate` succeeds after a second (the person signs in on a page), then the
#            session opens.

signed=no
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":false},"authMethods":[{"id":"refused","name":"Refused sign-in"},{"id":"limited","name":"Limited account"},{"id":"browser","name":"Sign in with the browser"}]}}\n' "$id"
      ;;
    *'"method":"authenticate"'*'"methodId":"refused"'*)
      printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"the sign-in page was closed"}}\n' "$id"
      ;;
    *'"method":"authenticate"'*'"methodId":"limited"'*)
      signed=limited
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"authenticate"'*'"methodId":"browser"'*)
      sleep 1
      signed=browser
      printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id"
      ;;
    *'"method":"session/new"'*)
      case "$signed" in
        browser)
          printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"s1"}}\n' "$id" ;;
        limited)
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"this agent no longer serves accounts of this kind"}}\n' "$id" ;;
        *)
          printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32000,"message":"the API key is missing"}}\n' "$id" ;;
      esac
      ;;
    *'"method":"session/cancel"'*) ;;
  esac
done
