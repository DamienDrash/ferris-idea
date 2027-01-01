### Was auf den Seiten der Einstellungen steht (SPEC-0105). Der Rahmen steht in settings.ftl.
### needs native review

settings-miss = Keine Einstellung passt zu „{ $query }“
settings-miss-actions = Aktionen nach „{ $query }“ durchsuchen
settings-miss-similar = Ähnliche Wörter:

settings-tabs-top = Oben
settings-tabs-none = Keine
settings-tabs-scroll = Eine Reihe, scrollt
settings-tabs-squeeze = Eine Reihe, gestaucht
settings-tabs-wrap = Mehrere Reihen
settings-tabs-right = Rechts
settings-tabs-left = Links
settings-tabs-close-none = Keine
settings-tabs-every = Jeder Tab
settings-tabs-active = Aktiv und unter Maus
settings-tabs-close-unchanged = Unveränderte schließen
settings-tabs-close-unused = Unbenutzte schließen (vorher gespeichert)
settings-tabs-recent = Zuletzt geöffneter Tab
settings-tabs-to-left = Der Tab links daneben
settings-tabs-to-right = Der Tab rechts daneben

## The page of the rights agents have in every project (SPEC-0388 behaviour 54)
settings-page-rights = Rechte und Zugriff
settings-page-appearance = Erscheinungsbild
settings-page-system-settings = Systemeinstellungen
settings-page-notifications = Benachrichtigungen
settings-page-advanced-settings = Erweiterte Einstellungen
settings-page-keymap = Tastenbelegung
settings-page-general = Allgemein
settings-page-font = Schrift
settings-page-editor-tabs = Editor-Tabs
settings-page-code-style = Codestil
settings-page-natural-languages = Natürliche Sprachen
settings-page-grammar-and-style = Grammatik und Stil
settings-page-inspections = Prüfungen
settings-page-plugins = Plugins
settings-page-version-control = Versionskontrolle
settings-page-build-tools = Build-Werkzeuge
settings-page-dev-containers = Dev-Container
settings-page-trusted-locations = Vertrauenswürdige Orte
settings-page-languages-frameworks = Sprachen & Frameworks
settings-page-terminal = Terminal
settings-page-ai-assistant = KI-Assistent
settings-group-appearance-behavior = Darstellung & Verhalten
settings-group-editor = Editor
settings-group-build-execution-deployment = Build, Ausführung, Deployment
settings-group-tools = Werkzeuge

settings-scope-all = IDE · settings.toml, für alle Projekte gleich
settings-scope-keymap = IDE · keymaps/FerrisIDEA.toml
settings-scope-plugins = IDE · Ordner „plugins“
settings-scope-trusted = IDE · trusted-projects.toml
settings-scope-dev-containers = IDE · devcontainer-hardening.json (je Projekt) und devcontainer-features.json, nie im Projekt
settings-scope-grammar = IDE · settings.toml für den Bereich; die Regeln stehen im Prüfprofil des Projekts
settings-scope-inspections = Projekt · .idea/inspectionProfiles/Project_Default.xml, wird mit den Projektdateien geteilt
settings-scope-found = Aus diesem Projekt und von diesem Computer gelesen; hier wird nichts gespeichert
settings-scope-code-style = IDE · settings.toml, für alle Projekte gleich; die .editorconfig eines Projekts geht vor

settings-part-on-save = Beim Speichern
settings-part-code-insight = Codehilfe
settings-part-code-folding = Codefaltung
settings-part-disabled-intentions = Ausgeschaltete Intentionen
settings-part-indentation = Einzug
settings-part-installed = Installiert
settings-part-install-plugin-from-disk = Plugin vom Datenträger installieren…
settings-part-chat = Chat
settings-part-open-ai-compatible-api = OpenAI-kompatible API
settings-part-inline-completion = Inline-Vervollständigung
settings-part-agents = Agenten
settings-part-sessions-and-agents = Sitzungen und Agenten
settings-part-automation = Automatisierung
settings-part-attachments = Anhänge
settings-part-checked = Geprüft
settings-part-comments = Kommentare
settings-part-documentation = Dokumentation
settings-part-string-literals = Zeichenketten

