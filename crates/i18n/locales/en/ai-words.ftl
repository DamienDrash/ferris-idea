### The states of the AI Chat window’s sessions and what an agent does (SPEC-0363 behaviours 7 to 13 and 41).
### $name is the session or its model; $kind the kind of a tool call; $target a file, a command or a search.

## One word for the state, and the groups of the list
ai-words-working = Working
ai-words-silent = No sign of life
ai-words-approval = Needs approval
ai-words-input = Needs input
ai-words-sign-in = Sign-in needed
ai-words-error = Error
ai-words-ready = Ready
ai-words-done = Done
ai-words-stopped = Stopped
ai-words-group-needs-you = Needs you
ai-words-group-running = Running
ai-words-group-idle = Chats and idle
ai-words-group-earlier = Earlier Claude Code sessions

## An age: seconds, minutes, or the time of day
ai-words-seconds = { $n } s
ai-words-minutes = { $n } min

## The sentence of a session
ai-words-is-working = { $name } is working
ai-words-is-answering = { $name } is answering
ai-words-is-starting = { $name } is starting
ai-words-is-signing-in = { $name } is signing in
ai-words-is-asking = { $name } is asking you a question
ai-words-silent-for = { $name } has sent nothing for { $age }
ai-words-silent-since = { $name } has sent nothing since { $time }
ai-words-answer-terminal = { $name } is waiting for your answer in its terminal
ai-words-wait-terminal = { $name } is waiting for you in its terminal
ai-words-asks = { $name } asks you a question
ai-words-needs-sign-in = { $name } needs you to sign in
ai-words-exit-code = { $name } stopped unexpectedly (exit code { $code })
ai-words-signal = { $name } was ended by a signal
ai-words-limit = { $name } stopped at { $limit }
ai-words-refused = { $name } refused to go on
ai-words-has-error = { $name } has an error
ai-words-ready-question = { $name } is ready for your next question
ai-words-ready-first = { $name } is ready for your first message
ai-words-ready-next = { $name } is ready for your next message
ai-words-earlier = { $name } finished this session in an earlier run
ai-words-turn-done = { $name } finished turn { $turn }
ai-words-ended = { $name } ended
ai-words-you-stopped = You stopped { $name }

## What an agent does, did or could not do
ai-words-step-on =
    { $kind ->
        [read] { $name } is reading { $target }
        [edit] { $name } is editing { $target }
        [delete] { $name } is deleting { $target }
        [move] { $name } is moving { $target }
        [search] { $name } is searching { $target }
        [execute] { $name } is running { $target }
        [fetch] { $name } is fetching { $target }
        [think] { $name } is thinking
       *[other] { $name } is using a tool: { $target }
    }
ai-words-step =
    { $kind ->
        [read] { $name } is reading
        [edit] { $name } is editing
        [delete] { $name } is deleting
        [move] { $name } is moving
        [search] { $name } is searching
        [execute] { $name } is running
        [fetch] { $name } is fetching
        [think] { $name } is thinking
       *[other] { $name } is using a tool
    }
ai-words-did-on =
    { $kind ->
        [read] Read { $target }
        [edit] Edited { $target }
        [delete] Deleted { $target }
        [move] Moved { $target }
        [search] Searched { $target }
        [execute] Ran { $target }
        [fetch] Fetched { $target }
        [think] Thought
       *[other] { $target }
    }
ai-words-did =
    { $kind ->
        [read] Read
        [edit] Edited
        [delete] Deleted
        [move] Moved
        [search] Searched
        [execute] Ran
        [fetch] Fetched
        [think] Thought
       *[other] Used a tool
    }
ai-words-does-on =
    { $kind ->
        [read] Reading { $target }
        [edit] Editing { $target }
        [delete] Deleting { $target }
        [move] Moving { $target }
        [search] Searching { $target }
        [execute] Running { $target }
        [fetch] Fetching { $target }
        [think] Thinking
       *[other] { $target }
    }
ai-words-does =
    { $kind ->
        [read] Reading
        [edit] Editing
        [delete] Deleting
        [move] Moving
        [search] Searching
        [execute] Running
        [fetch] Fetching
        [think] Thinking
       *[other] Used a tool
    }
ai-words-could-not-on =
    { $kind ->
        [read] Could not read { $target }
        [edit] Could not edit { $target }
        [delete] Could not delete { $target }
        [move] Could not move { $target }
        [search] Could not search { $target }
        [execute] Could not run { $target }
        [fetch] Could not fetch { $target }
        [think] Could not think
       *[other] { $target }
    }
ai-words-could-not =
    { $kind ->
        [read] Could not read
        [edit] Could not edit
        [delete] Could not delete
        [move] Could not move
        [search] Could not search
        [execute] Could not run
        [fetch] Could not fetch
        [think] Could not think
       *[other] Used a tool
    }
ai-words-asked = Asked you a question
