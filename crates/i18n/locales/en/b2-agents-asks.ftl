### What the agents of the AI Chat window ask before they may act, and the sign-in token of the Claude Agent (SPEC-0348, SPEC-0363, SPEC-0368).
### $agent, $name: an agent; $folder: where it works; $why: the reason of the system.
### protected: bundled texts only

## Plans and keys
b2-agents-asks-plan-chat = may use your Claude plan, as the chat does
b2-agents-asks-plan-key = needs your own Anthropic API key — with the plan, use Claude Code (Terminal)

## The configuration Claude Code would run
b2-agents-asks-config = Claude Code would run this configuration in Ferris IDEA
b2-agents-asks-config-label = Claude Code would run this configuration in Ferris IDEA:
b2-agents-asks-yours = Yours
b2-agents-asks-project = This project's
b2-agents-asks-without = Run without it
b2-agents-asks-mine = Use mine
b2-agents-asks-both = Use mine and the project's
b2-agents-asks-cancel = Cancel
b2-agents-asks-without-edits = Choose Run without it to let Claude change files: it asks you before each change. With a configuration it can't change files, because its rules could allow changes without asking.
b2-agents-asks-no-edits-config = Claude can't change files in this session, because your own Claude configuration could allow changes without asking. Start a new session and choose Run without it.
b2-agents-asks-no-edits-managed = Claude can't change files in this session, because your organisation's Claude settings could allow changes without asking. Start Claude in a terminal from the + menu instead.
b2-agents-asks-tools-only = Claude Agent runs with Ferris IDEA's tools only: the project is not trusted
b2-agents-asks-ide-tools = Ferris IDEA tools: on (your agent rights)

## Modes without questions
b2-agents-asks-no-right = Claude can't edit without asking here, because agents don't have the right to change files in this project. It can't change files in this session at all.
b2-agents-asks-right-kept = Claude can't edit without asking here, because agents don't have the right to change files in this project. It goes on asking you before each change.
b2-agents-asks-right-later = Claude can't edit without asking in this session, because agents didn't have the right to change files when it started. Start a new session to use that mode.
b2-agents-asks-unasked-edits = { $agent } will change files in { $folder } without asking you, until you switch back or this session ends. It may still ask before it runs a command.
b2-agents-asks-unasked-all = { $agent } will change files and run commands in { $folder } without asking you, until you switch back or this session ends.
b2-agents-asks-shown-unasked = ⚠ { $shown } — no questions
b2-agents-asks-open-unasked = { $shown } — no questions
b2-agents-asks-no-questions = ⚠ No questions
b2-agents-asks-switch = Switch to No questions
b2-agents-asks-switch-spoken = Switch to No questions — only you can switch; click
b2-agents-asks-switch-cancel = Cancel

## The sign-in token
b2-agents-asks-no-vault = No vault is available in this window.
b2-agents-asks-refused-token = The vault refused this token for the Claude Agent. Paste a new one.
b2-agents-asks-paste-first = Paste the token first.
b2-agents-asks-store-failed = The vault could not store the token: { $why }.
b2-agents-asks-no-settings = no settings folder is known
b2-agents-asks-unassigned = The sign-in token was not assigned: { $why }.
b2-agents-asks-ready = Ready, with a sign-in token for this project.
b2-agents-asks-none = The Claude Agent has no sign-in token for this project.
b2-agents-asks-reading = Reading the vault…
b2-agents-asks-vault-empty = No token in the vault for this project yet.
b2-agents-asks-assigned = { $name } (assigned)
b2-agents-asks-use = Use
b2-agents-asks-no-token = No token
b2-agents-asks-existing = Use a token already in the vault
b2-agents-asks-close-tab-hint = Close the terminal tab: it still shows the token.
b2-agents-asks-close-tab = Close Tab
b2-agents-asks-done = Done
b2-agents-asks-create-step = 1  Create a token
b2-agents-asks-terminal = Open in Terminal
b2-agents-asks-create-how = Claude Code creates the token and shows it once, after you confirm in the browser. Copy it.
b2-agents-asks-paste-step = 2  Paste the token
b2-agents-asks-token = Sign-in token
b2-agents-asks-paste-here = Paste the token here
b2-agents-asks-stored = Stored in Ferris IDEA's vault for this project only. Only the Claude Agent gets it, only when you start it. It is never shown again.
b2-agents-asks-token-cancel = Cancel
b2-agents-asks-saving = Saving…
b2-agents-asks-save = Save and Connect
b2-agents-asks-paste-tip = Paste the token first

b2-agents-start-terminal = Start in terminal
b2-agents-start-terminal-spoken = Start Claude Code in a terminal
b2-agents-add-spoken = Add { $name }
b2-agents-add = Add
b2-agents-running-approval = agent "{ $id }" (needs approval)
b2-agents-running-other = agent "{ $id }" ({ $state })
b2-agents-running-working = agent "{ $id }" (working)
