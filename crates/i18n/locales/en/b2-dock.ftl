### The dock of the AI Chat window: an agent asks for approval, an answer or a sign-in (SPEC-0363 behaviours 23 to 31).
### $name is the agent; $command, $path, $title, $host and $label are its words.
### protected: bundled texts only

## The keyboard path
ai-dock-key-pointer-only = Allow needs a click. Keys cannot approve in this setting.
ai-dock-key-from-program = Keys sent by a program cannot approve; press Space on the keyboard or click.
ai-dock-key-not-enter = Enter never approves. Press Space twice or click.
ai-dock-key-too-soon = Allow is not active yet: wait a moment, then press Space.
ai-dock-hint-pointer = Only you can approve: click to allow.
ai-dock-hint-space = Only you can approve: click, or press Space twice.
ai-dock-hint-system = Only you can approve: click, or press Space and confirm with the system check.
ai-dock-platform-windows = Windows does not tell Ferris IDEA whether a key came from the keyboard or from another program; keys of Ferris IDEA's own UI driver are refused.
ai-dock-platform-wayland = On Wayland Ferris IDEA cannot tell keys from the keyboard from keys another program sent (on X11 it can); keys of Ferris IDEA's own UI driver are refused.
ai-dock-press-again-note = Press Space again within 2 seconds to allow.

## Notes after an action
ai-dock-check-confirm = Confirm in the system's dialog…
ai-dock-check-changed = The request changed meanwhile; nothing was allowed.
ai-dock-check-refused = The system check was not passed; nothing was allowed.
ai-dock-check-cancelled = The system check was cancelled; nothing was allowed.
ai-dock-check-failed = The system check could not run: { $why }
ai-dock-allow-inactive = Allow once is not active yet: the request just changed. Click again.
ai-dock-button-inactive = This button is not active yet: the dock just changed. Click again.
ai-dock-opened = Opened in your browser.
ai-dock-copied-command = Copied the command
ai-dock-copied-link = Link copied.

## An answer, a terminal, several requests
ai-dock-type-answer = Type your answer in the message field below.
ai-dock-asks-you = { $name } asks you
ai-dock-show-terminal = Show terminal
ai-dock-terminal-waits = Claude Code is waiting for your answer in its terminal
ai-dock-pager = { $at } of { $n }
ai-dock-previous = Previous request
ai-dock-next = Next request
ai-dock-details = Details
ai-dock-hide-details = Hide details

## What is asked
ai-dock-wants-command = { $name } wants to run a command
ai-dock-wants-delete = { $name } wants to delete a file
ai-dock-wants-move = { $name } wants to move a file
ai-dock-wants-edit =
    { $files ->
        [one] { $name } wants to edit { $files } file
       *[other] { $name } wants to edit { $files } files
    }
ai-dock-wants-read = { $name } wants to read a file
ai-dock-wants-fetch = { $name } wants to fetch from the web
ai-dock-wants-search = { $name } wants to search
ai-dock-wants-approval = { $name } asks for your approval
ai-dock-calls-it = { $name } calls it: { $title }
ai-dock-refused-similar = You refused a similar request in this turn.
ai-dock-in-folder = in { $folder }
ai-dock-in-project = in { $folder }, the project folder
ai-dock-copy-command = Copy command
ai-dock-line-added = line { $n }, added: { $text }
ai-dock-line-removed = line { $n }, removed: { $text }
ai-dock-line-unchanged = line { $n }, unchanged: { $text }
ai-dock-more-lines =
    { $more ->
        [one] { $more } more line
       *[other] { $more } more lines
    }

## How far an approval goes
ai-dock-scope-command = Allow once runs this exact command one time. It asks again for the next one.
ai-dock-scope-edit = Allow once covers this edit only. It asks again next time.
ai-dock-scope-request = Allow once covers this request only. It asks again next time.
ai-dock-may-not-ask-again = { $name } may not ask again for this.
ai-dock-standing = { $name } also offers standing approvals; Ferris IDEA asks every time.
ai-dock-agent-label = { $name }'s label: { $label }

## The buttons
ai-dock-dont-allow = Don't allow
ai-dock-dont-allow-why = Don't allow, tell why…
ai-dock-allow-once = Allow once
ai-dock-press-again-allow = Press Space again to allow
ai-dock-allow-spoken-pointer = Allow once — only you can approve; click
ai-dock-allow-spoken-space = Allow once — only you can approve; click, or press Space twice
ai-dock-allow-spoken-system = Allow once — only you can approve; click, or press Space and confirm
ai-dock-not-yet-active = not yet active
ai-dock-tell-why = Tell { $name } why (optional)
ai-dock-send-refusal = Don't allow and send
ai-dock-cancel = Cancel

## What the system's dialog names
ai-dock-presence-run = Ferris IDEA: allow { $name } to run { $command } once
ai-dock-presence-edit = Ferris IDEA: allow { $name } to edit { $path } once
ai-dock-presence-edit-files =
    { $files ->
        [one] Ferris IDEA: allow { $name } to edit { $files } file once
       *[other] Ferris IDEA: allow { $name } to edit { $files } files once
    }
ai-dock-presence-other = Ferris IDEA: allow { $name } to { $title } once
ai-dock-presence-open = Ferris IDEA: open { $host } for { $name }
ai-dock-presence-sign-in = Ferris IDEA: sign in to { $name } with { $method }

## Signing in
ai-dock-keychain = { $name } may read your login keychain.
ai-dock-signing-in = Signing in with { $method }… Finish it where { $name } opened it.
ai-dock-wants-open = { $name } wants to open: { $host }
ai-dock-press-again-open = Press Space again to open
ai-dock-open-browser = Open in browser
ai-dock-open-spoken = Open { $host } in your browser
ai-dock-copy-link = Copy link
ai-dock-cancel-sign-in = Cancel the sign-in
ai-dock-needs-sign-in = { $name } needs you to sign in
ai-dock-sign-in-failed = Signing in with { $method } didn't work: { $why }.
ai-dock-choose-how = Choose how. { $name } opens its own sign-in; Ferris IDEA never sees your password or key.
ai-dock-retry = Try again: { $method }
ai-dock-sign-in = Sign in: { $method }
ai-dock-press-again-sign-in = Press Space again to sign in
ai-dock-more-ways = More ways ({ $n })
