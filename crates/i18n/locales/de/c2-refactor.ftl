### Der Umbenennen-Dialog eines Datenbankobjekts und die SQL-Refactorings.
### needs native review

refactor-type-new-type = Den neuen Typ eingeben
refactor-type-new-name = Den neuen Namen eingeben
refactor-db-renaming = Wird umbenannt…
refactor-new-type = Neuer Typ
refactor-new-name = Neuer Name
refactor-places =
    { $n ->
        [one] { $n } Stelle
       *[other] { $n } Stellen
    }
refactor-files-change =
    { $n ->
        [one] in { $n } Datei wird geändert
       *[other] in { $n } Dateien werden geändert
    }
refactor-ambiguous-stay =
    { $n ->
        [one] ; { $n } mehrdeutige Stelle bleibt
       *[other] ; { $n } mehrdeutige Stellen bleiben
    }
refactor-statement = Anweisung
refactor-changes =
    { $n ->
        [one] { $n } Änderung
       *[other] { $n } Änderungen
    }
refactor-include = , klicken zum Einbeziehen
refactor-line-reason = · Zeile { $line }: { $reason }
refactor-derived = Namen, die den alten Namen enthalten
refactor-do = Refaktorieren
refactor-open-bundle = Zuerst eine .properties-Datei eines Ressourcenbündels öffnen
refactor-not-bundle = Keine .properties-Datei eines Ressourcenbündels
refactor-choose-connection = Im Werkzeugfenster Datenbank eine Verbindung wählen
refactor-schema-failed = Schema von { $name } ließ sich nicht lesen
refactor-caret-on-column = Cursor auf eine Spalte setzen, um den Typ zu ändern
refactor-expand-columns = Spaltenliste ausschreiben
refactor-inlined = `{ $name }` eingesetzt
refactor-inline-caret = Inline: Cursor auf den Namen einer WITH-Abfrage setzen
refactor-inline-why = Inline: { $why }
refactor-type-now = { $column } ist jetzt { $kind }
refactor-db-renamed =
    { $n ->
        [one] { $old } in { $new } umbenannt: { $n } Stelle geändert
       *[other] { $old } in { $new } umbenannt: { $n } Stellen geändert
    }
refactor-ambiguous-left =
    { $n ->
        [one] , { $n } mehrdeutige Stelle belassen
       *[other] , { $n } mehrdeutige Stellen belassen
    }
refactor-skipped = ; inzwischen geändert, nicht bearbeitet: { $files }
refactor-derived-renamed =
    { $n ->
        [one] ; { $n } Constraint- oder Indexname umbenannt
       *[other] ; { $n } Constraint- und Indexnamen umbenannt
    }
refactor-undo-hint = ; { $undo } in einer offenen Datei nimmt ihre Änderung zurück, den alten Text der anderen zeigt der Verlauf
refactor-undo-word = Rückgängig
