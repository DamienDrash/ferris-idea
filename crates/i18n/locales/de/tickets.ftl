### Das Werkzeugfenster Tickets (SPEC-0352).
### needs native review

tickets-kind-task = Aufgabe
tickets-kind-bug = Fehler
tickets-kind-finding = Befund
tickets-kind-question = Frage
tickets-kind-epic = Epic
tickets-kind-milestone = Meilenstein
tickets-kind-incident = Störung
tickets-kind-improvement = Verbesserung
tickets-state-proposed = vorgeschlagen
tickets-state-ready = bereit
tickets-state-assigned = zugewiesen
tickets-state-in-progress = in Arbeit
tickets-state-in-review = in Prüfung
tickets-state-done = erledigt
tickets-state-blocked = blockiert
tickets-state-failed = gescheitert
tickets-state-cancelled = abgebrochen
tickets-state-unverified = { $state } (nicht belegt)
tickets-priority-low = niedrig
tickets-priority-normal = normal
tickets-priority-high = hoch
tickets-priority-critical = kritisch

tickets-remote = Tickets entfernter Projekte werden in dieser Version nicht angezeigt.
tickets-reading = Tickets werden gelesen…
tickets-no-match = Kein Ticket passt zu „{ $query }“.
tickets-none-repository = Keine Tickets in der Ablage des Repositorys (.ferris-idea/work/). Agenten und Personen legen sie über MCP an (ticket_create).
tickets-none-private = Keine Tickets in der privaten Ablage dieses Projekts. Agenten und Personen legen sie über MCP an (ticket_create).
tickets-none-open-repository = Keine offenen Tickets in der Ablage des Repositorys (.ferris-idea/work/). „Geschlossene anzeigen“ listet die übrigen auf.
tickets-none-open-private = Keine offenen Tickets in der privaten Ablage dieses Projekts. „Geschlossene anzeigen“ listet die übrigen auf.

tickets-field-title = Titel
tickets-field-kind = Art
tickets-field-state = Status
tickets-field-priority = Priorität
tickets-field-assignee = Zugewiesen an
tickets-field-labels = Labels
tickets-field-description = Beschreibung
tickets-field-created = Angelegt
tickets-field-estimate = Schätzung
tickets-field-iteration = Iteration
tickets-field-start = Beginn
tickets-field-due = Fällig
tickets-field-duration = Dauer
tickets-field-urgent = Dringend
tickets-field-depends-on = Hängt ab von
tickets-created-by = { $time } von { $who }
tickets-points =
    { $n ->
        [one] { $n } Punkt
       *[other] { $n } Punkte
    }
tickets-hours =
    { $n ->
        [one] { $n } Stunde
       *[other] { $n } Stunden
    }
tickets-days =
    { $n ->
        [one] { $n } Tag
       *[other] { $n } Tage
    }
tickets-yes = ja
tickets-urgent = dringend
tickets-not-urgent = nicht dringend
tickets-new = Neues Ticket
tickets-edit = Ticket bearbeiten
tickets-create = Anlegen
tickets-save = Speichern

tickets-move-to = Verschieben nach
tickets-comment = Kommentar
tickets-attachments = Anhänge
tickets-attach-file = Datei anhängen…
tickets-attach = Anhängen
tickets-attachment-text = { $name } · { $bytes } Byte · Text
tickets-attachment-binary = { $name } · { $bytes } Byte · binär
tickets-attachment-unrecorded = nicht verzeichnet
tickets-reveal = Anzeigen
tickets-copy-path = Pfad kopieren
tickets-other-projects = Andere Projekte
tickets-cost-tests = Kosten und Tests

tickets-filter = Filter: { $query }
tickets-lanes-none = ohne Gruppen
tickets-lanes-assignee = nach zuständiger Person
tickets-lanes-kind = nach Art
tickets-board = Board
tickets-over-limit = { $n } über dem Limit
tickets-hidden = ({ $n } ausgeblendet)
tickets-planning-due = unter der Planungsschwelle: { $ready } von { $trigger }
tickets-late =
    { $n ->
        [one] { $n } Tag zu spät
       *[other] { $n } Tage zu spät
    }

