### KI-Chat: was gesendet wird und was vorher fragt (SPEC-0138, SPEC-0313, SPEC-0363).
### needs native review

ai-chat-asks-nothing-sent = Solange sie aus sind, wird nichts an einen KI-Dienst gesendet.
ai-chat-asks-offered = Die offene Datei wird unter der Unterhaltung angeboten; sie wird nur gesendet, wenn Sie sie anklicken. „+“ hängt Dateien, ein Symbol, eine Auswahl, Probleme, Terminalausgabe, einen Commit, den Git-Diff oder die Projektstruktur an; @ wählt eine Datei.
ai-chat-asks-context-on = Geht mit der nächsten Frage mit; Klick lässt sie weg
ai-chat-asks-context-off = Wird nicht gesendet; Klick sendet sie mit der nächsten Frage
ai-chat-asks-sharing = Geteilt: { $tabs } — der letzte Befehl geht mit jeder Frage mit, wenn er sich geändert hat
ai-chat-asks-terminal = Schreibt den Befehl ins Terminal; er läuft erst, wenn Sie Enter drücken

ai-chat-asks-apply-to = Auf { $file } anwenden
ai-chat-asks-apply-same = { $file } enthält diesen Code schon
ai-chat-asks-apply-changes =
    { $added ->
        [one] Änderungen an { $file }: { $added } Zeile hinzugefügt, { $deleted } entfernt — vor dem Anwenden ändert sich nichts
       *[other] Änderungen an { $file }: { $added } Zeilen hinzugefügt, { $deleted } entfernt — vor dem Anwenden ändert sich nichts
    }
ai-chat-asks-apply = Änderungen anwenden
ai-chat-asks-cancel = Abbrechen

ai-chat-asks-link = Link öffnen
ai-chat-asks-link-open = Diese Adresse im Browser öffnen?
ai-chat-asks-link-refused = Aus dem Chat öffnen sich nur Adressen mit http und https.
ai-chat-asks-open = Öffnen

ai-chat-asks-no-questions = ohne Rückfragen
ai-chat-asks-keychain = darf Ihren Anmelde-Schlüsselbund lesen
ai-chat-asks-reason = Grund für „Nicht erlauben“
ai-chat-asks-token = Anmelde-Token…
