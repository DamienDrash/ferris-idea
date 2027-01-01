### SQL-Konsolen, SQL-Dateien und die Konsolen anderer Speicher (SPEC-0093, SPEC-0192).
### needs native review

sql-no-export = Kein Ergebnis zum Exportieren: Führen Sie zuerst eine Abfrage aus
sql-running-on = Läuft auf { $connection }: Die Datei liest sich wie { $content }, die Datenquelle ist { $offered } (Datenquelle wählen bindet eine andere)
sql-no-statement = Keine Anweisung am Cursor
sql-counting = Zeilen von `{ $table }` werden gezählt…
sql-not-run = Nicht ausgeführt
sql-session-ended = Die Sitzung der Konsole ist beendet
sql-thread-ended = Der Thread der Anweisung ist beendet
sql-new-console-for = Neue Konsole für
sql-no-console = Konsole konnte nicht angelegt werden: { $error }
sql-open-to-choose = Öffnen Sie eine .sql-Datei, um ihre Datenquelle zu wählen
sql-data-source-reads = Datenquelle (die Datei liest sich wie { $content })
sql-data-source = Datenquelle
sql-choose-data-source = Datenquelle wählen
sql-no-data-source = <keine Datenquelle>
sql-not-bound = Datei konnte nicht zugeordnet werden: { $error }
sql-runs-against = { $file } läuft gegen { $connection }
sql-tx-auto = Tx: Auto
sql-tx-manual = Tx: Manuell
sql-tx-manual-count = Tx: Manuell ({ $n })

sql-history = Verlauf
sql-query-history = Abfrageverlauf
sql-history-empty = Auf dieser Verbindung lief noch keine Anweisung
sql-cancel = Laufende Anweisung abbrechen
sql-cancelling = Laufende Anweisung wird abgebrochen…
sql-cancel-sent = Abbruch angefordert
sql-cancel-failed-why = Abbruch fehlgeschlagen: { $error }
sql-cancel-failed = Abbruch fehlgeschlagen

sql-rolled-back-source =
    { $n ->
        [one] Manuelle Transaktion zurückgerollt ({ $n } Anweisung): Die Datenquelle ist jetzt { $connection }
       *[other] Manuelle Transaktion zurückgerollt ({ $n } Anweisungen): Die Datenquelle ist jetzt { $connection }
    }
sql-rolled-back-auto =
    { $n ->
        [one] Manuelle Transaktion zurückgerollt ({ $n } Anweisung): Die Konsole ist im Modus Auto
       *[other] Manuelle Transaktion zurückgerollt ({ $n } Anweisungen): Die Konsole ist im Modus Auto
    }
sql-committed =
    { $n ->
        [one] { $n } Anweisung committet
       *[other] { $n } Anweisungen committet
    }
sql-rolled-back =
    { $n ->
        [one] { $n } Anweisung zurückgerollt
       *[other] { $n } Anweisungen zurückgerollt
    }
sql-failed = { $sql } fehlgeschlagen: { $error }

sql-need-file = Öffnen Sie eine .sql-Datei und setzen Sie den Cursor auf eine Anweisung
sql-need-connection = Wählen Sie eine Verbindung im Werkzeugfenster Datenbank
sql-explain-one = Explain braucht genau eine Anweisung, die Auswahl hat { $n }
sql-explained-caret = Die Auswahl ist keine ganze Anweisung: Die Anweisung am Cursor wurde erklärt
sql-explained-nothing = Die Auswahl ist keine ganze Anweisung, und der Cursor steht auf keiner
sql-at-caret = Anweisung am Cursor: { $statement }
sql-whole-script =
    { $n ->
        [one] Ganzes Skript ({ $n } Anweisung)
       *[other] Ganzes Skript ({ $n } Anweisungen)
    }
sql-inline-cte = Allgemeinen Tabellenausdruck `{ $name }` einbetten
sql-not-offered = { $refactoring } gibt es in SQL-Dateien nicht. Möglich sind: Umbenennen{ $rename }, Einbetten{ $inline } und die Kontextaktionen.
sql-not-offered-keys = { $refactoring } gibt es in SQL-Dateien nicht. Möglich sind: Umbenennen{ $rename }, Einbetten{ $inline } und die Aktionen von { $keys }.

sql-note-rows =
    { $n ->
        [one] { $time } · 1 Zeile
       *[other] { $time } · { $n } Zeilen
    }
sql-note-affected =
    { $n ->
        [one] { $time } · 1 Zeile betroffen
       *[other] { $time } · { $n } Zeilen betroffen
    }