settings-page-of-project = Projekt
settings-page-of-project-name = Einstellungen dieses Projekts
settings-page-modified = Geändert

settings-macos-takes = { $keys } wird von macOS verwendet ({ $what })
settings-macos-the-previous-input-source = die vorherige Eingabequelle
settings-macos-the-next-input-source = die nächste Eingabequelle
settings-macos-spotlight = Spotlight
settings-macos-a-finder-search-window = ein Suchfenster des Finders
settings-macos-switching-applications = Wechsel zwischen Programmen
settings-macos-screenshots = Bildschirmfotos
settings-macos-mission-control = Mission Control
settings-macos-the-application-s-windows = die Fenster des Programms
settings-macos-moving-between-spaces = Wechsel zwischen Spaces
settings-is-on = { $name } ist jetzt an
settings-is-off = { $name } ist jetzt aus
settings-severity-changed = Schweregrad von { $name } geändert
settings-rules-need-project = Die Regeln gehören zu einem Projekt: Öffnen Sie zuerst eines
settings-inspection-reset = { $name } auf den Standard zurückgesetzt
settings-inspection-not-saved = Das Prüfprofil kann nicht geschrieben werden: { $why }
settings-not-a-number = „{ $text }“ ist keine Zahl
settings-set-back =
    { $n ->
        [one] { $n } Einstellung auf „{ $page }“ auf den Stand beim Öffnen der Einstellungen zurückgesetzt
       *[other] { $n } Einstellungen auf „{ $page }“ auf den Stand beim Öffnen der Einstellungen zurückgesetzt
    }
settings-shell-now = Neue Terminals starten { $shell }
settings-shell-system = Neue Terminals starten $SHELL

settings-field-apply = Anwenden
settings-field-revert = Verwerfen
settings-field-not-applied = nicht angewendet
settings-models-none = { $note }; der Endpunkt nennt keine Modelle
settings-models = { $note }; Modelle: { $models }
settings-models-more = { $note }; Modelle: { $models } und { $more } weitere
settings-models-failed = { $note }; keine Modellliste: { $why }
settings-sign-in-where = Anmelden gilt für Codex und Gemini CLI unter „Der Chat verwendet“
settings-not-installed = { $program } ist nicht installiert; { $hint }
settings-completion-key-chat = Die Inline-Vervollständigung fragt { $model } bei { $endpoint } (Schlüssel: der des Chats).
settings-completion-key-own = Die Inline-Vervollständigung fragt { $model } bei { $endpoint } (Schlüssel: für diesen Host gespeichert).
settings-completion-key-checking = Die Inline-Vervollständigung fragt { $model } bei { $endpoint } (Schlüssel: Schlüsselbund wird geprüft…).
settings-completion-key-none = Die Inline-Vervollständigung fragt { $model } bei { $endpoint } (kein Schlüssel: für einen lokalen Server in Ordnung).
settings-completion-as-chat = Die Inline-Vervollständigung verwendet Modell und Endpunkt des Chats; nennen Sie ein eigenes Modell oder einen eigenen Endpunkt, um andere zu verwenden.
settings-completion-chat-model = das Modell des Chats
settings-completion-chat-endpoint = dem Endpunkt des Chats
settings-request-chat = Chat
settings-request-fim = Lücke füllen
settings-request-hint = „Lücke füllen“ sendet den Code vor und nach dem Cursor an /completions
settings-ai-billing = Die Nutzung der API rechnet der Anbieter ab, getrennt von einem Chat-Abo.
settings-tab-accepts = Tab übernimmt

