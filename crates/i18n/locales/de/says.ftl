### Was das Fenster nach einer Aktion in der Statusleiste sagt, und die Aktionslisten am Cursor.
### needs native review

says-explain-needs-file = Code erklären braucht eine offene Datei
says-copied = Kopiert: { $value }
says-paste-empty = Es wurde noch nichts kopiert
says-paste-title = Aus Verlauf einfügen
says-empty-folder = (leerer Ordner)

says-index-loading = Paketnamen des Index werden geladen (einmal pro Woche)…
says-index-not-searched = Der Paketindex kann nicht durchsucht werden: { $why }
says-index-unknown = { $name } steht nicht im Paketindex
says-index-not-loaded = { $name } kann nicht geladen werden: { $why }

says-no-eslint = Kein ESLint in diesem Projekt: eslint und eine Konfiguration (eslint.config.js) zum Paket hinzufügen
says-no-prettier = Kein Prettier in diesem Projekt: prettier zu den devDependencies des Pakets hinzufügen
says-eslint-fixing = ESLint-Probleme werden behoben…
says-prettier-formatting = Wird mit Prettier formatiert…
says-file-changed-meanwhile = Die Datei wurde inzwischen geändert; nichts wurde angewendet
says-eslint-nothing = Keine behebbaren ESLint-Probleme
says-eslint-fixed = ESLint-Probleme behoben
says-prettier-formatted = Mit Prettier formatiert

says-formatting = Wird formatiert…
says-already-formatted = Bereits formatiert
says-format-text-changed = Der Text wurde während des Formatierens geändert; die Formatierung wurde nicht angewendet.
says-formatted =
    { $n ->
        [one] Formatiert: 1 Änderung
       *[other] Formatiert: { $n } Änderungen
    }
says-format-file-closed = Die Datei wurde geschlossen.
says-format-failed = Formatieren fehlgeschlagen: { $why }
says-own-format-whole-files = Der { $language }-Formatierer von Ferris IDEA formatiert nur ganze Dateien, keine Auswahl: ohne Auswahl formatieren
says-own-format-failed = Formatieren fehlgeschlagen: Der { $language }-Formatierer von Ferris IDEA hat nichts geändert: { $why }
says-own-formatted = Mit dem { $language }-Formatierer von Ferris IDEA formatiert.

says-imports-languages = „Importe optimieren“ funktioniert in Dateien von Java, Kotlin, Python, JavaScript, TypeScript, Vue, Svelte und Rust
says-imports-already = Die Importe sind bereits optimiert
says-imports-sorted = Importe sortiert
says-imports-removed =
    { $n ->
        [one] 1 Import entfernt
       *[other] { $n } Importe entfernt
    }

says-run-not-in-workspace = Nur Dateien des Projekts können ausgeführt werden
says-run-nothing = In dieser Datei gibt es nichts auszuführen
says-run-needs-build-file = Diese Tests laufen über Maven oder Gradle: das Projekt mit seiner Build-Datei öffnen
says-run-config = „{ $name }“ ausführen
says-debug-config = „{ $name }“ debuggen

says-generate-title = Generieren
says-generate-in = Generieren in { $class }
says-generate-no-methods = In diesem Struct gibt es keine Methoden zu generieren
says-generate-languages = „Generieren“ funktioniert in Klassen von Java und Kotlin und in Structs von Rust
says-generate-needs-class = Zum Generieren den Cursor in eine Klasse setzen
says-generated = Generiert: { $what }

says-spring-no-model = Noch kein Modell der Spring-Beans
says-spring-nothing = Hier ist weder Bean noch Property
says-spring-candidates = { $n } Kandidaten: { $places }

says-schema-read = Schema neu gelesen; die SQL-Editoren verwenden es ab jetzt
says-choose-connection = Im Werkzeugfenster „Datenbank“ eine Verbindung wählen
says-http-environment = HTTP-Umgebung: { $name }
says-http-no-environment = Keine HTTP-Umgebung

says-no-merge-conflicts = Keine Merge-Konflikte
says-conflict-resolved = { $file }: Konflikte gelöst
says-history-none = Für diese Datei gibt es noch keinen lokalen Verlauf.
says-history-remote-folder = Der lokale Verlauf eines Ordners ist in einem Projekt auf einem anderen Computer noch nicht verfügbar
says-history-not-in-project = Dieser Ordner liegt nicht im Projekt
says-history-no-deleted = Keine gelöschten Dateien im lokalen Verlauf von { $name }
says-history-restored = { $path } wiederhergestellt
says-history-reverted = Auf die gewählte Revision zurückgesetzt.
says-patch-empty = Keine Unterschiede für einen Patch
says-patch-copied = Patch in die Zwischenablage kopiert
says-not-saved-focus = Beim Verlassen des Fensters nicht gespeichert: { $file }
says-not-saved-focus-more = Beim Verlassen des Fensters nicht gespeichert: { $file } und { $n } weitere
says-database-file = { $name } ist eine Datenbank: Eingabetaste oder Doppelklick fügt sie als Datenquelle hinzu
says-not-opened = { $path } wurde nicht geöffnet: { $why }
says-cannot-open = { $path } kann nicht geöffnet werden: { $why }
says-tab-not-saved = { $path } konnte nicht gespeichert werden und bleibt offen

