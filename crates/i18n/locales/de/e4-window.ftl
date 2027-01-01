### Kleinere Ansichten der Workbench
### needs native review

e4-bookmark-mnemonic-taken = Kürzel { $mnemonic } vom Lesezeichen in { $file }:{ $line } übernommen
e4-bundle-title = Ressourcenpaket '{ $name }'
e4-bundle-new-key = Neuer Schlüssel: eingeben und Enter drücken
e4-bundle-key-exists = `{ $key }` ist schon vorhanden
e4-bundle-missing = fehlt
e4-bundle-keys = Enter speichert · ⌘N neuer Schlüssel · Entf entfernt den Schlüssel · Esc schließt
e4-token-no-handle = `{ $handle }` ist kein Tresor-Verweis (vlt_…)
e4-token-tab = Anmeldetoken (privat)
e4-clip-title-copy = { $name } nach { $folder } kopieren
e4-clip-title-move = { $name } nach { $folder } verschieben
e4-preview-javadoc = Vorschau: QuickJavaDoc
e4-preview-toggle = { $key } schaltet die Vorschau um
e4-search-for = Suchen nach: { $query }
e4-nothing-matches = Keine Treffer
e4-planning = Wird geplant …
e4-before = Vorher
e4-after = Nachher
e4-rename-code-usage = Verwendung im Code
e4-rename-comment = Kommentar oder Zeichenfolge
e4-rename-text = Text
e4-rename-title = '{ $old }' in '{ $new }' umbenennen
e4-rename-keys = Leertaste nimmt auf oder aus · Enter benennt um (Do Refactor) · Esc bricht ab

e4-clip-copied-one = { $name } kopiert: Einfügen in einen Ordner kopiert es
e4-clip-cut-one = { $name } ausgeschnitten: Einfügen in einen Ordner verschiebt es
e4-clip-copied-many =
    { $n ->
        [one] { $n } Element kopiert: Einfügen in einen Ordner kopiert es
       *[other] { $n } Elemente kopiert: Einfügen in einen Ordner kopiert sie
    }
e4-clip-cut-many =
    { $n ->
        [one] { $n } Element ausgeschnitten: Einfügen in einen Ordner verschiebt es
       *[other] { $n } Elemente ausgeschnitten: Einfügen in einen Ordner verschiebt sie
    }
e4-clip-pasted-copy =
    { $n ->
        [one] { $n } Element nach { $folder } kopiert
       *[other] { $n } Elemente nach { $folder } kopiert
    }
e4-clip-pasted-move =
    { $n ->
        [one] { $n } Element nach { $folder } verschoben
       *[other] { $n } Elemente nach { $folder } verschoben
    }
e4-rename-file-usages =
    { $n ->
        [one] { $n } Verwendung, { $reason }
       *[other] { $n } Verwendungen, { $reason }
    }
e4-rename-summary = { $usages } Verwendungen im Code in { $files } Dateien werden umbenannt; { $chosen } von { $texts } Vorkommen in Kommentaren, Zeichenfolgen und Textdateien sind dabei
e4-rename-summary-outside = { $usages } Verwendungen im Code in { $files } Dateien werden umbenannt; { $chosen } von { $texts } Vorkommen in Kommentaren, Zeichenfolgen und Textdateien sind dabei; { $outside } von { $outsidetotal } Dateien außerhalb der eigenen Quellen des Projekts sind dabei
e4-searching-usages = Verwendungen von { $symbol } werden gesucht … { $seconds } s
e4-find-window = Suchen
e4-usages-of = Verwendungen von { $symbol } ({ $count })
e4-window-minimize = Minimieren
e4-window-maximize = Maximieren
e4-window-restore = Wiederherstellen
e4-window-close = Schließen
e4-settings-not-saved = Einstellungen nicht gespeichert: { $why }
e4-compare-branch = Mit Branch vergleichen
e4-rolled-back = Zurückgesetzt: { $what }
e4-copied-head = HEAD-Text kopiert: { $what }
e4-not-in-repo = Die Datei liegt in keinem Git-Repository
e4-no-committed = Die Datei hat keine committete Version
e4-committed-one = 1 Änderung an { $name } als { $commit } committet
e4-no-changes = Keine Änderungen in dieser Datei
e4-no-change-after = Keine Änderung nach dem Cursor
e4-no-change-before = Keine Änderung vor dem Cursor
e4-open-file-first = Zuerst eine Datei öffnen
e4-path-not-in-repo = { $path } liegt in keinem Git-Repository
e4-not-tracked = { $path } wird nicht von Git verfolgt
e4-no-branches = Keine Branches zum Vergleichen
e4-bar-rollback = ↶ Zurücksetzen
e4-bar-diff = Diff zeigen
e4-bar-copy = Kopieren
e4-bar-of = { $index } von { $total }
e4-bar-commit = Commit
e4-device-started = { $who } hat { $name } gestartet
e4-device-cannot-show = { $title } lässt sich nicht anzeigen: { $why }
e4-device-reconnecting = Neu verbinden …
e4-device-terminal = Terminal ({ $who })
e4-device-terminal-opened = { $who } hat ein Terminal geöffnet
e4-goto-no-file = { $place } lässt sich nicht öffnen: Die Datei gibt es nicht.
e4-goto-looking =
    { $kind ->
        [type] Typdeklaration
        [impl] Implementierung
       *[decl] Deklaration
    } wird gesucht …
e4-goto-no-answer = Der Sprachserver hat nicht geantwortet: { $why }
e4-goto-library = Bibliotheksquelle aus { $archive }: schreibgeschützt, nicht geprüft und nicht Teil des Builds
e4-goto-not-downloaded =
    Die { $kind ->
        [type] Typdeklaration
        [impl] Implementierung
       *[decl] Deklaration
    } liegt in der Bibliotheksklasse { $class }; die Quellen sind nicht geladen (Download Sources im Fenster der Build-Werkzeuge)
e4-goto-none =
    Keine { $kind ->
        [type] Typdeklaration
        [impl] Implementierung
       *[decl] Deklaration
    } als Sprungziel gefunden.
e4-no-notifications = Keine Benachrichtigungen
e4-notifications = Benachrichtigungen
e4-editor-no-file = der Editor hat keine Datei
e4-not-renamed = Nicht umbenannt: '{ $old }' bleibt. Für '{ $new }' erneut umbenennen.
e4-cloned = { $name } geklont
e4-file-not-there = { $file } ist nicht vorhanden
e4-search-everywhere = Überall suchen
e4-settings-menu = Einstellungen
e4-more-actions = Weitere Aktionen
