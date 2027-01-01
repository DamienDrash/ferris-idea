### Was Vorleseprogramme über das Fenster AI Chat sagen (SPEC-0363 Verhalten 68).
### needs native review

ai-spoken-asks-nothing = { $name } arbeitet jetzt ohne Rückfragen
ai-spoken-turn = { $name } hat Runde { $turn } beendet
ai-spoken-turn-files =
    { $n ->
        [one] { $name } hat Runde { $turn } beendet, 1 Datei geändert
       *[other] { $name } hat Runde { $turn } beendet, { $n } Dateien geändert
    }
ai-spoken-active = Allow once ist jetzt aktiv
ai-spoken-answer =
    { $lines ->
        [one] Antwort vollständig, 1 Zeile
       *[other] Antwort vollständig, { $lines } Zeilen
    }
ai-spoken-answer-code = Antwort vollständig, Zeilen: { $lines }, Codeblöcke: { $blocks }
