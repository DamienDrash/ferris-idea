### Was die Aktionen der Tastenbelegung sagen: in der Statusleiste und als Titel ihrer Listen.
### needs native review

act-font-largest = Schriftgröße im Editor: { $size } ist die größte
act-font-smallest = Schriftgröße im Editor: { $size } ist die kleinste
act-font-size = Schriftgröße im Editor: { $size }
act-settings-not-saved = Einstellungen nicht gespeichert: { $why }

act-no-file-to-show = Keine Datei zum Anzeigen geöffnet
act-select-to-split = Wählen Sie im Projektbaum eine Datei, um sie im rechten Teil zu öffnen
act-no-file-to-select = Keine Datei zum Auswählen geöffnet
act-not-in-tree = { $path } ist nicht im Projektbaum
act-reloaded = Vom Datenträger neu geladen
act-saved-as = Gespeichert als { $path }
act-not-saved = { $path } konnte nicht gespeichert werden: { $why }
act-not-written = { $path } konnte nicht geschrieben werden: { $why }
act-one-to-copy = Wählen Sie zum Kopieren eine einzelne Datei oder einen einzelnen Ordner
act-compare-two = Wählen Sie im Projektbaum zwei Dateien, um sie zu vergleichen
act-not-text = { $path } lässt sich nicht als Text lesen
act-took-left = Linke Seite übernommen: { $title } geändert
act-took-right = Rechte Seite übernommen: { $title } geändert
act-took-left-unsaved = Linke Seite übernommen: { $title } geändert, nicht gespeichert
act-took-right-unsaved = Rechte Seite übernommen: { $title } geändert, nicht gespeichert
act-tabs-of = Tabs von { $window }
act-no-last-window = Noch kein Werkzeugfenster hatte den Fokus
act-no-mnemonic = Kein Lesezeichen hat ein Kürzel

act-scratch = Neue Scratch-Datei
act-scratch-text = Nur Text
act-scratch-http = HTTP-Anfrage
act-scratch-shell = Shell-Skript
act-scratch-remote = Scratch-Dateien gibt es in einem entfernten Projekt noch nicht
act-scratch-no-folder = Kein Einstellungsordner für Scratch-Dateien vorhanden
act-scratch-failed = Scratch-Datei konnte nicht angelegt werden: { $why }
act-scratch-created = Scratch-Datei { $path } angelegt

act-eof-sent = Ende der Eingabe an das Programm gesendet
act-eof-closed = Die Eingabe des Programms ist schon geschlossen
act-eof-no-program = Im gewählten Tab „Ausführen“ läuft kein Programm
act-stop-tasks = Hintergrundprozesse beenden
act-no-tasks = Es läuft keine Hintergrundaufgabe, die sich beenden lässt
act-task-clone = Repository wird geklont
act-task-remote = Entferntes Projekt wird geöffnet
act-task-usages = Verwendungen werden gesucht
act-task-todo = Projekt wird nach TODO-Einträgen durchsucht
act-task-console = Anweisung der Konsole wird ausgeführt
act-task-assistant = KI-Assistent antwortet
act-task-detail = { $task }: { $detail }
act-task-stopped = Beendet: { $task }
act-recompile = Neu kompilieren: { $name }
act-nothing-to-compile = Nichts zu kompilieren: Die Datei gehört zu keinem Modul von Maven, Gradle, Cargo oder Go

act-nothing-excluded = In der gewählten Zeile ist nichts ausgeschlossen
act-nothing-to-exclude = In der gewählten Zeile gibt es nichts auszuschließen
act-no-usages-to-group = Kein Ergebnis von „Verwendungen suchen“ zum Gruppieren
act-no-usages-to-export = Kein Ergebnis von „Verwendungen suchen“ zum Exportieren
act-exported =
    { $n ->
        [one] 1 Verwendung nach { $path } exportiert
       *[other] { $n } Verwendungen nach { $path } exportiert
    }
act-nothing-to-show-source = Wählen Sie eine Datei oder eine Verwendung, um ihren Quelltext anzuzeigen
act-scope-project = Projektdateien
act-scope-file = Diese Datei

