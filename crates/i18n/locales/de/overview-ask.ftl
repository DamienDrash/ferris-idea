### „Wartet auf Sie“ in der Übersicht: Anfragen der Agenten und ihre Antworten (SPEC-0392 Verhalten 13 bis 19).
### needs native review

overview-ask-title = Wartet auf Sie ({ $count })
overview-ask-new = { $who } wartet auf Sie

overview-ask-command = { $agent } möchte einen Befehl ausführen
overview-ask-edit = { $count ->
    [one] { $agent } möchte 1 Datei ändern
   *[other] { $agent } möchte { $count } Dateien ändern
}
overview-ask-more-files = { $count ->
    [one] und 1 weitere Datei
   *[other] und { $count } weitere Dateien
}
overview-ask-other = { $agent } bittet um Ihre Freigabe
overview-ask-question = { $agent } hat eine Frage
overview-ask-sign-in = { $agent } braucht Ihre Anmeldung
overview-ask-error = { $agent } hat mit einem Fehler angehalten
overview-ask-in = in { $folder }
overview-ask-in-project = in { $folder }, dem Projektordner
overview-ask-in-copy = in { $folder }, der eigenen Arbeitskopie der Aufgabe
overview-ask-refused-before = Sie haben in dieser Runde eine ähnliche Anfrage abgelehnt.
overview-ask-hidden = Ein Teil dieses Befehls lässt sich hier nicht zeigen: ein Geheimnis oder ein unsichtbares Zeichen. Entscheiden Sie in der Aufgabe.

overview-ask-allow = Einmal erlauben
overview-ask-refuse = Nicht erlauben
overview-ask-show-all = Alle { $count } Zeilen zeigen
overview-ask-open = Aufgabe öffnen
overview-ask-review = Änderung prüfen
overview-ask-answer = In der Aufgabe antworten
overview-ask-sign-in-there = In der Aufgabe anmelden

overview-ask-only-you-click = Nur Sie können freigeben: Klicken Sie zum Erlauben. Genau dieser Befehl läuft ein Mal.
overview-ask-only-you-space = Nur Sie können freigeben: Klicken Sie, oder drücken Sie zweimal die Leertaste. Genau dieser Befehl läuft ein Mal.
overview-ask-only-you-system = Nur Sie können freigeben: Klicken Sie, oder drücken Sie die Leertaste und bestätigen Sie die Systemprüfung. Genau dieser Befehl läuft ein Mal.
overview-ask-not-yet = noch nicht aktiv
overview-ask-not-active = „Einmal erlauben“ war noch nicht aktiv: Die Liste hat sich gerade geändert. Klicken Sie noch einmal.
overview-ask-not-in-view = Nichts wurde erlaubt: Die Anfrage war nicht ganz zu sehen. Sehen Sie sie an, und drücken Sie dann noch einmal.
overview-ask-too-tall = Nichts wurde erlaubt: Dieser Befehl ist höher als die Liste. Erlauben Sie ihn in der Aufgabe.
overview-ask-pointer-only = Erlauben braucht einen Klick. In dieser Einstellung geben Tasten nichts frei.
overview-ask-not-from-keyboard = Tasten, die ein Programm sendet, geben nichts frei. Drücken Sie die Leertaste auf der Tastatur, oder klicken Sie.
overview-ask-not-enter = Die Eingabetaste gibt nie frei. Drücken Sie zweimal die Leertaste, oder klicken Sie.
overview-ask-too-soon = Erlauben ist noch nicht aktiv: Warten Sie einen Moment, und drücken Sie dann die Leertaste.
overview-ask-space-again = Drücken Sie die Leertaste innerhalb von 2 Sekunden noch einmal zum Erlauben.
overview-ask-system = Ferris IDEA: { $agent } einmal erlauben, { $command } auszuführen
overview-ask-system-open = Bestätigen Sie im Dialog des Systems…
overview-ask-system-not-passed = Die Systemprüfung wurde nicht bestanden. Nichts wurde erlaubt.
overview-ask-system-failed = Die Systemprüfung konnte nicht laufen: { $why }

overview-ask-allowed = Sie haben einmal erlaubt: { $command }
overview-ask-refused = Sie haben es nicht erlaubt.
overview-ask-gone = Diese Anfrage gibt es nicht mehr
overview-ask-over = Wartet nicht mehr auf Sie
overview-ask-stop-all = Alle Agenten stoppen
overview-ask-resume = Agenten fortsetzen
