### Tickets: the Scrum, Gantt and Eisenhower boards (SPEC-0352)

tickets-plan-name = Name
tickets-plan-start = Start
tickets-plan-end = End
tickets-plan-goal = Goal
tickets-plan-not-date = `{ $field }` is a date YYYY-MM-DD, not `{ $text }`
tickets-plan-into = Plan into { $name }
tickets-plan-from = from { $name }
tickets-plan-unestimated-count = { $points }, { $count } unestimated
tickets-plan-group-todo = to do
tickets-plan-group-progress = in progress
tickets-plan-group-done = done
tickets-plan-backlog = Backlog
tickets-plan-backlog-head = Backlog  { $rest }
tickets-plan-new = New Iteration
tickets-plan-edit = Edit Iteration
tickets-plan-ended = ended
tickets-plan-days-left =
    { $count ->
        [one] 1 day left
       *[other] { $count } days left
    }
tickets-plan-burndown-day = { $day } remaining { $remaining }, done { $done }, scope { $scope }, ideal { $ideal }
tickets-plan-burnup-day = { $day } done { $done }, scope { $scope }
tickets-plan-burndown = Burndown
tickets-plan-burnup = Burnup
tickets-plan-unestimated = Unestimated, counted as 0: { $keys }
tickets-plan-unverified =
    { $count ->
        [one] 1 left out for an unverified state
       *[other] { $count } left out for an unverified state
    }
tickets-plan-no-iteration = No iteration yet: New Iteration plans one.
tickets-plan-no-data = not enough data
tickets-plan-mean =
    { $unit ->
        [hours] { $mean } hours, the mean of the last three
       *[points] { $mean } points, the mean of the last three
    }
tickets-plan-velocity-row = { $iteration } ended { $end } done { $done }
tickets-plan-velocity-mean = velocity { $mean }
tickets-plan-velocity = Velocity: { $mean }
tickets-plan-iteration = Iteration
tickets-plan-milestone = { $key } { $title } milestone on { $date }
tickets-plan-bar = { $key } { $title } from { $from } to { $to }
tickets-plan-late =
    { $count ->
        [one] late by 1 days
       *[other] late by { $count } days
    }
tickets-plan-slack =
    { $count ->
        [one] slack 1 days
       *[other] slack { $count } days
    }
tickets-plan-after = after { $keys }
tickets-plan-no-path = No critical path
tickets-plan-path = Critical path: { $path }
tickets-plan-finish = finish { $date }
tickets-plan-cycle = Not scheduled, in a cycle: { $path }
tickets-plan-gantt = Gantt
tickets-plan-due = due { $date }
tickets-plan-matrix-rule =
    { $count ->
        [one] Important: priority high or critical. Urgent: marked urgent, or due within { $count } days.
       *[other] Important: priority high or critical. Urgent: marked urgent, or due within { $count } days.
    }
tickets-plan-eisenhower = Eisenhower
tickets-plan-edit-title = Edit iteration
tickets-plan-new-title = New iteration
tickets-plan-save = Save
tickets-plan-cancel = Cancel
tickets-plan-do-now = Do now
tickets-plan-plan = Plan
tickets-plan-hand-off = Hand off
tickets-plan-later = Later
