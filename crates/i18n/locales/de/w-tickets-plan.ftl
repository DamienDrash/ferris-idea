### Tickets: Scrum-, Gantt- und Eisenhower-Board
### needs native review

tickets-plan-name = Name
tickets-plan-start = Beginn
tickets-plan-end = Ende
tickets-plan-goal = Ziel
tickets-plan-not-date = `{ $field }` ist ein Datum JJJJ-MM-TT, nicht `{ $text }`
tickets-plan-into = In { $name } einplanen
tickets-plan-from = aus { $name }
tickets-plan-unestimated-count = { $points }, { $count } ohne Schätzung
tickets-plan-group-todo = Zu erledigen
tickets-plan-group-progress = In Arbeit
tickets-plan-group-done = Fertig
tickets-plan-backlog = Backlog
tickets-plan-backlog-head = Backlog  { $rest }
tickets-plan-new = Neue Iteration
tickets-plan-edit = Iteration bearbeiten
tickets-plan-ended = beendet
tickets-plan-days-left =
    { $count ->
        [one] noch 1 Tag
       *[other] noch { $count } Tage
    }
tickets-plan-burndown-day = { $day }: offen { $remaining }, erledigt { $done }, Umfang { $scope }, ideal { $ideal }
tickets-plan-burnup-day = { $day }: erledigt { $done }, Umfang { $scope }
tickets-plan-burndown = Burndown
tickets-plan-burnup = Burnup
tickets-plan-unestimated = Ohne Schätzung, als 0 gezählt: { $keys }
tickets-plan-unverified =
    { $count ->
        [one] 1 wegen ungeprüftem Status ausgelassen
       *[other] { $count } wegen ungeprüftem Status ausgelassen
    }
tickets-plan-no-iteration = Noch keine Iteration: „Neue Iteration“ plant eine.
tickets-plan-no-data = nicht genug Daten
tickets-plan-mean =
    { $unit ->
        [hours] { $mean } Stunden, Mittel der letzten drei
       *[points] { $mean } Punkte, Mittel der letzten drei
    }
tickets-plan-velocity-row = { $iteration }: beendet { $end }, erledigt { $done }
tickets-plan-velocity-mean = Velocity { $mean }
tickets-plan-velocity = Velocity: { $mean }
tickets-plan-iteration = Iteration
tickets-plan-milestone = { $key } { $title }, Meilenstein am { $date }
tickets-plan-bar = { $key } { $title } von { $from } bis { $to }
tickets-plan-late =
    { $count ->
        [one] 1 Tag zu spät
       *[other] { $count } Tage zu spät
    }
tickets-plan-slack =
    { $count ->
        [one] 1 Tag Puffer
       *[other] { $count } Tage Puffer
    }
tickets-plan-after = nach { $keys }
tickets-plan-no-path = Kein kritischer Pfad
tickets-plan-path = Kritischer Pfad: { $path }
tickets-plan-finish = Ende { $date }
tickets-plan-cycle = Nicht eingeplant, in einem Zyklus: { $path }
tickets-plan-gantt = Gantt
tickets-plan-due = fällig am { $date }
tickets-plan-matrix-rule = Wichtig: Priorität hoch oder kritisch. Dringend: als dringend markiert oder in { $count } Tagen fällig.
tickets-plan-eisenhower = Eisenhower
tickets-plan-edit-title = Iteration bearbeiten
tickets-plan-new-title = Neue Iteration
tickets-plan-save = Speichern
tickets-plan-cancel = Abbrechen
tickets-plan-do-now = Sofort tun
tickets-plan-plan = Einplanen
tickets-plan-hand-off = Abgeben
tickets-plan-later = Später
