### The list of sessions, its menus and what waits for the person (SPEC-0363 behaviours 2, 3, 12 to 15 and 57).

ai-sessions-title = Sessions
ai-sessions-new-claude = Claude Code (Terminal) — new session
ai-sessions-claude = Claude Code (Terminal)
ai-sessions-chat = Chat · { $model }
ai-sessions-chat-head = Chat ·
ai-sessions-new = New session
ai-sessions-filter = Filter
ai-sessions-filter-is = Filter: { $text }
ai-sessions-earlier = finished earlier
ai-sessions-new-chat-key = New chat ⌘N
ai-sessions-new-agent = New agent session ▸
ai-sessions-inbox = Open inbox
ai-sessions-inbox-count = Open inbox ({ $n })
ai-sessions-stop-to-show = Stop the answer or wait for it before showing another chat
ai-sessions-stop-to-start = Stop the answer or wait for it before starting a new chat

## What waits for the person
ai-sessions-need-you =
    { $n ->
        [one] 1 session needs you
       *[other] { $n } sessions need you
    }
ai-sessions-and-more = { $sentence } · { $n } more
ai-sessions-go = Go to
ai-sessions-go-key = Go to { $key }
ai-sessions-notifications = Notifications: { $reason }

## The menu behind +
ai-sessions-new-chat = New Chat
ai-sessions-off = AI features are off
ai-sessions-choose = Choose what chat uses
ai-sessions-uses-plan = Claude — your plan
ai-sessions-uses-key = Claude — Anthropic API key
ai-sessions-uses-codex = ChatGPT — your plan (Codex)
ai-sessions-uses-gemini = Gemini — your Google account
ai-sessions-uses-endpoint = OpenAI-compatible API
ai-sessions-not-installed = Claude Code is not installed — Install…
ai-sessions-not-signed-in = Not signed in — Sign in…
ai-sessions-needs-token = Needs a sign-in token — Connect…
ai-sessions-needs-plan = Needs your Claude plan — Set up…
ai-sessions-in-terminal = Claude Code in Terminal…
ai-sessions-in-terminal-what = Anthropic's program in a terminal tab
ai-sessions-find = Find Agents on This Computer… ({ $n })
ai-sessions-settings = AI Settings…
ai-sessions-find-name = Find agents on this computer
ai-sessions-find-title = Agents found on this computer
ai-sessions-popup-find = Find agents
ai-sessions-popup-once = Run once