settings-dict-used = { $name } wird für Tippfehler verwendet
settings-dict-built-in-used = { $name } ist eingebaut und wird für Tippfehler verwendet
settings-dict-downloading = { $name } wird vom LibreOffice-Projekt heruntergeladen ({ $size } KB)…
settings-dict-downloaded = { $name } heruntergeladen, geprüft und für Tippfehler verwendet
settings-dict-failed = Nicht heruntergeladen: { $why }
settings-dict-nothing-to-remove = { $name } ist eingebaut; es gibt nichts zu entfernen
settings-dict-copy-removed = Die heruntergeladene Fassung von { $name } ist entfernt; die eingebaute bleibt
settings-dict-removed = { $name } entfernt
settings-dict-download-first = Laden Sie { $name } zuerst mit Enter herunter
settings-dict-all-used = Für Tippfehler verwendet: { $names }
settings-dict-state-loading = wird geladen…
settings-dict-state-built-in-used = eingebaut, verwendet
settings-dict-state-used = verwendet
settings-dict-state-downloaded = geladen
settings-dict-state-built-in = eingebaut
settings-dict-head = Grammatik in Kommentaren, Markdown und Text: doppelte Wörter und a/an. Tippfehler mit englischen Wortlisten; Englisch (USA) und Englisch (Vereinigtes Königreich) sind eingebaut:
settings-dict-help = Enter verwendet nur das gewählte Wörterbuch und lädt es vorher herunter, wenn es nicht eingebaut ist; die Leertaste nimmt es zu den verwendeten hinzu oder wieder weg; Entf entfernt ein heruntergeladenes. Die eingebauten stammen von SCOWL; die anderen sind Hunspell-Wörterbücher des LibreOffice-Projekts, nach Größe und SHA-256 geprüft und in { $folder } abgelegt.
settings-folder = dem Einstellungsordner
settings-grammar-head = Wo Grammatik und Rechtschreibung geprüft werden: in Commit-Nachrichten, dann je Dateityp in Kommentaren, Dokumentation und Zeichenketten; die Schreibregeln darunter sind die des Prüfprofils des Projekts.
settings-grammar-help = Leertaste oder Enter schaltet den gewählten Schalter um; Links und Rechts wählen eine Spalte eines Dateityps; offene Editoren folgen sofort

settings-level-error = Fehler
settings-level-warning = Warnung
settings-level-weak = Schwache Warnung
settings-level-weak-short = Schwach
settings-level-fix-only = Nur Korrektur, keine Hervorhebung
settings-level-fix-only-short = Nur Korrektur
settings-level = Schweregrad:
settings-on = an
settings-off = aus
settings-reset-one = Zurücksetzen
settings-inspections-profile = Profil: Project Default · im Projekt gespeichert (.idea/inspectionProfiles)
settings-inspections-help = Leertaste: an/aus · Enter: Schweregrad · Entf: zurücksetzen · Bild auf/ab: Beschreibung blättern · Tippen filtert

settings-found-no-project = Kein Projekt
settings-found-no-jdk = keine gefunden (JAVA_HOME, /Library/Java, SDKMAN, PATH)
settings-found-no-javac = { $jdk } (ohne javac)
settings-found-chosen = Gewählt: { $why }
settings-found-tools = Build-Werkzeuge
settings-found-wrapper = { $tool }: ./{ $wrapper } des Projekts
settings-found-path = { $tool }: aus PATH
settings-found-missing = { $tool }: nicht installiert
settings-found-used = { $line } (von diesem Projekt verwendet)
settings-found-built-in = { $language }: eingebaut (Ferris IDEA)
settings-found-no-server = { $language }: fehlt — { $hint }
settings-found-unknown-server = kein Server bekannt

