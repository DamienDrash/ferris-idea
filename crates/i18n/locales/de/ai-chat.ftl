### Das Fenster KI-Chat (SPEC-0138, SPEC-0363, SPEC-0368).
### needs native review

ai-chat-title = KI-Chat

ai-chat-attach = Anhängen
ai-chat-attach-tip = Kontext anhängen
ai-chat-attach-file = Aktuelle Datei
ai-chat-attach-selection = Auswahl
ai-chat-attach-problems = Probleme
ai-chat-attach-terminal = Terminal (letzter Befehl)
ai-chat-attach-diff = Git-Diff
ai-chat-attach-files = Dateien…
ai-chat-attach-symbol = Symbol…
ai-chat-attach-commit = Commit…
ai-chat-attach-structure = Projektstruktur
ai-chat-attachment-remove = Anhang entfernen

ai-chat-conversation = Unterhaltung
ai-chat-you = Sie
ai-chat-assistant = Assistent
ai-chat-regenerate = Neu erzeugen
ai-chat-copied = Kopiert
ai-chat-copy-answer = Antwort kopieren
ai-chat-copied-answer = Antwort kopiert
ai-chat-answer-previous = Vorherige Antwort
ai-chat-answer-next = Nächste Antwort
ai-chat-newest = Neueste ↓
ai-chat-ask-heading = Fragen Sie zu Ihrem Code.
ai-chat-rule = Trennlinie
ai-chat-table-size = { $columns } Spalten, { $rows } Zeilen

ai-chat-code-text = Text
ai-chat-code-more = Die Zeilen gehen weiter; seitlich scrollen
ai-chat-code-shown = { $shown } von { $total } px sichtbar
ai-chat-code-insert = Am Cursor einfügen
ai-chat-code-replace = Auswahl ersetzen
ai-chat-code-terminal = Ins Terminal einfügen
ai-chat-code-apply-ask = Anwenden…

ai-chat-model-none = Nicht eingerichtet
ai-chat-model-off = Aus
ai-chat-model-plan = Claude · Ihr Abo
ai-chat-model-key = { $model } · API-Schlüssel
ai-chat-model-local = { $model } · lokal
ai-chat-model-off-why = Die KI-Funktionen sind aus: Einstellungen › Tools › AI Assistant.
ai-chat-model-through = Über { $name }
ai-chat-model-through-plan = Über Claude Code mit Ihrem Claude-Abo
ai-chat-model-through-version = Über Claude Code { $version } mit Ihrem Claude-Abo
ai-chat-model-through-named = Über Claude Code mit Ihrem Claude-Abo ({ $plan })
ai-chat-model-through-both = Über Claude Code { $version } mit Ihrem Claude-Abo ({ $plan })
ai-chat-model-signed-out = Claude Code ist nicht angemeldet.

ai-chat-choose = Wählen Sie, was der Chat verwendet.
ai-chat-off = Die KI-Funktionen sind aus.
ai-chat-open-settings = KI-Einstellungen öffnen
ai-chat-sign-in = Melden Sie sich bei Claude Code an, um mit Ihrem Claude-Abo zu chatten.
ai-chat-ended = Diese Sitzung ist beendet. Zum Weitermachen neu starten.
ai-chat-restart = Sitzung neu starten
ai-chat-choose-model = Wählen Sie unten unter Modell ein anderes Modell.

ai-chat-send = Senden
ai-chat-queue = Einreihen
ai-chat-question = Frage
ai-chat-question-hint = Frage stellen…
ai-chat-keys-send = ↩ sendet · ⇧↩ neue Zeile
ai-chat-keys-queue = ↩ reiht ein · ⇧↩ neue Zeile
ai-chat-message = Nachricht an den Agenten
ai-chat-message-answer = Nachricht an den Agenten: Er wartet auf Ihre Antwort
ai-chat-message-hint = Nachricht an { $name }…
ai-chat-answer-hint = { $name } antworten…
ai-chat-add-file = + Datei
ai-chat-add-file-name = Offene Datei anhängen
ai-chat-add-selection = + Auswahl
ai-chat-add-selection-name = Auswahl anhängen
ai-chat-context-remove = { $label } entfernen
ai-chat-terminal-line = Im Terminal von Claude Code schreiben
ai-chat-show-terminal = Terminal zeigen

ai-chat-answering = { $name } antwortet · { $secs } s
ai-chat-stop = Stoppen
ai-chat-stop-key = Stoppen { $key }
ai-chat-menu-log = Protokoll des Agenten
ai-chat-menu-close = Sitzung schließen
ai-chat-menu-inbox = Eingang öffnen

ai-chat-thought = { $secs } s nachgedacht
ai-chat-start = Details zum Start
ai-chat-plan = Plan · { $done } von { $all } erledigt
ai-chat-less = Weniger zeigen
ai-chat-full = Ganzen Text zeigen
ai-chat-full-lines =
    { $n ->
        [one] Ganzen Text zeigen (1 weitere Zeile)
       *[other] Ganzen Text zeigen ({ $n } weitere Zeilen)
    }
ai-chat-text-full = ganzer Text
ai-chat-text-summary = Kurzfassung
ai-chat-tool-done = fertig
ai-chat-tool-failed = fehlgeschlagen
ai-chat-tool-running = läuft
ai-chat-seconds = { $secs } s

