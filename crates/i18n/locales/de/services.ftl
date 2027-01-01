### Das Werkzeugfenster Dienste: Ergebnisse von Abfragen, Dateneditoren, Antworten, Ports (SPEC-0021, SPEC-0099, SPEC-0190).
### needs native review

services-output = Ausgabe
services-ports = Ports
services-response = Antwort
services-plan = Plan
services-schema-diff = Schemavergleich
services-result = Ergebnis { $n }
services-running = Läuft…
services-output-empty = Führen Sie SQL oder eine HTTP-Anfrage aus der Datei mit ⌘↩ (Strg+Enter) aus
services-environment = HTTP-Umgebung
services-environment-short = Umgebung: { $name } ▾
services-environment-name = Umgebung { $name }
services-environment-none = keine

services-ports-none = Kein auf { $host } gestartetes Programm lauscht auf einem Port
services-port-forwarded = Port { $port } → { $local }
services-port-debug = Port { $port } – Debug-Port, den der Debugger über die Sitzung erreicht
services-port-of = Port { $port } – { $kind } – { $command }
services-port-open = Im Browser öffnen
services-port-stop = Weiterleitung beenden
services-port-forward = Weiterleiten

services-rows =
    { $n ->
        [one] 1 Zeile
       *[other] { $n } Zeilen
    }
services-rows-range = { $from }–{ $to } von { $total }
services-rows-none = 0 von { $total }
services-rows-filtered = { $rows } (gefiltert aus { $total })
services-filter = Filter
services-page-size = Seite: { $size } ▾
services-page-size-title = Zeilen pro Seite
services-page-size-all = Alle
services-page-size-default = { $size } (Standard)
services-transpose = Transponieren
services-view-table = Tabelle
services-view-tree = Baum
services-view-text = Text
services-add-row = + Zeile
services-delete-row = − Zeile
services-preview = Vorschau
services-copy-as = Kopieren als: { $format } ▾
services-record = Datensatz
services-export = Exportieren…
services-header-row = Kopfzeile
services-tx = Tx: { $mode } ▾
services-tx-mode = Transaktionsmodus
services-tx-auto = Automatisch
services-tx-manual = Manuell
services-isolation = Isolation
services-isolation-default = Standard der Datenbank

services-values-of = Werte von { $name }
services-values-only = Nur
services-values-all = Alle auswählen

services-side-value = Wert
services-side-summary = Übersicht
services-value-edit = Bearbeiten
services-value-apply = Anwenden (⌘↩)
services-value-cancel = Abbrechen (Esc)

services-line = { $rows } · { $ms } ms
services-loading = wird geladen…
services-editing = bearbeitet `{ $table }`
services-note-where = Ein Dateneditor filtert auf dem Server: Geben Sie die WHERE-Bedingung ein
services-note-isolation = Beenden Sie die Transaktion mit Commit oder Rollback, bevor Sie die Isolation ändern
services-note-one-table = Nur lesbar: Die Abfrage liest nicht aus einer einzelnen Tabelle mit ihrem Schlüssel
services-note-view = Nur lesbar: `{ $name }` ist eine View
services-note-read-only = Nur lesbar: { $why }
services-note-not-a-column = `{ $column }` ist keine Spalte von `{ $table }`
services-note-table-view = Zellen werden in der Tabellenansicht bearbeitet
services-note-no-result = kein Ergebnis
services-note-no-key = Die Tabelle hat keinen Schlüssel: Seiten können sich überschneiden
services-note-closed = die Verbindung wurde geschlossen
services-note-submitting =
    { $n ->
        [one] { $n } Änderung wird übertragen…
       *[other] { $n } Änderungen werden übertragen…
    }
services-note-committed =
    { $n ->
        [one] { $n } Änderung mit Commit gespeichert
       *[other] { $n } Änderungen mit Commit gespeichert
    }
services-note-rolled-back =
    { $n ->
        [one] { $n } Änderung zurückgerollt
       *[other] { $n } Änderungen zurückgerollt
    }
services-note-applied =
    { $n ->
        [one] { $n } Änderung in der Transaktion angewendet; Commit oder Rollback
       *[other] { $n } Änderungen in der Transaktion angewendet; Commit oder Rollback
    }
services-note-batch-failed = Fehlgeschlagen; dieser Stapel wurde zurückgerollt, frühere bleiben: { $why }
services-note-batch-failed-at = Änderung { $n } fehlgeschlagen; dieser Stapel wurde zurückgerollt, frühere bleiben: { $why }
services-note-failed = Fehlgeschlagen, nichts wurde geändert: { $why }
services-note-failed-at = Änderung { $n } fehlgeschlagen, nichts wurde geändert: { $why }
services-said-closed =
    { $n ->
        [one] { $title }: mit offener Transaktion geschlossen; { $n } Änderung zurückgerollt
       *[other] { $title }: mit offener Transaktion geschlossen; { $n } Änderungen zurückgerollt
    }
services-said-auto =
    { $n ->
        [one] { $title }: auf Automatisch umgestellt; { $n } Änderung ohne Commit zurückgerollt
       *[other] { $title }: auf Automatisch umgestellt; { $n } Änderungen ohne Commit zurückgerollt
    }
services-pending = Ausstehende Anweisungen
services-pending-none = Keine ausstehenden Änderungen

services-export-title = Daten exportieren
services-export-formats = Formate
services-export-rows = Zeilen
services-export-selection = Auswahl
services-export-loaded = Geladene Zeilen
services-export-all = Alle Zeilen der Tabelle
services-export-options = Optionen
services-export-options-name = Exportoptionen
services-export-to = Ziel
services-export-file = Datei
services-export-clipboard = Zwischenablage
services-export-do = Exportieren
services-export-reading = Alle Zeilen werden gelesen…
services-export-done =
    { $n ->
        [one] { $n } Zeile nach { $file } exportiert
       *[other] { $n } Zeilen nach { $file } exportiert
    }
services-export-copied =
    { $n ->
        [one] { $n } Zeile in die Zwischenablage kopiert
       *[other] { $n } Zeilen in die Zwischenablage kopiert
    }

services-plan-tree = Baum
services-plan-diagram = Diagramm
services-plan-flame = Flamme
services-plan-raw = Rohtext
services-plan-total = Gesamtkosten
services-plan-startup = Startkosten
services-plan-time = Zeit
services-plan-fit = Einpassen
services-plan-keys = ⌥R wechselt · ↑↓ Schritt · ⌘C kopiert
services-plan-keys-hints = ⌥R wechselt · ↑↓ Schritt · ⌘C kopiert · ⌥H Hinweise
services-plan-measured = Gemessen
services-plan-rolled-back = Gemessen; die Änderungen der Anweisung wurden zurückgerollt
services-plan-more-hints =
    { $n ->
        [one] 1 weiterer Hinweis ▾
       *[other] { $n } weitere Hinweise ▾
    }
services-plan-fewer-hints = weniger Hinweise ▴
services-plan-share = Anteil an den Kosten des Plans
services-plan-hint = ⚠ Hinweis

services-schema-direction = `{ $target }` wird wie `{ $source }`
services-schema-swap = Tauschen
services-schema-open = Skript öffnen
