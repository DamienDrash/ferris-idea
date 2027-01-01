### Starting an agent or a terminal session, and what it may do (SPEC-0348 behaviours 59 and 69, SPEC-0357 behaviours 14 and 25, SPEC-0363).
### protected: bundled texts only

# $what: command (to run one), file (to change one), other.
ai-sessions-asks-approval =
    { $what ->
        [command] { $name } is waiting for your approval to run a command
        [file] { $name } is waiting for your approval to change a file
       *[other] { $name } is waiting for your approval
    }
ai-sessions-asks-cancel = Cancel
ai-sessions-asks-close = Close

## One prompt without questions
ai-sessions-asks-one-prompt = Runs one prompt
ai-sessions-asks-once = Run { $name } once
ai-sessions-asks-once-how = { $words }. It works without asking, in its own worktree, without Ferris IDEA's tools.
ai-sessions-asks-prompt = Prompt
ai-sessions-asks-run = Run

## A confined terminal
ai-sessions-asks-confined-row = Starts in a confined terminal
ai-sessions-asks-confined-popup = Start in a confined terminal
ai-sessions-asks-confined = Start { $name } in a confined terminal
ai-sessions-asks-confined-how = { $words }. It works in its own worktree, without Ferris IDEA's tools. This window shows its terminal and does not type into it.
ai-sessions-asks-start = Start
ai-sessions-asks-read-only = Read-only view of its confined terminal
ai-sessions-asks-screen = Confined terminal

## Claude Code outside the sandbox
ai-sessions-asks-continue = Continue this Claude Code session in a new terminal tab?
ai-sessions-asks-continue-yes = Continue
ai-sessions-asks-claude = Claude Code runs in a terminal tab of this project with your own Claude Code sign-in.
ai-sessions-dismiss = Dismiss
ai-sessions-dismiss-name = Dismiss error
ai-sessions-in-window = in this window · your Claude plan