settings-tabs-help = Enter oder Leertaste schaltet um, Links und Rechts ändern den Wert; jede Gruppe folgt sofort
settings-arrows-always = immer
settings-arrows-hover = unter dem Mauszeiger
settings-editor-help = Enter oder Leertaste schaltet die gewählte Option um; bei einer ausgeschalteten Intention schaltet es sie wieder ein
settings-font-preview = Vorschau
settings-font-help = Links/Rechts oder −/+ ändern den gewählten Wert, Enter in einem Feld wendet ihn an; die Editoren folgen sofort
settings-update-merge = Merge
settings-update-rebase = Rebase
settings-update-hint = Enter wechselt
settings-shell-help = Leer: { $shell }. Enter oder das Verlassen des Felds speichert, Esc stellt wieder her; neue Terminals verwenden sie.

settings-area-page = Seite
settings-area-pages = Seiten
settings-area-focus = Fokus
settings-change = { $label }: jetzt { $new } (war { $old })
settings-change-more = { $change } und { $n } weitere
settings-reset-ask =
    { $n ->
        [one] { $n } Einstellung auf „{ $page }“ auf den Standard zurücksetzen?
       *[other] { $n } Einstellungen auf „{ $page }“ auf den Standard zurücksetzen?
    }
settings-reset-done =
    { $n ->
        [one] { $n } Einstellung auf „{ $page }“ auf den Standard zurückgesetzt
       *[other] { $n } Einstellungen auf „{ $page }“ auf den Standard zurückgesetzt
    }
settings-saved-in = { $change }, gespeichert in { $file }
settings-not-saved = Einstellungen nicht gespeichert: { $why }
settings-undone = Rückgängig gemacht: { $change }

settings-named-dark-theme = Theme bei dunklem System
settings-named-light-theme = Theme bei hellem System
settings-named-focus-line = Bereich mit Fokus in der Statusleiste
settings-named-success-notes = Erfolgsmeldungen in der Statusleiste
settings-named-zoom = Zoom der Oberfläche
settings-named-dictionary = Wörterbuch für die Rechtschreibung
settings-named-plan-mode = Mit dem Abo läuft Claude Code
settings-named-plan-sessions = Gleichzeitige Claude-Sitzungen mit dem Abo
settings-named-claude-program = Programm von Claude Code
settings-named-an-api = eine API
settings-named-empty = leer
settings-named-indent-tabs = Tabs, { $n } breit
settings-named-indent-spaces =
    { $n ->
        [one] { $n } Leerzeichen
       *[other] { $n } Leerzeichen
    }
settings-named-grammar = Grammatik in { $kind }, { $what }
settings-named-intention = Intention „{ $name }“

settings-agents-off = Die KI-Funktionen sind aus.
settings-agents-no-folder = es ist kein Einstellungsordner bekannt, also ist kein Agent eingerichtet
settings-budget-spent = { $spent } von { $cap } ausgegeben
settings-budget-no-cap = { $spent } ausgegeben, keine Obergrenze
settings-budget-unpriced =
    { $n ->
        [one] { $spent }, dazu { $n } Antwort ohne gemeldeten Preis
       *[other] { $spent }, dazu { $n } Antworten ohne gemeldeten Preis
    }
settings-budget-holds = { $spent }; das Budget gilt als aufgebraucht, bis die Konfiguration einmal ohne Budget gelesen wurde
settings-budget-all = Alle Agenten
settings-budget-each = Je leitendem Agenten
settings-budget-each-unused = je { $cap }; noch kein leitender Agent hat einen Agenten gestartet
settings-budget-refusal = Letzte Ablehnung
settings-budget-refused = { $when }, { $what } von { $agent }: { $why }
settings-limit-rate = Begrenzung der Häufigkeit
settings-limit-rate-each = { $n } Änderungen je Minute für jeden MCP-Client
settings-limit-calls = { $n } Werkzeugaufrufe
settings-limit-files = { $n } Dateien
settings-limit-seconds = { $n } s Laufzeit
settings-limit-session = Je Sitzung
settings-limit-share = { $spent } von einem Anteil von { $share } von `{ $caller }` ausgegeben
settings-limit-used = { $calls } Werkzeugaufrufe, { $files } Dateien, { $seconds } s

