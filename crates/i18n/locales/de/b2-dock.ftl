### Die Leiste der Rückfragen im Fenster „AI Chat“ (SPEC-0363).
### protected: bundled texts only
### needs native review

ai-dock-key-pointer-only = Erlauben braucht einen Klick. In dieser Einstellung geben Tasten nichts frei.
ai-dock-key-from-program = Tasten, die ein Programm sendet, geben nichts frei. Drücken Sie die Leertaste auf der Tastatur, oder klicken Sie.
ai-dock-key-not-enter = Die Eingabetaste gibt nie frei. Drücken Sie zweimal die Leertaste, oder klicken Sie.
ai-dock-key-too-soon = Erlauben ist noch nicht aktiv: Warten Sie einen Moment, und drücken Sie dann die Leertaste.
ai-dock-hint-pointer = Freigeben können nur Sie: zum Erlauben klicken.
ai-dock-hint-space = Freigeben können nur Sie: klicken, oder zweimal die Leertaste drücken.
ai-dock-hint-system = Freigeben können nur Sie: klicken, oder die Leertaste drücken und in der Systemprüfung bestätigen.
ai-dock-platform-windows = Windows teilt Ferris IDEA nicht mit, ob eine Taste von der Tastatur oder von einem anderen Programm kommt; Tasten des eigenen UI-Treibers von Ferris IDEA werden abgewiesen.
ai-dock-platform-wayland = Unter Wayland kann Ferris IDEA Tasten der Tastatur nicht von Tasten eines anderen Programms unterscheiden (unter X11 schon); Tasten des eigenen UI-Treibers von Ferris IDEA werden abgewiesen.
ai-dock-press-again-note = Zum Erlauben die Leertaste innerhalb von 2 Sekunden erneut drücken.

ai-dock-check-confirm = Im Dialog des Systems bestätigen …
ai-dock-check-changed = Die Anfrage hat sich inzwischen geändert; nichts wurde erlaubt.
ai-dock-check-refused = Die Systemprüfung wurde nicht bestanden; nichts wurde erlaubt.
ai-dock-check-cancelled = Die Systemprüfung wurde abgebrochen; nichts wurde erlaubt.
ai-dock-check-failed = Die Systemprüfung konnte nicht ausgeführt werden: { $why }
ai-dock-allow-inactive = „Einmal erlauben“ ist noch nicht aktiv: Die Anfrage hat sich gerade geändert. Klicken Sie erneut.
ai-dock-button-inactive = Diese Schaltfläche ist noch nicht aktiv: Die Leiste hat sich gerade geändert. Klicken Sie erneut.
ai-dock-opened = In Ihrem Browser geöffnet.
ai-dock-copied-command = Befehl kopiert
ai-dock-copied-link = Link kopiert.

ai-dock-type-answer = Geben Sie Ihre Antwort unten in das Nachrichtenfeld ein.
ai-dock-asks-you = { $name } fragt Sie
ai-dock-show-terminal = Terminal anzeigen
ai-dock-terminal-waits = Claude Code wartet in seinem Terminal auf Ihre Antwort
ai-dock-pager = { $at } von { $n }
ai-dock-previous = Vorherige Anfrage
ai-dock-next = Nächste Anfrage
ai-dock-details = Details
ai-dock-hide-details = Details ausblenden

ai-dock-wants-command = { $name } möchte einen Befehl ausführen
ai-dock-wants-delete = { $name } möchte eine Datei löschen
ai-dock-wants-move = { $name } möchte eine Datei verschieben
ai-dock-wants-edit =
    { $files ->
        [one] { $name } möchte { $files } Datei bearbeiten
       *[other] { $name } möchte { $files } Dateien bearbeiten
    }
