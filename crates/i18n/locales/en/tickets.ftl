### The Tickets tool window (SPEC-0352).

## Kinds, states and priorities, as the list, the detail, the boards and the form show them
tickets-kind-task = task
tickets-kind-bug = bug
tickets-kind-finding = finding
tickets-kind-question = question
tickets-kind-epic = epic
tickets-kind-milestone = milestone
tickets-kind-incident = incident
tickets-kind-improvement = improvement
tickets-state-proposed = proposed
tickets-state-ready = ready
tickets-state-assigned = assigned
# Shown with a space on the boards.
tickets-state-in-progress = in_progress
tickets-state-in-review = in_review
tickets-state-done = done
tickets-state-blocked = blocked
tickets-state-failed = failed
tickets-state-cancelled = cancelled
tickets-state-unverified = { $state } unverified
tickets-priority-low = low
tickets-priority-normal = normal
tickets-priority-high = high
tickets-priority-critical = critical

## What the window says instead of rows
tickets-remote = Tickets of remote projects are not shown in this version.
tickets-reading = Reading tickets…
tickets-no-match = No tickets match “{ $query }”.
tickets-none-repository = No tickets in the repository store (.ferris-idea/work/). Agents and people create them over MCP (ticket_create).
tickets-none-private = No tickets in the private store of this project. Agents and people create them over MCP (ticket_create).
tickets-none-open-repository = No open tickets in the repository store (.ferris-idea/work/). Show Closed lists the others.
tickets-none-open-private = No open tickets in the private store of this project. Show Closed lists the others.

## The fields of the detail and of the form
tickets-field-title = Title
tickets-field-kind = Kind
tickets-field-state = State
tickets-field-priority = Priority
tickets-field-assignee = Assignee
tickets-field-labels = Labels
tickets-field-description = Description
tickets-field-created = Created
tickets-field-estimate = Estimate
tickets-field-iteration = Iteration
tickets-field-start = Start
tickets-field-due = Due
tickets-field-duration = Duration
tickets-field-urgent = Urgent
tickets-field-depends-on = Depends on
tickets-created-by = { $time } by { $who }
tickets-points =
    { $n ->
        [one] { $n } point
       *[other] { $n } points
    }
tickets-hours =
    { $n ->
        [one] { $n } hour
       *[other] { $n } hours
    }
tickets-days =
    { $n ->
        [one] { $n } day
       *[other] { $n } days
    }
tickets-yes = yes
tickets-urgent = urgent
tickets-not-urgent = not urgent
tickets-new = New ticket
tickets-edit = Edit ticket
tickets-create = Create
tickets-save = Save

## The rest of the detail
tickets-move-to = Move to
tickets-comment = Comment
tickets-attachments = Attachments
tickets-attach-file = Attach File…
tickets-attach = Attach
tickets-attachment-text = { $name } · { $bytes } bytes · text
tickets-attachment-binary = { $name } · { $bytes } bytes · binary
tickets-attachment-unrecorded = unrecorded
tickets-reveal = Reveal
tickets-copy-path = Copy Path
tickets-other-projects = Other projects
tickets-cost-tests = Cost and tests

## The toolbar and the boards
tickets-filter = Filter: { $query }
tickets-lanes-none = by none
tickets-lanes-assignee = by assignee
tickets-lanes-kind = by kind
tickets-board = Board
tickets-over-limit = over the limit by { $n }
tickets-hidden = ({ $n } hidden)
tickets-planning-due = below the planning trigger: { $ready } of { $trigger }
tickets-late =
    { $n ->
        [one] late by { $n } day
       *[other] late by { $n } days
    }

## Lean
tickets-lean = Lean
tickets-lean-new = New Improvement
tickets-lean-throughput = Throughput { $n } ({ $rate } per week)
tickets-lean-lead = Lead time median { $median } days, 85th percentile { $high } days
tickets-lean-cycle = Cycle time median { $median } days, 85th percentile { $high } days
tickets-lean-wip = Work in progress { $wip }, blocked { $blocked }
tickets-lean-efficiency = Flow efficiency { $share } %
tickets-lean-unverified =
    { $n ->
        [one] { $n } item left out: its state is not verified
       *[other] { $n } items left out: their state is not verified
    }
tickets-lean-flow = Flow, last { $n } days
tickets-lean-stream = Value stream  { $share }
tickets-lean-stream-text = Value stream: { $states }; { $share }
tickets-lean-work = { $state } work { $days } days
tickets-lean-wait = { $state } wait { $days } days
tickets-lean-none = no finished items
tickets-lean-share = { $share } % work
tickets-lean-cycles = Cycle times
tickets-lean-finished = { $key } finished { $day } in { $days } days
tickets-lean-few = Not enough data: { $n } finished items, { $needed } needed
tickets-lean-percentiles = { $n } finished items; 50th percentile { $median } days, 85th percentile { $high } days
tickets-kaizen = Kaizen
tickets-kaizen-column = Kaizen { $column }
tickets-kaizen-todo = To do
tickets-kaizen-doing = Doing
tickets-kaizen-done = Done

