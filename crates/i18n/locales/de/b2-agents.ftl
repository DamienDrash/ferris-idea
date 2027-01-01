### Die Agenten im Fenster „AI Chat“.
### needs native review

b2-agents-working = Arbeitet
b2-agents-needs-approval = Wartet auf Freigabe
b2-agents-needs-input = Wartet auf Eingabe
b2-agents-idle = Untätig
b2-agents-done = Fertig
b2-agents-failed = Fehlgeschlagen
b2-agents-unknown = Unbekannt

b2-agents-session-folder = dessen Sitzungsordner: { $why }
b2-agents-no-settings = kein Einstellungsordner bekannt, daher ist kein Agent eingerichtet
b2-agents-started-in-mode = { $id } läuft im Modus { $mode }, der vor Änderungen fragt; einen anderen wählen Sie unter „Modus“
b2-agents-mode-switch-failed = { $id } konnte nicht auf { $mode } umgestellt werden: { $why }
b2-agents-no-model-name = `{ $model }` ist kein Modellname
b2-agents-claude-code-failed = Claude Code konnte nicht gestartet werden: { $why }
b2-agents-nothing-starts = Es kann nichts gestartet werden: { $why }
b2-agents-not-configured = `{ $agent }` steht nicht in agent-host.toml
b2-agents-start-failed = { $agent } konnte nicht gestartet werden: { $why }
b2-agents-checking = Claude Code wird geprüft …
b2-agents-token-error = Anmeldetoken des Claude Agent: { $why }
b2-agents-answer-unsaved = Die Antwort wurde nicht gespeichert: { $why }
b2-agents-claude-agent-failed = Claude Agent konnte nicht gestartet werden: { $why }
b2-agents-added = { $name } als `{ $id }` in { $file } eingetragen
b2-agents-add-failed = { $name } konnte nicht hinzugefügt werden: { $why }
b2-agents-turn-undone =
    { $files ->
        [one] Runde { $turn } rückgängig: { $files } Datei wiederhergestellt
       *[other] Runde { $turn } rückgängig: { $files } Dateien wiederhergestellt
    }
b2-agents-undo-refused = Rückgängig abgelehnt: { $why }

b2-agents-mode-asks = Fragt vor Änderungen
b2-agents-mode-edits = Bearbeitet ohne Rückfrage
b2-agents-mode-plans = Plant nur
b2-agents-mode-button = Modus: { $words } ({ $mode })
b2-agents-mode-for-claude = Modus für Claude Code
b2-agents-model = Modell
b2-agents-model-for-claude = Modell für Claude Code (leer: dessen Vorgabe)
b2-agents-model-empty = leer: Vorgabe von Claude Code

b2-agents-headless = Headless-CLI, führt einen Prompt aus
b2-agents-terminal-agent = Terminal-Agent in abgeschottetem Terminal
b2-agents-acp = ACP-Agent
b2-agents-no-network = kein Netzwerk
b2-agents-https = HTTPS zu { $hosts }
b2-agents-without = ohne { $features }
b2-agents-tools = Werkzeuge: { $kinds }
b2-agents-budget = Budget { $amount }

b2-agents-log-error = Fehler
b2-agents-log-warning = Warnung
b2-agents-log-info = Info
b2-agents-log-debug = Debug
b2-agents-log-trace = Trace
b2-agents-models-more = { $n } Modelle: { $shown } und { $more } weitere
b2-agents-models =
    { $n ->
        [one] { $n } Modell: { $shown }
       *[other] { $n } Modelle: { $shown }
    }
b2-agents-data-fields =
    Daten des Agenten ({ $n ->
        [one] { $n } Feld
       *[other] { $n } Felder
    })
b2-agents-data-items =
    Daten des Agenten ({ $n ->
        [one] { $n } Eintrag
       *[other] { $n } Einträge
    })
b2-agents-confined-tab = Agent { $id } (abgeschottet)
b2-agents-no-acp = Auf diesem Computer wurde kein weiteres ACP-Programm gefunden.

b2-agents-default = Vorgabe
b2-agents-mode-value = Modus: { $value }
b2-agents-mode-of-agent = Modus des Agenten
b2-agents-model-name = Modell: { $name }
b2-agents-model-of-agent = Modell des Agenten
b2-agents-model-header = Modell: { $header } ⓘ
b2-agents-model-set-by = Modell: von { $agent } festgelegt ⓘ
b2-agents-model-not-chosen = Der Agent antwortet mit einem anderen als dem gewählten Modell
b2-agents-plan-model-set = { $agent } kann das eingestellte Modell nicht verwenden: Ihr Tarif beim Anbieter enthält es nicht. Wählen Sie in den Einstellungen des Agenten ein Modell aus Ihrem Tarif (siehe „Modell: festgelegt“), und starten Sie den Agenten neu.
b2-agents-plan-model-named-set = { $agent } kann das Modell { $model } nicht verwenden: Ihr Tarif beim Anbieter enthält es nicht. Wählen Sie in den Einstellungen des Agenten ein Modell aus Ihrem Tarif (siehe „Modell: festgelegt“), und starten Sie den Agenten neu.
b2-agents-plan-model-choose = { $agent } kann das eingestellte Modell nicht verwenden: Ihr Tarif beim Anbieter enthält es nicht. Wählen Sie unter „Modell“ eines aus Ihrem Tarif.
b2-agents-plan-model-named-choose = { $agent } kann das Modell { $model } nicht verwenden: Ihr Tarif beim Anbieter enthält es nicht. Wählen Sie unter „Modell“ eines aus Ihrem Tarif.
b2-agents-modes = Modi
b2-agents-models-list = Modelle
b2-agents-close = Schließen
b2-agents-no-choice = { $agent } bietet Ferris IDEA keine Modellwahl; er nutzt das Modell aus seinen eigenen Einstellungen. Eine Änderung dort gilt ab der nächsten Sitzung.
b2-agents-no-choice-at = { $agent } bietet Ferris IDEA keine Modellwahl; er nutzt das Modell aus seinen eigenen Einstellungen ({ $place }). Eine Änderung dort gilt ab der nächsten Sitzung.
b2-agents-reported-last = Zuletzt meldete er { $model }.
b2-agents-open-settings = Einstellungen von { $name } öffnen
b2-agents-copy-path = Pfad kopieren
