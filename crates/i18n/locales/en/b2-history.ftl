### The tool window of the agent sessions of a project (SPEC-0329).

b2-history-remote = Session history is shown for projects on this machine only
b2-history-empty = No agent sessions recorded for this project
b2-history-no-folder = No settings folder: the session history cannot be read
b2-history-pause = Pause
b2-history-play = Play
b2-history-step = Step
b2-history-speed = Speed { $speed }×
b2-history-timeline = Timeline
b2-history-refresh = Refresh
b2-history-sessions = Sessions
b2-history-calls =
    { $n ->
        [one] { $n } call
       *[other] { $n } calls
    }
b2-history-errors =
    { $n ->
        [one] { $n } error
       *[other] { $n } errors
    }
b2-history-refused = { $n } refused
b2-history-truncated = truncated
b2-history-no-price = no price
b2-history-no-gates = No check gates recorded
b2-history-passed = { $n } passed
b2-history-passed-failed = { $passed } passed · { $failed } failed: { $names }
b2-history-cost-unknown-turns =
    { $n ->
        [one] Cost unknown: { $n } turn reported no use
       *[other] Cost unknown: { $n } turns reported no use
    }
b2-history-no-cost = No cost recorded
b2-history-partly = partly no price
b2-history-unknown-for =
    { $n ->
        [one] unknown for { $n } turn
       *[other] unknown for { $n } turns
    }
b2-history-totals = { $input } tokens in · { $out } tokens out · { $price } · { $models }
b2-history-client = Client
b2-history-started = Started
b2-history-calls-label = Calls
b2-history-gates = Check gates
b2-history-cost = Cost
b2-history-unreadable = Unreadable
b2-history-lines =
    { $n ->
        [one] { $n } line
       *[other] { $n } lines
    }
b2-history-line = { $label }: { $value }
b2-history-start = start · { $client }
b2-history-format = format { $version }
b2-history-turn = turn { $turn } · { $reason } · { $duration }
b2-history-prompt-chars =
    { $n ->
        [one] { $n } prompt character
       *[other] { $n } prompt characters
    }
b2-history-cost-unknown = cost unknown
b2-history-ok = ok
b2-history-error = error
b2-history-was-refused = refused
b2-history-cancelled = cancelled
b2-history-tool-line = { $tool } · { $outcome } · { $duration } · { $bytes } bytes
b2-history-context = context · { $target }
b2-history-pieces = { $pieces } pieces · { $chars } characters
b2-history-change-set = change set · { $id } · { $state }
b2-history-gate = check gate · { $gate } · { $result }
b2-history-gate-passed = passed
b2-history-gate-failed = failed
b2-history-findings =
    { $n ->
        [one] { $n } finding
       *[other] { $n } findings
    }
b2-history-cost-line = cost · { $model }
b2-history-tokens = { $input } tokens in · { $out } tokens out · { $price }
b2-history-estimate-unbilled = (estimate, not billed)
b2-history-estimate = (estimate)
b2-history-limit = limit: { $reason }
