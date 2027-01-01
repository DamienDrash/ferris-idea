### The overview of all projects and tasks (SPEC-0392).

overview-title = Overview
overview-this-computer = This computer
overview-button-waiting = { $count ->
    [one] Overview, 1 task waits for you
   *[other] Overview, { $count } tasks wait for you
}
overview-without-window = { $count ->
    [one] 1 agent without a window
   *[other] { $count } agents without a window
}
overview-close = Close Overview
overview-merge-first = Finish or close the merge first, then open the overview.

overview-list = Projects and tasks
overview-empty = No project is open and no agent is at work.
overview-reading = Reading…
overview-footer = Opening a project or a task stops no other agent. ≈ is the agent’s own estimate.

overview-waiting = { $count } waiting
overview-running = { $count } running
overview-finished = { $count } finished, not looked at
overview-interrupted = { $count } interrupted

overview-go-to-project = Go to Project
overview-open-project = Open Project
overview-this-window = This window
overview-safe-mode = Safe mode
overview-fold = Hide the tasks of { $project }
overview-unfold = Show the tasks of { $project }

overview-no-title = Task without a first message
overview-own-copy = Own working copy: { $name }
overview-agent-says = { $agent }: “{ $words }”

overview-state-needs-approval = Needs approval
overview-state-needs-input = Needs input
overview-state-sign-in = Sign-in needed
overview-state-error = Error
overview-state-no-sign-of-life = No sign of life
overview-state-interrupted = Interrupted
overview-state-finished = Finished, not looked at
overview-state-working = Working
overview-state-ready = Ready
overview-state-done = Done
overview-state-stopped = Stopped

overview-safe-mode-not-read = Safe mode: not read
overview-not-read = Not read yet
overview-no-changes = No changes
overview-files = { $count ->
    [one] 1 file
   *[other] { $count } files
}
overview-commits = { $count ->
    [one] 1 commit
   *[other] { $count } commits
}
overview-without-lines = { $count ->
    [one] 1 file without a line count
   *[other] { $count } files without a line count
}
overview-since-turn = Known from turn { $turn } on
overview-changes-incomplete = Not every file was compared

overview-checks-not-run = Not run
overview-checks-passed = Passed
overview-checks-for-this-state = { $time }, for this state
overview-checks-failed = Failed: { $gate }
overview-checks-out-of-date = Out of date
overview-checks-changed-since = changed since { $time }

overview-group-by = Group by
overview-group-by-name = Group by: { $what }
overview-group-project = Project
overview-group-state = State
overview-group-computer = Computer
overview-group-agent = Agent
overview-filter = Filter
overview-filter-name = Filter by words of task, agent, project, computer and state
overview-filter-none = No project and no task has all these words.
overview-tasks = { $count ->
    [one] 1 task
   *[other] { $count } tasks
}

agents-show-running = Show Running Agents
agents-stop-no-folder = No settings folder is known, so the agents cannot be stopped
agents-stopped-all = All agents stopped: none starts, and nothing an agent would change is done until you resume them
agents-resumed = Agents resumed
agents-stop-failed = The emergency stop could not be changed: { $error }
agents-window-title = { $count ->
    [one] Ferris IDEA, 1 agent running
   *[other] Ferris IDEA, { $count } agents running
}

overview-stop = Stop
overview-stopping = Stopping…
overview-stop-failed = The agent could not be stopped: { $error }
overview-stop-still-runs = it still runs; its session says which process is left

agents-notice-waits = It waits for your answer.
agents-notice-failed = It has failed.
agents-notice-finished = It has finished.