tickets-lean = Lean
tickets-lean-new = Neue Verbesserung
tickets-lean-throughput = Durchsatz { $n } ({ $rate } pro Woche)
tickets-lean-lead = Durchlaufzeit: Median { $median } Tage, 85. Perzentil { $high } Tage
tickets-lean-cycle = Bearbeitungszeit: Median { $median } Tage, 85. Perzentil { $high } Tage
tickets-lean-wip = In Arbeit { $wip }, blockiert { $blocked }
tickets-lean-efficiency = Flusseffizienz { $share } %
tickets-lean-unverified =
    { $n ->
        [one] { $n } Ticket ausgelassen: sein Status ist nicht belegt
       *[other] { $n } Tickets ausgelassen: ihr Status ist nicht belegt
    }
tickets-lean-flow = Fluss, letzte { $n } Tage
tickets-lean-stream = Wertstrom  { $share }
tickets-lean-stream-text = Wertstrom: { $states }; { $share }
tickets-lean-work = { $state }: Arbeit { $days } Tage
tickets-lean-wait = { $state }: Warten { $days } Tage
tickets-lean-none = keine erledigten Tickets
tickets-lean-share = { $share } % Arbeit
tickets-lean-cycles = Bearbeitungszeiten
tickets-lean-finished = { $key } erledigt am { $day } nach { $days } Tagen
tickets-lean-few = Zu wenige Daten: { $n } erledigt, { $needed } nötig
tickets-lean-percentiles = { $n } erledigt; 50. Perzentil { $median } Tage, 85. Perzentil { $high } Tage
tickets-kaizen = Kaizen
tickets-kaizen-column = Kaizen: { $column }
tickets-kaizen-todo = Zu erledigen
tickets-kaizen-doing = In Arbeit
tickets-kaizen-done = Erledigt

tickets-roadmap = Roadmap
tickets-roadmap-months = Monate
tickets-roadmap-quarters = Quartale
tickets-roadmap-none = Noch kein Epic: Ein Epic mit Beginn, Fälligkeit oder untergeordneten Tickets ergibt einen Balken.
tickets-children = Untergeordnete Tickets
tickets-children-none = Keine untergeordneten Tickets
tickets-children-list = Untergeordnete Tickets: { $list }
tickets-milestones = Meilensteine
tickets-milestone = Meilenstein { $key } { $title } am { $day }
tickets-milestone-late =
    { $n ->
        [one] Meilenstein { $key } { $title } am { $day }, { $n } Tag zu spät
       *[other] Meilenstein { $key } { $title } am { $day }, { $n } Tage zu spät
    }
tickets-done-of = { $done } von { $all } erledigt
tickets-done-share = { $share } % erledigt
tickets-points-of = { $done } von { $all } Punkten
tickets-bar = { $key } { $title } von { $start } bis { $end }, { $words }
tickets-unscheduled = Ohne Termin
tickets-unscheduled-list = Ohne Termin: { $list }

tickets-export-copy-csv = Als CSV kopieren
tickets-export-copy-markdown = Als Markdown kopieren
tickets-export-save-csv = Als CSV speichern…
tickets-export-save-markdown = Als Markdown speichern…
tickets-export-save-pdf = Als PDF speichern…
tickets-export-copied = Board als { $format } kopiert
tickets-export-nothing = Noch nichts zu exportieren
tickets-export-saved = Board als { $format } gespeichert: { $file }
tickets-export-saved-pdf =
    { $n ->
        [one] Board als PDF gespeichert (1 Seite): { $file }
       *[other] Board als PDF gespeichert ({ $n } Seiten): { $file }
    }
tickets-export-failed = { $file } konnte nicht geschrieben werden: { $why }
tickets-export-no-pdf = Kein PDF: { $why }

