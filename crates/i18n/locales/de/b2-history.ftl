### Das Werkzeugfenster der Agentensitzungen.
### needs native review

b2-history-remote = Der Sitzungsverlauf wird nur für Projekte auf diesem Rechner angezeigt
b2-history-empty = Für dieses Projekt sind keine Agentensitzungen aufgezeichnet
b2-history-no-folder = Kein Einstellungsordner: Der Sitzungsverlauf kann nicht gelesen werden
b2-history-pause = Pause
b2-history-play = Abspielen
b2-history-step = Schritt
b2-history-speed = Tempo { $speed }×
b2-history-timeline = Zeitleiste
b2-history-refresh = Aktualisieren
b2-history-sessions = Sitzungen
b2-history-calls =
    { $n ->
        [one] { $n } Aufruf
       *[other] { $n } Aufrufe
    }
b2-history-errors = { $n } Fehler
b2-history-refused = { $n } abgelehnt
b2-history-truncated = gekürzt
b2-history-no-price = kein Preis
b2-history-no-gates = Keine Prüfschranken aufgezeichnet
b2-history-passed = { $n } bestanden
b2-history-passed-failed = { $passed } bestanden · { $failed } fehlgeschlagen: { $names }
b2-history-cost-unknown-turns =
    { $n ->
        [one] Kosten unbekannt: { $n } Runde meldete keinen Verbrauch
       *[other] Kosten unbekannt: { $n } Runden meldeten keinen Verbrauch
    }
b2-history-no-cost = Keine Kosten aufgezeichnet
b2-history-partly = teils ohne Preis
b2-history-unknown-for =
    { $n ->
        [one] unbekannt für { $n } Runde
       *[other] unbekannt für { $n } Runden
    }
b2-history-totals = { $input } Tokens ein · { $out } Tokens aus · { $price } · { $models }
b2-history-client = Client
b2-history-started = Gestartet
b2-history-calls-label = Aufrufe
b2-history-gates = Prüfschranken
b2-history-cost = Kosten
b2-history-unreadable = Unlesbar
b2-history-lines =
    { $n ->
        [one] { $n } Zeile
       *[other] { $n } Zeilen
    }
b2-history-line = { $label }: { $value }
b2-history-start = Start · { $client }
b2-history-format = Format { $version }
b2-history-turn = Runde { $turn } · { $reason } · { $duration }
b2-history-prompt-chars =
    { $n ->
        [one] { $n } Zeichen im Prompt
       *[other] { $n } Zeichen im Prompt
    }
b2-history-cost-unknown = Kosten unbekannt
b2-history-ok = ok
b2-history-error = Fehler
b2-history-was-refused = abgelehnt
b2-history-cancelled = abgebrochen
b2-history-tool-line = { $tool } · { $outcome } · { $duration } · { $bytes } Byte
b2-history-context = Kontext · { $target }
b2-history-pieces = { $pieces } Teile · { $chars } Zeichen
b2-history-change-set = Change Set · { $id } · { $state }
b2-history-gate = Prüfschranke · { $gate } · { $result }
b2-history-gate-passed = bestanden
b2-history-gate-failed = fehlgeschlagen
b2-history-findings =
    { $n ->
        [one] { $n } Befund
       *[other] { $n } Befunde
    }
b2-history-cost-line = Kosten · { $model }
b2-history-tokens = { $input } Tokens ein · { $out } Tokens aus · { $price }
b2-history-estimate-unbilled = (Schätzung, nicht berechnet)
b2-history-estimate = (Schätzung)
b2-history-limit = Grenze: { $reason }
