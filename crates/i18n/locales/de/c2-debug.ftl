### Das Werkzeugfenster Debug, seine Konsolenzeilen und der Start einer Debug-Sitzung.
### needs native review

debug-attaching = Anhängen an { $target }…
debug-eval-hint = Auswerten ({ $eval }) · Beobachten ({ $watch })
debug-evaluate-not-paused = Auswerten nicht möglich: Das Programm ist nicht angehalten
debug-set-not-paused = Setzen nicht möglich: Das Programm ist nicht angehalten
debug-finished = Prozess mit Exit-Code { $code } beendet
debug-stopped = Debuggen beendet
debug-detached = Getrennt; das Programm läuft weiter
debug-cannot-show = (nicht anzeigbar: { $error })
debug-code-changed-line = Code geändert: „Geänderte Klassen neu laden“ lädt ihn ins Programm
debug-no-class-changed = Geänderte Klassen neu laden: keine Klasse geändert
debug-reloaded =
    { $n ->
        [one] { $n } Klasse neu geladen: { $names }
       *[other] { $n } Klassen neu geladen: { $names }
    }
debug-reload-failed = Neuladen der geänderten Klassen fehlgeschlagen: { $error }
debug-watchpoint-failed = Feld-Watchpoint: { $error }
debug-cannot-debug = Debuggen nicht möglich: { $error }
debug-file-errors =
    { $n ->
        [one] { $name } ({ $n } Fehler)
       *[other] { $name } ({ $n } Fehler)
    }
debug-fix-errors = Geänderte Klassen neu laden: zuerst die Fehler beheben: { $files }
debug-referring = Verweise auf { $name }
debug-inspect = { $name } untersuchen
debug-run-not-paused = Ausführen nicht möglich: Das Programm ist nicht angehalten
debug-starting = Wird gestartet…
debug-running = Läuft
debug-paused = Angehalten ({ $reason })
debug-console-name = Debug-Konsole
debug-mark-as = Markieren als
debug-set-to = Setzen auf
debug-show-as = { $kind } anzeigen als
debug-no-frames = Keine Frames
debug-frames-when-paused = Frames erscheinen, wenn das Programm angehalten ist
debug-tab-variables = Threads und Variablen
debug-tab-console = Konsole
debug-code-changed = Code geändert: { $names }
debug-reload-classes = Geänderte Klassen neu laden
debug-no-group = (keine Gruppe)

debug-folder-failed = { $name }: Ordner `{ $folder }`: { $why }
debug-no-chrome = Debuggen im Browser nicht möglich: Chrome oder Chromium ist nicht installiert (oder FERRIS_IDEA_CHROME setzen)
debug-field-watchpoint-on = Feld-Watchpoint auf { $field }
debug-not-in-workspace = { $file } liegt nicht im Arbeitsbereich

debug-no-variables = der Frame hat keine Variablen
debug-resumed-by = fortgesetzt von { $who }
