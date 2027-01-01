### Schemata vergleichen, das ER-Diagramm und die Werte eines Speichers.
### needs native review

dbx-est-rows = Zeilen { $n }
dbx-est-cost = Kosten { $n }
dbx-loops = Schleifen { $n }
dbx-actual = tatsächlich { $what }
dbx-op-on = { $operation } auf { $object }
dbx-estimated = Geschätzt: { $what }
dbx-measured = Gemessen: { $what }
dbx-full-scan = Liest die ganze Tabelle
dbx-index = Index { $name } ({ $columns })
dbx-unique-index = eindeutiger Index { $name } ({ $columns })
dbx-index-where = wobei { $condition }
dbx-foreign-key = Fremdschlüssel ({ $columns }) → { $table } ({ $referenced })
dbx-table = Tabelle { $name }
dbx-view = Sicht { $name }
dbx-view-definition = Sicht { $name } (Definition)
dbx-column = Spalte { $column }
dbx-column-change = Spalte { $from } → { $to }
dbx-primary-key = Primärschlüssel ({ $from }) → ({ $to })
dbx-constraint = Constraint { $name } { $definition }
dbx-other-schema = { $name } · anderes Schema
dbx-nothing-to-compare = Nichts zum Vergleich mit `{ $name }`: keine andere { $dialect }-Verbindung und kein anderes Schema
dbx-dependency-name = Abhängigkeitsdiagramm
dbx-er-name = ER-Diagramm
dbx-exported = { $what } nach { $file } exportiert
dbx-copied-exported = { $what } kopiert und nach { $file } exportiert
dbx-export-failed = Export fehlgeschlagen: { $error }
dbx-artifacts =
    { $n ->
        [one] { $n } Artefakt
       *[other] { $n } Artefakte
    }
dbx-dependencies =
    { $n ->
        [one] { $n } Abhängigkeit
       *[other] { $n } Abhängigkeiten
    }
dbx-in-conflict = , { $n } im Konflikt
dbx-tables =
    { $n ->
        [one] { $n } Tabelle
       *[other] { $n } Tabellen
    }
dbx-relationships =
    { $n ->
        [one] { $n } Beziehung
       *[other] { $n } Beziehungen
    }
dbx-not-shown = { $from } → { $to } (nicht gezeigt)
dbx-fit = Einpassen
dbx-layout = Anordnen
dbx-export = Exportieren ▾
dbx-dependency-title = Abhängigkeitsdiagramm
dbx-er-title = ER-Diagramm

dbx-reading = Wird gelesen…
dbx-not-read = Nicht gelesen
dbx-reading-page = Seite { $page } wird gelesen…
dbx-documents =
    { $n ->
        [one] { $n } Dokument
       *[other] { $n } Dokumente
    }
dbx-page-more = Seite { $page } · { $count } Dokumente, weitere folgen
dbx-page-last = Seite { $page }, die letzte · { $count } Dokumente
dbx-spans = die Änderung betrifft Projektfenster verschiedener Art; pro Fenster anwenden
dbx-no-settings-folder = kein Einstellungsordner für entfernte Projekte
dbx-not-project-window = das Fenster ist kein Projektfenster
dbx-not-this-computer = das Fenster hat kein Projekt dieses Rechners
dbx-typing-late = die Eingaben des Fensters erreichten den Speicher nicht rechtzeitig
dbx-key-not-text = Der Name dieses Schlüssels ist kein Text; in einer Konsole lesen
dbx-connection-changed = Die Verbindung „{ $name }“ wurde geändert oder entfernt; erneut aus dem Baum öffnen
dbx-session-ended-write = die Sitzung des Tabs ist beendet; ob die Änderung geschrieben wurde, zeigt erneutes Lesen
dbx-session-ended = die Sitzung des Tabs ist beendet
dbx-no-documents = der Befehl lieferte keine Dokumente