## Roadmap
tickets-roadmap = Roadmap
tickets-roadmap-months = Months
tickets-roadmap-quarters = Quarters
tickets-roadmap-none = No epic yet: an epic with a start or a due date, or with children, makes a bar.
tickets-children = Children
tickets-children-none = No children
tickets-children-list = Children: { $list }
tickets-milestones = Milestones
tickets-milestone = Milestone { $key } { $title } on { $day }
tickets-milestone-late =
    { $n ->
        [one] Milestone { $key } { $title } on { $day }, late by { $n } day
       *[other] Milestone { $key } { $title } on { $day }, late by { $n } days
    }
tickets-done-of = { $done } of { $all } done
tickets-done-share = { $share } % done
tickets-points-of = { $done } of { $all } points
tickets-bar = { $key } { $title } from { $start } to { $end }, { $words }
tickets-unscheduled = Unscheduled
tickets-unscheduled-list = Unscheduled: { $list }

## Export
tickets-export-copy-csv = Copy as CSV
tickets-export-copy-markdown = Copy as Markdown
tickets-export-save-csv = Save as CSV…
tickets-export-save-markdown = Save as Markdown…
tickets-export-save-pdf = Save as PDF…
tickets-export-copied = Copied the board as { $format }
tickets-export-nothing = Nothing to export yet
tickets-export-saved = Saved the board as { $format } to { $file }
tickets-export-saved-pdf =
    { $n ->
        [one] Saved the board as PDF (1 page) to { $file }
       *[other] Saved the board as PDF ({ $n } pages) to { $file }
    }
tickets-export-failed = Could not write { $file }: { $why }
tickets-export-no-pdf = No PDF: { $why }

## Stages
tickets-stages = Stages
tickets-stages-many = at most { $n } stages
tickets-stages-order = stage { $n }: its first state comes after its last
tickets-stage-no-limit = no limit
tickets-stage-limit = limit { $n }
tickets-stage-to = to
tickets-stage = Stage { $n }: { $first } to { $last }, { $limit }
tickets-stages-add = Add

## The cumulative flow
tickets-flow = Flow
tickets-flow-chart = Cumulative flow
tickets-flow-band = band { $n } of { $all }: { $state }
tickets-flow-range = Cumulative flow from { $first } to { $last }
tickets-flow-today = Today: { $counts }
tickets-flow-done = { $n } done in the period
tickets-flow-unverified = { $n } left out for an unverified state

## Baselines of the schedule
tickets-baseline = Baseline
tickets-baseline-name = Baseline name
tickets-baseline-save = Save Baseline…
tickets-baseline-gone = The baseline `{ $name }` is not in the store
tickets-baseline-no-finish = No finish to compare
tickets-baseline-as = Finish as in baseline
tickets-baseline-later =
    { $n ->
        [one] Finish 1 day later than baseline
       *[other] Finish { $n } days later than baseline
    }
tickets-baseline-earlier =
    { $n ->
        [one] Finish 1 day earlier than baseline
       *[other] Finish { $n } days earlier than baseline
    }

## Scrumban
tickets-scrumban = Scrumban
tickets-scrumban-all = All items
tickets-days-left =
    { $n ->
        [one] { $n } day left
       *[other] { $n } days left
    }
tickets-ended = ended
tickets-scrumban-none = No iteration yet: New Iteration on the Scrum board plans one.
tickets-trigger-off = Planning trigger off
tickets-trigger = Planning trigger { $n }
tickets-backlog = Backlog
tickets-backlog-count = Backlog  { $n }

## The checklist beside the bars
tickets-todo-bar = from { $start } to { $end }
tickets-todo-bar-late =
    { $n ->
        [one] from { $start } to { $end }, late by { $n } day
       *[other] from { $start } to { $end }, late by { $n } days
    }
tickets-todo-cycle = in a cycle
tickets-todo-done = Done: { $key } { $title }
tickets-todo-add = Add a task
tickets-todo-timeline = Show timeline

## Why a change was not written
tickets-in-title = title
tickets-in-kind = kind
tickets-in-state = state
tickets-in-priority = priority
tickets-in-assignee = assignee
tickets-in-labels = labels
tickets-in-description = description
tickets-in-estimate = estimate
tickets-in-iteration = iteration
tickets-in-start = start
tickets-in-due = due
tickets-in-duration = duration
tickets-in-urgent = urgent
tickets-refused-number = `{ $field }` is a whole number, not `{ $value }`
tickets-refused-date = `{ $field }` is a date YYYY-MM-DD, not `{ $value }`
tickets-refused-assignee = assignee: { $why }
tickets-changed-by = `{ $field }` by { $who }
tickets-changed-someone = someone
tickets-changed = changed meanwhile: { $list }; nothing was written. Open Edit again to see the item as it is now
tickets-gone = the ticket is gone
tickets-secret-file = `{ $name }` looks like it holds a secret (a password, token or key); tickets never hold secrets. Nothing was written
tickets-secret-goal = `goal` looks like it holds a secret; nothing was written
tickets-no-settings = no settings folder is known