ai-chat-turn-done =
    { $n ->
        [one] Runde { $turn } fertig · { $time } · 1 Datei geändert
       *[other] Runde { $turn } fertig · { $time } · { $n } Dateien geändert
    }
ai-chat-turn-undone =
    { $n ->
        [one] Runde { $turn } rückgängig gemacht · 1 Datei zurückgesetzt
       *[other] Runde { $turn } rückgängig gemacht · { $n } Dateien zurückgesetzt
    }
ai-chat-turn-added = hinzugefügt
ai-chat-turn-modified = geändert
ai-chat-turn-deleted = gelöscht
ai-chat-turn-by-command = von einem Befehl geändert
ai-chat-turn-review = Änderungen ansehen
ai-chat-turn-undo = Runde { $turn } rückgängig machen

ai-chat-queue-item = { $at } von { $n }: { $text }
ai-chat-queue-chips =
    { $n ->
        [one] 1 Anhang
       *[other] { $n } Anhänge
    }
ai-chat-queue-added = Eingereiht an Position { $at } von { $n }
ai-chat-queue-moved = An Position { $at } von { $n } verschoben
ai-chat-queue-back = An Position { $at } von { $n } zurückgelegt
ai-chat-queue-removed = Aus der Warteschlange entfernt; ⌘Z holt es zurück
ai-chat-queue-resume = Fortsetzen
ai-chat-queue-resume-name = Warteschlange fortsetzen
ai-chat-queue-pause = Anhalten
ai-chat-queue-pause-name = Warteschlange anhalten
ai-chat-queue-list = Nachrichten in der Warteschlange: { $n }
ai-chat-queue-edit = Bearbeiten
ai-chat-queue-edit-name = Nachricht { $at } der Warteschlange bearbeiten
ai-chat-queue-remove-name = Nachricht { $at } aus der Warteschlange entfernen
ai-chat-queue-drag = Zum Umordnen ziehen: { $name }
ai-chat-queue-menu = Nachricht in der Warteschlange
ai-chat-queue-top = Ganz nach oben
ai-chat-queue-bottom = Ganz nach unten

ai-chat-usage = Verbrauch und Limits
ai-chat-usage-thousands = .
ai-chat-usage-decimal = {","}
ai-chat-usage-turn = Runde { $turn }
ai-chat-usage-in = { $n } Token Eingabe
ai-chat-usage-in-cache = { $n } Token Eingabe ({ $cached } aus dem Cache)
ai-chat-usage-out = { $n } Ausgabe
ai-chat-usage-out-only = { $n } Token Ausgabe
ai-chat-usage-no-tokens = Token nicht gemeldet
ai-chat-usage-cost = etwa ${ $cost } zu API-Preisen
ai-chat-usage-no-cost = Kosten nicht gemeldet
ai-chat-usage-none = Runde { $turn }: { $name } hat keinen Verbrauch gemeldet.
ai-chat-usage-estimate = Eine Schätzung. Ihr Abo wird nicht nach Token abgerechnet.
ai-chat-usage-no-limits = { $name } hat die Limits Ihres Abos nicht gemeldet.
ai-chat-usage-extra = Zusätzlicher Verbrauch läuft
ai-chat-usage-as-of = Stand { $time }
ai-chat-limit = Limit
ai-chat-limit-week = Wochenlimit
ai-chat-limit-hours = 5-Stunden-Limit
ai-chat-limit-named = Limit { $name }
ai-chat-limit-is = { $limit }: { $state }
ai-chat-limit-within = im Rahmen
ai-chat-limit-close = nahe am Limit
ai-chat-limit-reached = Limit erreicht
ai-chat-limit-unknown = Zustand nicht gemeldet
ai-chat-limit-used = { $n } % verbraucht
ai-chat-limit-resets = neu ab { $when }
ai-chat-when = { $weekday }, { $day }. { $month }, { $time }
ai-chat-weekday =
    { $n ->
        [0] Do
        [1] Fr
        [2] Sa
        [3] So
        [4] Mo
        [5] Di
       *[6] Mi
    }
ai-chat-month =
    { $n ->
        [0] Jan.
        [1] Feb.
        [2] März
        [3] Apr.
        [4] Mai
        [5] Juni
        [6] Juli
        [7] Aug.
        [8] Sep.
        [9] Okt.
        [10] Nov.
       *[11] Dez.
    }
ai-chat-tab-local = Lokal
ai-chat-queue-stopped = Angehalten nach dem Stoppen
ai-chat-queue-ended = Angehalten: { $name } ist beendet
ai-chat-queue-ended-chat = Angehalten: Der Assistent ist beendet
ai-chat-queue-failed = Angehalten: nicht gesendet: { $why }
ai-chat-queue-waits = Wartet, bis Sie { $name } antworten
ai-chat-queue-waits-chat = Wartet, bis Sie dem Assistenten antworten
ai-chat-queue-order = Eingereiht ({ $n }) · wird in dieser Reihenfolge gesendet
ai-chat-queue-why-hidden = zum Senden den Chat zeigen
ai-chat-queue-why-unknown = die Frage konnte nicht gesendet werden
ai-chat-queue-by-you = von Ihnen
ai-chat-queue-by = hinzugefügt von { $name }
