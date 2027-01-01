### The AI Chat window: conversation, composer, queue, turns and usage (SPEC-0138, SPEC-0363, SPEC-0368).

ai-chat-title = AI Chat

## What "+" attaches
ai-chat-attach = Attach
ai-chat-attach-tip = Attach context
ai-chat-attach-file = Current File
ai-chat-attach-selection = Selection
ai-chat-attach-problems = Problems
ai-chat-attach-terminal = Terminal (last command)
ai-chat-attach-diff = Git Diff
ai-chat-attach-files = Files…
ai-chat-attach-symbol = Symbol…
ai-chat-attach-commit = Commit…
ai-chat-attach-structure = Project Structure
ai-chat-attachment-remove = Remove attachment

## The conversation
ai-chat-conversation = Conversation
ai-chat-you = You
ai-chat-assistant = Assistant
ai-chat-regenerate = Regenerate
ai-chat-copied = Copied
ai-chat-copy-answer = Copy answer
ai-chat-copied-answer = Copied the answer
ai-chat-answer-previous = Previous answer
ai-chat-answer-next = Next answer
ai-chat-newest = Newest ↓
ai-chat-ask-heading = Ask about your code.
ai-chat-rule = Rule
ai-chat-table-size = { $columns } columns, { $rows } rows

## A block of code
ai-chat-code-text = text
ai-chat-code-more = The lines go on; scroll sideways
ai-chat-code-shown = { $shown } of { $total } px shown
ai-chat-code-insert = Insert at Caret
ai-chat-code-replace = Replace Selection
ai-chat-code-terminal = Insert into Terminal
ai-chat-code-apply-ask = Apply…

## What the header says about the service. $model is the name of a model, $name of a program.
ai-chat-model-none = Not set up
ai-chat-model-off = Off
ai-chat-model-plan = Claude · your plan
ai-chat-model-key = { $model } · API key
ai-chat-model-local = { $model } · local
ai-chat-model-off-why = AI features are off in Settings › Tools › AI Assistant.
ai-chat-model-through = Through { $name }
ai-chat-model-through-plan = Through Claude Code with your Claude plan
ai-chat-model-through-version = Through Claude Code { $version } with your Claude plan
ai-chat-model-through-named = Through Claude Code with your Claude plan ({ $plan })
ai-chat-model-through-both = Through Claude Code { $version } with your Claude plan ({ $plan })
ai-chat-model-signed-out = Claude Code is not signed in.

## In place of the composer while the chat cannot answer
ai-chat-choose = Choose what chat uses.
ai-chat-off = AI features are off.
ai-chat-open-settings = Open AI Settings
ai-chat-sign-in = Sign in to Claude Code to chat with your Claude plan.
ai-chat-ended = This session has ended. Restart it to go on.
ai-chat-restart = Restart session
ai-chat-choose-model = Choose another model under Model below.

## The composer
ai-chat-send = Send
ai-chat-queue = Queue
ai-chat-question = Question
ai-chat-question-hint = Ask a question…
ai-chat-keys-send = ↩ sends · ⇧↩ new line
ai-chat-keys-queue = ↩ queues · ⇧↩ new line
ai-chat-message = Message for the agent
ai-chat-message-answer = Message for the agent: it waits for your answer
ai-chat-message-hint = Message { $name }…
ai-chat-answer-hint = Answer { $name }…
ai-chat-add-file = + File
ai-chat-add-file-name = Attach the open file
ai-chat-add-selection = + Selection
ai-chat-add-selection-name = Attach the selection
ai-chat-context-remove = Remove { $label }
ai-chat-terminal-line = Type in Claude Code's terminal
ai-chat-show-terminal = Show terminal

## The status line and the menu of a session. $secs is a number of seconds, $key a key.
ai-chat-answering = { $name } is answering · { $secs } s
ai-chat-stop = Stop
ai-chat-stop-key = Stop { $key }
ai-chat-menu-log = Agent log
ai-chat-menu-close = Close session
ai-chat-menu-inbox = Open inbox

## An agent's messages
ai-chat-thought = Thought for { $secs } s
ai-chat-start = Start details
ai-chat-plan = Plan · { $done } of { $all } done
ai-chat-less = Show less
ai-chat-full = Show full text
ai-chat-full-lines =
    { $n ->
        [one] Show full text (1 more line)
       *[other] Show full text ({ $n } more lines)
    }
ai-chat-text-full = full text
ai-chat-text-summary = summary
ai-chat-tool-done = done
ai-chat-tool-failed = failed
ai-chat-tool-running = running
ai-chat-seconds = { $secs } s