tickets-stages = Phasen
tickets-stages-many = höchstens { $n } Phasen
tickets-stages-order = Phase { $n }: Der erste Status steht hinter dem letzten
tickets-stage-no-limit = kein Limit
tickets-stage-limit = Limit { $n }
tickets-stage-to = bis
tickets-stage = Phase { $n }: { $first } bis { $last }, { $limit }
tickets-stages-add = Hinzufügen

tickets-flow = Fluss
tickets-flow-chart = Kumulativer Fluss
tickets-flow-band = Band { $n } von { $all }: { $state }
tickets-flow-range = Kumulativer Fluss von { $first } bis { $last }
tickets-flow-today = Heute: { $counts }
tickets-flow-done = { $n } im Zeitraum erledigt
tickets-flow-unverified = { $n } wegen eines nicht belegten Status ausgelassen

tickets-baseline = Basisplan
tickets-baseline-name = Name des Basisplans
tickets-baseline-save = Basisplan speichern…
tickets-baseline-gone = Der Basisplan `{ $name }` ist nicht in der Ablage
tickets-baseline-no-finish = Kein Ende zum Vergleichen
tickets-baseline-as = Ende wie im Basisplan
tickets-baseline-later =
    { $n ->
        [one] Ende 1 Tag später als im Basisplan
       *[other] Ende { $n } Tage später als im Basisplan
    }
tickets-baseline-earlier =
    { $n ->
        [one] Ende 1 Tag früher als im Basisplan
       *[other] Ende { $n } Tage früher als im Basisplan
    }

tickets-scrumban = Scrumban
tickets-scrumban-all = Alle Tickets
tickets-days-left =
    { $n ->
        [one] noch { $n } Tag
       *[other] noch { $n } Tage
    }
tickets-ended = beendet
tickets-scrumban-none = Noch keine Iteration: „Neue Iteration“ auf dem Scrum-Board plant eine.
tickets-trigger-off = Planungsschwelle aus
tickets-trigger = Planungsschwelle { $n }
tickets-backlog = Backlog
tickets-backlog-count = Backlog  { $n }

tickets-todo-bar = von { $start } bis { $end }
tickets-todo-bar-late =
    { $n ->
        [one] von { $start } bis { $end }, { $n } Tag zu spät
       *[other] von { $start } bis { $end }, { $n } Tage zu spät
    }
tickets-todo-cycle = in einem Kreis
tickets-todo-done = Erledigt: { $key } { $title }
tickets-todo-add = Aufgabe hinzufügen
tickets-todo-timeline = Zeitachse anzeigen

tickets-in-title = Titel
tickets-in-kind = Art
tickets-in-state = Status
tickets-in-priority = Priorität
tickets-in-assignee = Zugewiesen an
tickets-in-labels = Labels
tickets-in-description = Beschreibung
tickets-in-estimate = Schätzung
tickets-in-iteration = Iteration
tickets-in-start = Beginn
tickets-in-due = Fällig
tickets-in-duration = Dauer
tickets-in-urgent = Dringend
tickets-refused-number = `{ $field }` ist eine ganze Zahl, nicht `{ $value }`
tickets-refused-date = `{ $field }` ist ein Datum JJJJ-MM-TT, nicht `{ $value }`
tickets-refused-assignee = Zugewiesen an: { $why }
tickets-changed-by = `{ $field }` von { $who }
tickets-changed-someone = jemandem
tickets-changed = inzwischen geändert: { $list }; nichts wurde geschrieben. Öffnen Sie „Bearbeiten“ erneut, um das Ticket im jetzigen Stand zu sehen
tickets-gone = das Ticket ist nicht mehr da
tickets-secret-file = `{ $name }` enthält anscheinend ein Geheimnis (Passwort, Token oder Schlüssel); Tickets enthalten nie Geheimnisse. Nichts wurde geschrieben
tickets-secret-goal = Das Ziel enthält anscheinend ein Geheimnis; nichts wurde geschrieben
tickets-no-settings = kein Einstellungsordner bekannt