sql-note-failed = { $time } · fehlgeschlagen
sql-rows =
    { $n ->
        [one] 1 Zeile
       *[other] { $n } Zeilen
    }
sql-rows-affected =
    { $n ->
        [one] 1 Zeile betroffen
       *[other] { $n } Zeilen betroffen
    }
sql-first-rows = erste { $shown } von { $n } Zeilen · { $time }
sql-at-line-column = in Zeile { $line }, Spalte { $column } der Anweisung
sql-at-column = in Spalte { $column }
sql-statements-not-run =
    { $n ->
        [one] 1 Anweisung nicht ausgeführt
       *[other] { $n } Anweisungen nicht ausgeführt
    }
sql-no-rows = Die Abfrage lieferte keine Zeilen
sql-not-found = `{ $name }` wurde nicht gefunden
sql-over = Über { $scope }

sql-no-command = Kein Befehl am Cursor
sql-documents =
    { $n ->
        [one] 1 Dokument in { $ms } ms
       *[other] { $n } Dokumente in { $ms } ms
    }
sql-first-documents =
    { $n ->
        [one] Erstes Dokument in { $ms } ms
       *[other] Erste { $n } Dokumente in { $ms } ms
    }
sql-more-not-run =
    { $n ->
        [one] Nicht ausgeführt: 1 weiterer Befehl
       *[other] Nicht ausgeführt: { $n } weitere Befehle
    }
sql-commands-not-run =
    { $n ->
        [one] Nicht ausgeführt: 1 Befehl
       *[other] Nicht ausgeführt: { $n } Befehle
    }
sql-console-closed = Die Konsole dieses Ergebnisses ist geschlossen; führen Sie den Befehl erneut aus
sql-no-documents = Der Befehl lieferte keine Dokumente
sql-no-store = Keine { $system }-Verbindung: Fügen Sie eine im Werkzeugfenster Datenbank hinzu

compare-reading-schemas = Schemas von `{ $connection }` werden gelesen…
compare-schema-of = Zu vergleichendes Schema von `{ $connection }`
compare-schema-with = Schema von `{ $connection }`, mit dem verglichen wird
compare-not-listed = Die Schemas von `{ $connection }` konnten nicht aufgelistet werden ({ $error }): Verglichen wird das aktuelle Schema
compare-with = `{ $source }` vergleichen mit
compare-object-of = `{ $source }` vergleichen mit einem Objekt aus
compare-select-object = Wählen Sie zum Vergleichen eine Tabelle oder Sicht im Fenster Datenbank
compare-this-connection = { $connection } · diese Verbindung
compare-reading-tables = Tabellen von `{ $target }` werden gelesen…
compare-object-gone = `{ $object }` ist nicht mehr in `{ $source }`
compare-no-other = `{ $target }` hat kein anderes Objekt dieser Art zum Vergleichen
compare-reading-schema = Schema von `{ $connection }` wird gelesen… (Schemalesen abbrechen)
compare-running = `{ $source }` wird mit `{ $target }` verglichen… (Schemalesen abbrechen)
compare-first-action = Vergleichen Sie zuerst zwei Schemas (Schemas vergleichen)
compare-first = Vergleichen Sie zuerst zwei Schemas
compare-script = Migrationsskript: { $path } (Migrationsskript öffnen)
compare-none-running = Es läuft kein Vergleich und kein Schemalesen
compare-diagram-cancelled = Das Lesen des Schemas für das Diagramm wurde abgebrochen
compare-cancelled = Der Vergleich wurde abgebrochen

copy-table-title = Tabelle { $table } kopieren nach…
copy-table-schema = Zielschema
copy-table-table = Zieltabelle
copy-table-schema-hint = Leer: Schema der Tabelle selbst
copy-table-keep = Übernehmen
copy-table-primary-key = Primärschlüssel
copy-table-unique = Unique-Bedingungen
copy-table-not-null = NOT NULL
copy-table-defaults = Standardwerte
copy-table-checks = CHECK-Bedingungen
copy-table-foreign-keys = Fremdschlüssel
copy-table-rows = Zeilen
copy-table-reading = Tabelle wird gelesen…
copy-table-type-name = Geben Sie den Namen der neuen Tabelle ein
copy-table-closed = Die Verbindung wurde geschlossen
copy-table-read-only = Verbindung `{ $connection }` ist schreibgeschützt; nichts wurde kopiert
copy-table-copying = Wird kopiert…