## The files a turn changed. $time is a time of day.
ai-chat-turn-done =
    { $n ->
        [one] Turn { $turn } done · { $time } · 1 file changed
       *[other] Turn { $turn } done · { $time } · { $n } files changed
    }
ai-chat-turn-undone =
    { $n ->
        [one] Turn { $turn } undone · 1 file put back
       *[other] Turn { $turn } undone · { $n } files put back
    }
ai-chat-turn-added = added
ai-chat-turn-modified = modified
ai-chat-turn-deleted = deleted
ai-chat-turn-by-command = changed by a command
ai-chat-turn-review = Review changes
ai-chat-turn-undo = Undo turn { $turn }

## The queue of prompts
ai-chat-queue-item = { $at } of { $n }: { $text }
ai-chat-queue-chips =
    { $n ->
        [one] 1 chip
       *[other] { $n } chips
    }
ai-chat-queue-added = Queued at position { $at } of { $n }
ai-chat-queue-moved = Moved to position { $at } of { $n }
ai-chat-queue-back = Put back at position { $at } of { $n }
ai-chat-queue-removed = Removed from the queue; ⌘Z puts it back
ai-chat-queue-resume = Resume
ai-chat-queue-resume-name = Resume the queue
ai-chat-queue-pause = Pause
ai-chat-queue-pause-name = Pause the queue
ai-chat-queue-list = Queued messages, { $n }
ai-chat-queue-edit = Edit
ai-chat-queue-edit-name = Edit queued message { $at }
ai-chat-queue-remove-name = Remove queued message { $at }
ai-chat-queue-drag = Drag to reorder: { $name }
ai-chat-queue-menu = Queued message
ai-chat-queue-top = Move to top
ai-chat-queue-bottom = Move to bottom

## Usage and limits. $n counts are written with the separators given here.
ai-chat-usage = Usage and limits
ai-chat-usage-thousands = ,
ai-chat-usage-decimal = .
ai-chat-usage-turn = Turn { $turn }
ai-chat-usage-in = { $n } tokens in
ai-chat-usage-in-cache = { $n } tokens in ({ $cached } from the cache)
ai-chat-usage-out = { $n } out
ai-chat-usage-out-only = { $n } tokens out
ai-chat-usage-no-tokens = tokens not reported
ai-chat-usage-cost = about ${ $cost } at API prices
ai-chat-usage-no-cost = cost not reported
ai-chat-usage-none = Turn { $turn }: { $name } reported no usage.
ai-chat-usage-estimate = An estimate. Your plan is not billed per token.
ai-chat-usage-no-limits = { $name } has not reported your plan's limits.
ai-chat-usage-extra = Using extra usage
ai-chat-usage-as-of = as of { $time }
ai-chat-limit = Limit
ai-chat-limit-week = Weekly limit
ai-chat-limit-hours = 5-hour limit
ai-chat-limit-named = { $name } limit
ai-chat-limit-is = { $limit }: { $state }
ai-chat-limit-within = within limits
ai-chat-limit-close = close to the limit
ai-chat-limit-reached = limit reached
ai-chat-limit-unknown = state not reported
ai-chat-limit-used = { $n } % used
ai-chat-limit-resets = resets { $when }
ai-chat-when = { $weekday } { $day } { $month }, { $time }
# Day 0 is a Thursday, month 0 is January.
ai-chat-weekday =
    { $n ->
        [0] Thu
        [1] Fri
        [2] Sat
        [3] Sun
        [4] Mon
        [5] Tue
       *[6] Wed
    }
ai-chat-month =
    { $n ->
        [0] Jan
        [1] Feb
        [2] Mar
        [3] Apr
        [4] May
        [5] Jun
        [6] Jul
        [7] Aug
        [8] Sep
        [9] Oct
        [10] Nov
       *[11] Dec
    }
## The heading above the queue, for the chat itself or a session named $name
ai-chat-tab-local = Local
ai-chat-queue-stopped = Paused after Stop
ai-chat-queue-ended = Paused: { $name } has ended
ai-chat-queue-ended-chat = Paused: the assistant has ended
ai-chat-queue-failed = Paused: not sent: { $why }
ai-chat-queue-waits = Waiting until you answer { $name }
ai-chat-queue-waits-chat = Waiting until you answer the assistant
ai-chat-queue-order = Queued ({ $n }) · sends in this order
ai-chat-queue-why-hidden = show the chat to send it
ai-chat-queue-why-unknown = the question could not be sent
ai-chat-queue-by-you = you
ai-chat-queue-by = added by { $name }
