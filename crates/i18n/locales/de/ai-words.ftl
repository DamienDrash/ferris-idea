### Zustände der KI-Sitzungen (SPEC-0363).
### needs native review

ai-words-working = Arbeitet
ai-words-silent = Kein Lebenszeichen
ai-words-approval = Braucht Freigabe
ai-words-input = Braucht Eingabe
ai-words-sign-in = Anmeldung nötig
ai-words-error = Fehler
ai-words-ready = Bereit
ai-words-done = Fertig
ai-words-stopped = Gestoppt
ai-words-group-needs-you = Wartet auf Sie
ai-words-group-running = Läuft
ai-words-group-idle = Chats und ruhende
ai-words-group-earlier = Frühere Sitzungen von Claude Code

ai-words-seconds = { $n } s
ai-words-minutes = { $n } min

ai-words-is-working = { $name } arbeitet
ai-words-is-answering = { $name } antwortet
ai-words-is-starting = { $name } startet
ai-words-is-signing-in = { $name } meldet sich an
ai-words-is-asking = { $name } stellt Ihnen eine Frage
ai-words-silent-for = { $name } hat seit { $age } nichts gesendet
ai-words-silent-since = { $name } hat seit { $time } Uhr nichts gesendet
ai-words-answer-terminal = { $name } wartet im Terminal auf Ihre Antwort
ai-words-wait-terminal = { $name } wartet im Terminal auf Sie
ai-words-asks = { $name } hat eine Frage an Sie
ai-words-needs-sign-in = { $name }: Bitte melden Sie sich an
ai-words-exit-code = { $name } wurde unerwartet beendet (Exit-Code { $code })
ai-words-signal = { $name } wurde durch ein Signal beendet
ai-words-limit = { $name } hat angehalten: { $limit }
ai-words-refused = { $name } hat abgelehnt weiterzumachen
ai-words-has-error = { $name } hat einen Fehler
ai-words-ready-question = { $name } ist bereit für Ihre nächste Frage
ai-words-ready-first = { $name } ist bereit für Ihre erste Nachricht
ai-words-ready-next = { $name } ist bereit für Ihre nächste Nachricht
ai-words-earlier = { $name } hat diese Sitzung in einem früheren Lauf beendet
ai-words-turn-done = { $name } hat Runde { $turn } beendet
ai-words-ended = { $name } ist beendet
ai-words-you-stopped = Sie haben { $name } gestoppt

ai-words-step-on =
    { $kind ->
        [read] { $name } liest { $target }
        [edit] { $name } bearbeitet { $target }
        [delete] { $name } löscht { $target }
        [move] { $name } verschiebt { $target }
        [search] { $name } sucht { $target }
        [execute] { $name } führt aus: { $target }
        [fetch] { $name } ruft ab: { $target }
        [think] { $name } denkt nach
       *[other] { $name } verwendet ein Werkzeug: { $target }
    }
ai-words-step =
    { $kind ->
        [read] { $name } liest
        [edit] { $name } bearbeitet
        [delete] { $name } löscht
        [move] { $name } verschiebt
        [search] { $name } sucht
        [execute] { $name } führt etwas aus
        [fetch] { $name } ruft etwas ab
        [think] { $name } denkt nach
       *[other] { $name } verwendet ein Werkzeug
    }
ai-words-did-on =
    { $kind ->
        [read] { $target } gelesen
        [edit] { $target } bearbeitet
        [delete] { $target } gelöscht
        [move] { $target } verschoben
        [search] { $target } gesucht
        [execute] { $target } ausgeführt
        [fetch] { $target } abgerufen
        [think] Nachgedacht
       *[other] { $target }
    }
ai-words-did =
    { $kind ->
        [read] Gelesen
        [edit] Bearbeitet
        [delete] Gelöscht
        [move] Verschoben
        [search] Gesucht
        [execute] Ausgeführt
        [fetch] Abgerufen
        [think] Nachgedacht
       *[other] Werkzeug verwendet
    }
ai-words-does-on =
    { $kind ->
        [read] Liest { $target }
        [edit] Bearbeitet { $target }
        [delete] Löscht { $target }
        [move] Verschiebt { $target }
        [search] Sucht { $target }
        [execute] Führt aus: { $target }
        [fetch] Ruft ab: { $target }
        [think] Denkt nach
       *[other] { $target }
    }
ai-words-does =
    { $kind ->
        [read] Liest
        [edit] Bearbeitet
        [delete] Löscht
        [move] Verschiebt
        [search] Sucht
        [execute] Führt aus
        [fetch] Ruft ab
        [think] Denkt nach
       *[other] Werkzeug verwendet
    }
ai-words-could-not-on =
    { $kind ->
        [read] { $target } konnte nicht gelesen werden
        [edit] { $target } konnte nicht bearbeitet werden
        [delete] { $target } konnte nicht gelöscht werden
        [move] { $target } konnte nicht verschoben werden
        [search] Suche nach { $target } fehlgeschlagen
        [execute] { $target } konnte nicht ausgeführt werden
        [fetch] { $target } konnte nicht abgerufen werden
        [think] Nachdenken fehlgeschlagen
       *[other] { $target }
    }
ai-words-could-not =
    { $kind ->
        [read] Lesen fehlgeschlagen
        [edit] Bearbeiten fehlgeschlagen
        [delete] Löschen fehlgeschlagen
        [move] Verschieben fehlgeschlagen
        [search] Suche fehlgeschlagen
        [execute] Ausführen fehlgeschlagen
        [fetch] Abrufen fehlgeschlagen
        [think] Nachdenken fehlgeschlagen
       *[other] Werkzeug verwendet
    }
ai-words-asked = Hat Ihnen eine Frage gestellt