ai-dock-wants-read = { $name } möchte eine Datei lesen
ai-dock-wants-fetch = { $name } möchte etwas aus dem Web abrufen
ai-dock-wants-search = { $name } möchte suchen
ai-dock-wants-approval = { $name } bittet um Ihre Freigabe
ai-dock-calls-it = { $name } nennt es: { $title }
ai-dock-refused-similar = Sie haben in dieser Runde eine ähnliche Anfrage abgelehnt.
ai-dock-in-folder = in { $folder }
ai-dock-in-project = in { $folder }, dem Projektordner
ai-dock-copy-command = Befehl kopieren
ai-dock-line-added = Zeile { $n }, hinzugefügt: { $text }
ai-dock-line-removed = Zeile { $n }, entfernt: { $text }
ai-dock-line-unchanged = Zeile { $n }, unverändert: { $text }
ai-dock-more-lines =
    { $more ->
        [one] { $more } weitere Zeile
       *[other] { $more } weitere Zeilen
    }

ai-dock-scope-command = „Einmal erlauben“ führt genau diesen Befehl ein Mal aus. Beim nächsten wird wieder gefragt.
ai-dock-scope-edit = „Einmal erlauben“ gilt nur für diese Änderung. Beim nächsten Mal wird wieder gefragt.
ai-dock-scope-request = „Einmal erlauben“ gilt nur für diese Anfrage. Beim nächsten Mal wird wieder gefragt.
ai-dock-may-not-ask-again = { $name } fragt dafür möglicherweise nicht erneut.
ai-dock-standing = { $name } bietet auch dauerhafte Freigaben an; Ferris IDEA fragt jedes Mal.
ai-dock-agent-label = Bezeichnung von { $name }: { $label }

ai-dock-dont-allow = Nicht erlauben
ai-dock-dont-allow-why = Nicht erlauben, Grund nennen …
ai-dock-allow-once = Einmal erlauben
ai-dock-press-again-allow = Zum Erlauben erneut Leertaste
ai-dock-allow-spoken-pointer = Einmal erlauben – freigeben können nur Sie; klicken
ai-dock-allow-spoken-space = Einmal erlauben – freigeben können nur Sie; klicken, oder zweimal die Leertaste drücken
ai-dock-allow-spoken-system = Einmal erlauben – freigeben können nur Sie; klicken, oder die Leertaste drücken und bestätigen
ai-dock-not-yet-active = noch nicht aktiv
ai-dock-tell-why = { $name } den Grund nennen (optional)
ai-dock-send-refusal = Nicht erlauben und senden
ai-dock-cancel = Abbrechen

ai-dock-presence-run = Ferris IDEA: { $name } einmal erlauben, { $command } auszuführen
ai-dock-presence-edit = Ferris IDEA: { $name } einmal erlauben, { $path } zu bearbeiten
ai-dock-presence-edit-files =
    { $files ->
        [one] Ferris IDEA: { $name } einmal erlauben, { $files } Datei zu bearbeiten
       *[other] Ferris IDEA: { $name } einmal erlauben, { $files } Dateien zu bearbeiten
    }
ai-dock-presence-other = Ferris IDEA: { $name } einmal erlauben: { $title }
ai-dock-presence-open = Ferris IDEA: { $host } für { $name } öffnen
ai-dock-presence-sign-in = Ferris IDEA: bei { $name } mit { $method } anmelden

ai-dock-keychain = { $name } darf Ihren Anmeldeschlüsselbund lesen.
ai-dock-signing-in = Anmeldung mit { $method } … Schließen Sie sie dort ab, wo { $name } sie geöffnet hat.
ai-dock-wants-open = { $name } möchte öffnen: { $host }
ai-dock-press-again-open = Zum Öffnen erneut Leertaste
ai-dock-open-browser = Im Browser öffnen
ai-dock-open-spoken = { $host } in Ihrem Browser öffnen
ai-dock-copy-link = Link kopieren
ai-dock-cancel-sign-in = Anmeldung abbrechen
ai-dock-needs-sign-in = { $name } braucht Ihre Anmeldung
ai-dock-sign-in-failed = Anmeldung mit { $method } fehlgeschlagen: { $why }.
ai-dock-choose-how = Wählen Sie, wie. { $name } öffnet seine eigene Anmeldung; Ferris IDEA sieht Ihr Passwort oder Ihren Schlüssel nie.
ai-dock-retry = Erneut versuchen: { $method }
ai-dock-sign-in = Anmelden: { $method }
ai-dock-press-again-sign-in = Zum Anmelden erneut Leertaste
ai-dock-more-ways = Weitere Möglichkeiten ({ $n })
