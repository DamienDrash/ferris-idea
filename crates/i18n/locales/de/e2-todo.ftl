### Das TODO-Werkzeugfenster (SPEC-0369).
### needs native review
todo-scanning = Projekt wird nach TODO-Einträgen durchsucht…
todo-remote = TODO-Einträge gibt es für entfernte Projekte nicht.
todo-no-file = Im Editor ist keine Datei geöffnet.
todo-not-open = Das TODO-Werkzeugfenster ist nicht geöffnet
todo-all = Alle
todo-project = Projekt
todo-current-file = Aktuelle Datei
todo-items =
    { $n ->
        [one] 1 Eintrag
       *[other] { $n } Einträge
    }
todo-totals =
    { $items } in { $n ->
        [one] { $n } Datei
       *[other] { $n } Dateien
    }
todo-none = Keine TODO-Einträge gefunden.
todo-none-for = Keine TODO-Einträge für das Muster { $pattern }.
todo-cut = Die Liste endet bei { $max } Einträgen; es kann mehr geben.
todo-not-read =
    { $n ->
        [one] 1 Datei nicht gelesen (binär, zu groß oder unlesbar).
       *[other] { $n } Dateien nicht gelesen (binär, zu groß oder unlesbar).
    }
todo-not-checked =
    { $n ->
        [one] 1 Datei mit Treffer nicht geprüft: unbekannte Kommentarsyntax.
       *[other] { $n } Dateien mit Treffer nicht geprüft: unbekannte Kommentarsyntax.
    }