says-copyright-no-profile = Kein Copyright-Profil: .ferris-idea/copyright.txt oder .idea/copyright/ anlegen
says-copyright-current = Der Copyright-Vermerk ist aktuell
says-copyright-updated = Copyright-Vermerk aktualisiert
says-copyright-files = Copyright-Vermerk: { $updated } aktualisierte und { $current } aktuelle Dateien
says-copyright-files-failed = Copyright-Vermerk: { $updated } aktualisierte und { $current } aktuelle Dateien; nicht geschrieben: { $failed }

says-occurrences-replaced =
    { $n ->
        [one] 1 Vorkommen ersetzt
       *[other] { $n } Vorkommen ersetzt
    }
says-replace-remote = „In Dateien ersetzen“ ist für ein entferntes Projekt noch nicht verfügbar
says-replace-closed = { $file } (inzwischen geschlossen)
says-replace-changed = { $file } (inzwischen geändert)
says-replace-not-written = { $file } (konnte nicht geschrieben werden: { $why })
says-replace-gone = Nichts ersetzt: Die Fundstelle gibt es nicht mehr, die Datei wurde seit der Suche geändert
says-replaced-one-file =
    { $n ->
        [one] 1 Vorkommen in 1 Datei ersetzt
       *[other] { $n } Vorkommen in 1 Datei ersetzt
    }
says-replaced-files =
    { $n ->
        [one] 1 Vorkommen in { $files } Dateien ersetzt
       *[other] { $n } Vorkommen in { $files } Dateien ersetzt
    }
says-replace-not-changed = nicht geändert: { $files }
says-calls-building = Aufrufhierarchie wird aufgebaut…
says-calls-no-function = Keine Funktion am Cursor.
says-calls-failed = Aufrufhierarchie fehlgeschlagen: { $why }

says-settings-not-saved = Einstellungen nicht gespeichert: { $why }
says-theme-not-saved = Theme nicht gespeichert: { $why }
says-keymap-not-saved = Tastenbelegung nicht gespeichert: { $why }
says-claude-not-installed = Claude Code ist nicht installiert; { $hint }
says-claude-no-link = Claude Code wird Ferris IDEA nicht sehen: { $why }
says-claude-no-folder = für die Sitzungsdateien ist kein Einstellungsordner bekannt
says-open-folder = Öffnen
says-about-version = Version { $version }
says-about-platform = { $arch } auf { $os }

says-keys-on = Tastaturdiagnose an: Tasten drücken; die Zeilen gehen nach { $path }
says-keys-on-no-log = Tastaturdiagnose an (kein Protokollordner: HOME ist nicht gesetzt)
says-keys-off = Tastaturdiagnose aus
says-keys-not-written = Tastaturdiagnose: { $path } kann nicht geschrieben werden: { $why }
says-keys-title = Tastaturdiagnose · { $layout } · zum Beenden „Tastaturdiagnose“ erneut ausführen
says-keys-empty = Zu prüfende Tasten drücken; jede bekommt eine Zeile.

says-fix-selected-interpreter = den gewählten Interpreter
says-fix-install = pip install { $packages } in { $into }
says-fix-learn = Speichert das Wort im Projektwörterbuch
says-fix-ignore = Wird in diesem Projekt nicht mehr gemeldet ({ $file })
says-fix-disable = Schaltet die Regel im Prüfprofil des Projekts aus
says-fix-imports = Führt „Importe optimieren“ für die Datei aus
says-fix-options = → zeigt die Optionen
says-fix-host-file =
    { $n ->
        [one] { $file } (1 Änderung)
       *[other] { $file } ({ $n } Änderungen)
    }
says-fix-host = Änderungen auf dem Host: { $files }
says-refactoring-file-closed = { $title }: Die Datei ist nicht mehr offen.
says-refactoring-done = { $title }: fertig.
says-refactoring-failed = { $title } fehlgeschlagen: { $why }
says-rebase-from-log = Interaktiver Rebase: bei einem Commit im Git-Log beginnen (⌥I)
says-rebase-no-upstream = der Branch hat keinen Upstream; bei einem Commit im Git-Log beginnen (⌥I)
says-rebase-nothing = Interaktiver Rebase: keine Commits seit der Basis
says-rebase-failed = Interaktiver Rebase: { $why }
