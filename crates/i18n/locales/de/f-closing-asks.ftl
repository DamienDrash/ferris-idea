### The questions and notices about closing a window and quitting: what ends and what stays
### (SPEC-0261, SPEC-0369 behaviour 14).
### protected: bundled texts only
### needs native review
f3-quit-running = Läuft noch und wird beim Beenden von Ferris IDEA beendet:
f3-quit-stop-question = Laufende Prozesse stoppen und Ferris IDEA beenden?
f3-quit-stop = Stoppen und beenden
f3-quit-save-question = Änderungen vor dem Beenden speichern?
f3-quit-save = Alle speichern und beenden
f3-quit-discard = Beenden ohne Speichern
f3-quit-confirm = Ferris IDEA beenden?
f3-quit = Beenden
f3-more = und { $count } weitere
f3-close-running = Läuft noch und wird beim Schließen des Fensters beendet:
f3-close-stop-question = Laufende Prozesse stoppen und schließen?
f3-close-stop = Stoppen und schließen
f3-close-save-question-one = Änderungen vor dem Schließen von { $project } speichern?
f3-close-save-question-many = Änderungen vor dem Schließen der { $count } Projekte speichern?
f3-close-save = Alle speichern und schließen
f3-close-discard = Schließen ohne Speichern
f3-unsaved-files = { $count ->
    [one] 1 Datei ist nicht gespeichert
   *[other] { $count } Dateien sind nicht gespeichert
}
f3-unsaved-remote = { $count ->
    [one] 1 entfernte Datei ist nicht gespeichert
   *[other] { $count } entfernte Dateien sind nicht gespeichert
}
f3-save-all = Alle speichern
f3-dont-save = Nicht speichern
f3-work-run = { $project }: Ausführungskonfiguration „{ $name }“
f3-work-debug = { $project }: Debug-Sitzung „{ $name }“
f3-work-statement = { $project }: Datenbankanweisung
f3-pending = inzwischen ist noch etwas offen: { $what }
f3-not-saved = nicht gespeichert: { $what }
f3-nothing-closed = Es wurde nichts geschlossen
f3-did-not-quit = Ferris IDEA wurde nicht beendet
f3-not-started = Nicht gestartet: { $name } läuft weiter
