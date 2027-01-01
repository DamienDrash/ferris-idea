### Der KI-Assistent vom Editor aus: Anhängen, Einfügen und Teilen (SPEC-0369).
### needs native review

ai-ide-session-gone = diese Sitzung wird nicht mehr angeboten
ai-ide-not-yet = { $file } gibt es noch nicht
ai-ide-opened = { $url } geöffnet
ai-ide-open-to-attach = Zum Anhängen eine Datei öffnen
ai-ide-select-to-attach = Zum Anhängen Text markieren
ai-ide-open-to-put = Eine Datei öffnen, in die der Code soll
ai-ide-select-to-replace = Zuerst im Editor den zu ersetzenden Code markieren
ai-ide-open-to-apply = Die Datei öffnen, auf die der Code angewendet werden soll
ai-ide-selection = { $file } (Auswahl)
ai-ide-not-open = Die Datei ist nicht mehr geöffnet
ai-ide-changed = Die Datei wurde seit der Vorschau geändert; erneut Anwenden zeigt den neuen Vergleich
ai-ide-applied = Auf { $file } angewendet; Rückgängig nimmt es zurück
ai-ide-select-code = Zum Anhängen Code im Editor markieren
ai-ide-no-commit = Das Projekt hat keinen Git-Commit zum Anhängen
ai-ide-structure =
    Projektstruktur · { $n ->
        [one] { $n } Datei
       *[other] { $n } Dateien
    }
ai-ide-off = Der KI-Assistent ist aus; einschalten unter Einstellungen › Werkzeuge › KI-Assistent
ai-ide-attach-to = An Chat anhängen
ai-ide-no-text = { $file } ist keine Textdatei; nichts angehängt
ai-ide-commit = Commit { $hash } · { $subject }
ai-ide-no-such-commit = Git hat keinen Commit { $hash }
ai-ide-no-terminal = Kein Terminal-Tab ist geöffnet
ai-ide-terminal-empty = Das Terminal zeigt nichts zum Anhängen
ai-ide-foreign-terminal = Das Terminal einer anderen Person oder eines anderen Geräts wird nicht mit dem Chat geteilt
ai-ide-shared = Dieser Tab wird mit dem KI-Chat geteilt, bis das Teilen beendet wird
ai-ide-unshared = Dieser Tab wird nicht mehr mit dem KI-Chat geteilt
ai-ide-private = Dieser Tab ist privat: nichts daraus geht an den Chat
ai-ide-no-output = Das Ausführen-Fenster zeigt keine Ausgabe
ai-ide-run = Ausführung „{ $name }“
ai-ide-select-failed = Zuerst einen fehlgeschlagenen Test auswählen
ai-ide-test = Test { $name }
ai-ide-no-problems = Keine Probleme zum Anhängen
ai-ide-problems-file = Probleme { $file }
ai-ide-problems-many = Probleme { $file } · { $n }
ai-ide-problems = Probleme · { $n }
ai-ide-no-repo = Das Projekt ist kein Git-Repository
ai-ide-no-changes = Keine Änderungen gegenüber HEAD
ai-ide-diff =
    Git-Diff · { $files ->
        [one] { $files } Datei
       *[other] { $files } Dateien
    }
ai-ide-inserted-terminal = In das Terminal eingefügt; Eingabetaste führt es aus
ai-ide-no-cache = Kein Cache-Ordner für das Agentenprotokoll
ai-ide-log-failed = Das Agentenprotokoll kann nicht geschrieben werden: { $why }
ai-ide-turn-gone = Runde { $turn } wird nicht mehr aufbewahrt
ai-ide-replaced-in = Auswahl in { $file } ersetzt; Rückgängig nimmt es zurück
ai-ide-inserted-into = In { $file } eingefügt; Rückgängig nimmt es zurück
ai-ide-no-stderr = Bisher nichts auf der Fehlerausgabe.