act-looking-definition = Definition wird gesucht…
act-definition-remote = Die Schnelldefinition ist für ein entferntes Dokument nicht verfügbar
act-no-answer = Der Sprachserver hat nicht geantwortet: { $why }
act-more-targets = { $n } weitere nicht angezeigt; „Implementierung(en)“ listet alle auf
act-no-definition = Es wurde keine Definition zum Anzeigen gefunden.
act-definition-in-library = Die Definition liegt in der Bibliotheksklasse { $classes }; die Schnelldefinition zeigt nur Dateien des Projekts
act-remote-test = „Gehe zum Test“ ist für ein entferntes Dokument nicht verfügbar
act-remote-related = „Gehe zu verwandter Datei“ ist für ein entferntes Dokument nicht verfügbar
act-remote-header = „Header/Quelldatei“ ist für ein entferntes Dokument nicht verfügbar
act-not-of-project = { $name } ist keine Datei dieses Projekts
act-choose-test = Test für { $file } wählen ({ $n })
act-choose-subject = Getestete Datei für { $file } wählen ({ $n })
act-no-test = Kein Test für { $file } gefunden
act-no-subject = Keine getestete Datei für { $file } gefunden
act-no-test-rule = „Gehe zum Test“ kennt keine Namensregel für { $file }
act-choose-related = Verwandte Datei von { $file } wählen ({ $n })
act-no-related = Keine verwandten Dateien für { $file } gefunden
act-related-unknown = Für { $file } sind keine verwandten Dateien bekannt
act-choose-source = Quelldatei für { $file } wählen ({ $n })
act-choose-header = Header für { $file } wählen ({ $n })
act-no-header = Kein Header für { $file } gefunden
act-no-source = Keine Quelldatei für { $file } gefunden
act-no-header-source = „Header/Quelldatei“ gilt für Dateien in C, C++ und Objective-C; { $file } gehört nicht dazu
act-no-declaration = `{ $kind }` hat keine Deklaration, zu der man springen kann
act-doc-failed = Dokumentation fehlgeschlagen: { $why }
act-doc-opened = { $url } geöffnet
act-no-external-doc = Kein Link zu externer Dokumentation für das Symbol am Cursor
act-type-failed = Typinformation fehlgeschlagen: { $why }

act-local-branch = Wählen Sie zum Umbenennen einen lokalen Branch
act-no-branch = HEAD steht auf keinem Branch
act-commit-empty = Der gewählte Commit ändert keine Dateien
act-commit-files = Dateien von { $commit }: { $subject }

act-folding = Eigene Faltbereiche
act-no-folding = Keine eigenen Faltbereiche in dieser Datei
act-unwrap = Auspacken/Entfernen
act-nothing-to-unwrap = Hier gibt es nichts auszupacken
act-no-gutter-icons = Keine Symbole am Rand dieser Zeile
act-inspect-needs-file = „Aktuelle Datei prüfen“ braucht eine im Editor geöffnete Datei.
act-run-inspection = Prüfung nach Namen ausführen
act-no-class-names = Keine Klassennamen zum Vorschlagen
act-surround = Mit Live-Vorlage umgeben
act-surround-region = Kommentare region...endregion
act-surround-fold = Kommentare <editor-fold...>
act-surrounded = Umgeben mit: { $template }
act-no-surround = In dieser Datei gibt es keine Live-Vorlage zum Umgeben
act-no-lookup = „Gewichte der Vorschläge ausgeben“ braucht eine offene Vervollständigungsliste
act-weights = Gewichte von { $n } Vorschlägen in die Zwischenablage kopiert
act-no-emoji = „Emoji & Symbole“ ist die Zeichenpalette von macOS; dieses System hat keine

act-format-needs-file = „Datei neu formatieren“ braucht eine im Editor geöffnete Datei
act-format-file = Datei neu formatieren: { $name }
act-format-selection = Nur ausgewählter Text
act-format-changed = Nur geänderte Zeilen (Git)
act-format-imports = Importe optimieren
act-read-only = Die Datei ist schreibgeschützt
act-formatting = Wird neu formatiert…
act-formatted = Neu formatiert
act-formatted-ranges =
    { $n ->
        [one] 1 geänderten Bereich neu formatiert
       *[other] { $n } geänderte Bereiche neu formatiert
    }
act-already-formatted = Schon formatiert.
act-no-changed-lines = Keine geänderten Zeilen zum Formatieren
act-format-failed = Neu formatieren fehlgeschlagen: { $why }
act-format-own-failed = Neu formatieren fehlgeschlagen: Der Formatierer von Ferris IDEA für { $language } hat nichts geändert: { $why }
act-changed-meanwhile = Die Datei hat sich inzwischen geändert; nichts wurde angewendet
act-imports-not = Importe nicht optimiert: { $why }
act-refreshed-host = Neuladen erzwungen: Die Dateien des Hosts wurden neu gelesen; ihr Git-Stand kommt über die Sitzung
act-refreshed =
    { $n ->
        [one] Neuladen erzwungen: 1 offene Datei mit dem Datenträger verglichen, Git-Stand und Run-Konfigurationen neu gelesen
       *[other] Neuladen erzwungen: { $n } offene Dateien mit dem Datenträger verglichen, Git-Stand und Run-Konfigurationen neu gelesen
    }