settings-uses-claude-plan = Claude — Ihr Abo
settings-uses-codex = ChatGPT — Ihr Abo (Codex)
settings-uses-gemini = Gemini — Ihr Google-Konto
settings-uses-nothing = Nicht eingerichtet
settings-uses-api-open = OpenAI-kompatible API…
settings-uses-same = Wie der Chat
settings-uses-other = Anderer Endpunkt…
settings-uses-program = Die Inline-Vervollständigung verwendet das Programm des Chats
settings-uses-chat-api = Die API des Chats wird verwendet: „Wie der Chat“
settings-uses-switch-first = Stellen Sie Claude zuerst auf Ihr Abo um
settings-uses-switch-where = Stellen Sie Claude zuerst auf Ihr Abo um: Claude › Verbinden über, weiter unten.
settings-uses-switch-link = Claude › Verbinden über
settings-service-local = Lokal (Ollama)
settings-service-other = Andere URL
settings-service-filled = { $name }: Endpunkt { $url }; geben Sie Modell und API-Schlüssel ein, dann Anwenden oder Enter
settings-service-enter = Andere URL: Geben Sie den Endpunkt ein, dann Anwenden oder Enter
settings-login-checking = Anmeldung wird geprüft…
settings-login-in = Angemeldet.
settings-login-out = Nicht angemeldet.
settings-login-unknown = Die Anmeldung zeigt sich bei der ersten Frage.
settings-login-missing = { $program } ist nicht installiert: { $hint }
settings-uses-fields-unused = Endpunkt, Modell und API-Schlüssel verwendet der Chat nicht.

settings-claude-checking = Claude Code wird geprüft…
settings-claude-unchecked-line = Noch nicht geprüft.
settings-claude-unchecked = Noch nicht geprüft
settings-claude-agent-name = Claude Agent
settings-claude-install = Anthropics Wege, Claude Code zu installieren ({ $page }). „Im Terminal öffnen“ schreibt den Befehl in einen neuen Terminal-Tab; lesen Sie ihn und führen Sie ihn mit der Eingabetaste aus.

settings-quit-help-key = ⌘Q und das Menü fragen auch dann nach, wenn nichts ungespeichert ist; Agenten und Skripte werden nicht gefragt
settings-quit-help = das Menü fragt auch dann nach, wenn nichts ungespeichert ist; Agenten und Skripte werden nicht gefragt
settings-reopen-help = aus: Ferris IDEA fragt beim Start ohne Ordner nach einem
settings-save-help = speichert die geänderten Dateien des Fensters wie „Alles speichern“; ab Werk aus
settings-value-not-saved = Nicht gespeichert: { $why }
settings-system-note = Ein Projekt öffnet immer in einem eigenen Fenster; das Fenster eines offenen Projekts kommt nach vorn.
settings-option-help = Enter oder Leertaste schaltet die gewählte Option um
settings-notes-help = Fehler werden immer aufbewahrt, egal was hier steht. Die Statusleiste zeigt jeden Hinweis.
settings-advanced-search = Erweiterte Einstellungen durchsuchen
settings-advanced-modified-only = Nur geänderte anzeigen
settings-advanced-none = Keine erweiterte Einstellung passt zur Suche.
settings-advanced-key = { $key } · Standard { $value }
settings-advanced-key-modified = { $key } · Standard { $value } · geändert
settings-advanced-empty = (leer)
settings-advanced-help = Enter oder Leertaste schaltet um, Links und Rechts ändern eine Zahl, Enter bei einem Text setzt ihn ins Feld (Enter speichert dort). Entf setzt die gewählte Einstellung zurück.

settings-outside-more = { $keys } und { $n } weitere
settings-outside-taken = Aus settings.toml übernommen: { $keys }
