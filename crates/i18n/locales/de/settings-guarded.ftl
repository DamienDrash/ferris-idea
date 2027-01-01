### Die Namen der Einstellungen, die einen Schutz senken oder andere hereinlassen (SPEC-0105).
### needs native review

settings-vcs-allow-force-push = Push erzwingen erlauben (with lease)
settings-git-ssh-allow-classic-kex-for-azure-dev-ops = Klassischen SSH-Schlüsselaustausch für Azure DevOps erlauben
settings-ssh-allow-own-proxy-command = Einen ProxyCommand aus der SSH-Konfiguration erlauben
settings-containers-debugger = Debugger: SYS_PTRACE für dieses Projekt hinzufügen
settings-containers-sudo = sudo: no-new-privileges für dieses Projekt weglassen
settings-containers-registries = Registries für Features
settings-ai-endpoint = Endpunkt
settings-ai-completion-endpoint = Endpunkt zur Vervollständigung
settings-ai-sessions-keyboard-approval = Mit der Tastatur genehmigen
settings-mcp-http = MCP für lokale Agenten über HTTP bereitstellen
settings-ui-driver-external = Agenten und Skripten erlauben, das Fenster zu bedienen
settings-database-report-url =
    Adresse für Berichte über Datenbankprobleme
    .hint = Leer für die Issue-Vorlage von Ferris IDEA, off zum bloßen Kopieren des Berichts, sonst eine https-Adresse mit {"{"}title{"}"} und {"{"}body{"}"}.
settings-force-push-help = Durch Kommas getrennt, * steht für beliebigen Text. In geschützte Branches wird nie mit Überschreiben gepusht, weder aus dem Push-Dialog noch über MCP. Enter oder das Verlassen des Felds speichert, Esc stellt wieder her.
settings-classic-kex-help = Git über SSH braucht einen Post-Quanten-Schlüsselaustausch. Azure DevOps bietet noch keinen an; ist dies eingeschaltet, nimmt Git zu ssh.dev.azure.com und vs-ssh.visualstudio.com auch dessen stärksten klassischen an und warnt. HTTPS mit einem Token vermeidet das.
settings-proxy-on = Warnung: Ein ProxyCommand führt ein Programm aus, das Ferris IDEA nicht an den Post-Quanten-Schlüsselaustausch binden kann; seine Teilstrecken können klassisch sein. Jede Verwendung wird in ssh-proxy-command.log protokolliert. ProxyJump braucht keine Ausnahme.
settings-proxy-off = Aus: Hosts, deren SSH-Konfiguration einen eigenen ProxyCommand ausführt, werden abgelehnt. ProxyJump funktioniert, und jeder Sprung-Host erhält den Post-Quanten-Schlüsselaustausch (ADR-0025).
settings-ai-help = Chat, Code erklären, Inline-Vervollständigung und Agenten. Solange dies aus ist, wird nichts an einen KI-Dienst gesendet und kein Agent startet.
settings-mcp-help = Nur 127.0.0.1, mit einem neuen Token je Start; Adresse und Token stehen in mcp-http/ im Einstellungsordner
settings-window-help = Mit dem Recht „Das Fenster bedienen“ im Projekt; wird gekennzeichnet, während es geschieht; Esc oder Stopp beendet es und schaltet dies aus.
settings-terminal-help = Terminals werden nur gelesen, wenn Sie einen Tab anhängen oder teilen.

settings-goes-claude-key = Claude verwendet den API-Schlüssel; Fragen gehen an { $endpoint }
settings-goes-claude-nowhere = Claude verwendet den API-Schlüssel; ohne die Anthropic-API wird aus dem KI-Chat nichts gesendet
settings-goes-to = Fragen gehen an { $endpoint }
settings-goes-nowhere = Kein Endpunkt: Es kann nichts gesendet werden

settings-key-ask = Den API-Schlüssel für { $account } aus dem Schlüsselbund entfernen?
settings-key-ask-remove = Entfernen
settings-key-ask-cancel = Abbrechen

settings-trust-unread = Die Vertrauensdatei kann nicht gelesen werden: { $why }
settings-trust-by-switch = Diesem Projekt wird vertraut: Der sichere Modus ist in diesem Prozess aus
settings-trust-by-environment = Diesem Projekt wird vertraut: { $variable }
settings-trust-by-session = Diesem Projekt wird vertraut: für diese Sitzung vertraut: { $path }
settings-trust-by-project = Diesem Projekt wird vertraut: vertrauenswürdiges Projekt { $path }
settings-trust-by-folder = Diesem Projekt wird vertraut: vertrauenswürdiger Ordner { $path }
settings-trust-none = Dieses Projekt ist im sicheren Modus: Nichts davon läuft, bis Sie ihm vertrauen
settings-trust-environment = { $variable } vertraut Projekten für diese Sitzung
settings-trust-removed = { $path } entfernt: Die Projekte darin öffnen im sicheren Modus
settings-trust-head = Projekte an diesen Orten dürfen ihren Code ausführen: Build-Skripte, Abgleich mit Build-Werkzeugen, Run-Konfigurationen, Tests und Aufgaben.
settings-trust-help = Entf entfernt den gewählten Ort; seine Projekte öffnen im sicheren Modus
settings-trust-empty = Keine vertrauenswürdigen Orte.
settings-trust-kind-project = Projekt
settings-trust-kind-folder = Ordner und seine Projekte

settings-plugin-no-folder = Kein Einstellungsordner für Plugins
settings-plugin-failed = Nicht installiert: { $why }
settings-plugin-none-installed = Nichts installiert
settings-plugin-prompt = Plugin installieren
settings-plugin-install = { $plugin } installieren
settings-plugin-update = { $plugin } aktualisieren: { $from } → { $to }
settings-plugin-reinstall = { $plugin } neu installieren
settings-plugin-downgrade = { $plugin } auf ältere Version zurückstufen: { $from } → { $to }
settings-plugin-replace = { $old } durch { $plugin } ersetzen
settings-plugin-installed = { $plugin } installiert
settings-plugin-updated = { $plugin } aktualisiert: { $from } → { $to }
settings-plugin-reinstalled = { $plugin } neu installiert
settings-plugin-downgraded = { $plugin } auf ältere Version zurückgestuft: { $from } → { $to }
settings-plugin-replaced = { $old } durch { $plugin } ersetzt
settings-plugin-contributes = Bringt mit: { $what }
settings-plugin-contributes-nothing = Bringt mit: nichts
settings-plugin-asks-nothing = Verlangt keine Rechte
settings-plugin-asks = Rechte (Leertaste oder Klick erteilt sie bei der Installation):
settings-plugin-grant = { $right } (erteilen)
settings-plugin-granted = { $right } (erteilt)
settings-plugin-not-granted = { $right } (nicht erteilt)
settings-plugin-disabled = deaktiviert
settings-plugin-cancel = Abbrechen
settings-plugin-confirm = Installieren
settings-plugin-no-permissions = { $file } verlangt keine Rechte
settings-plugin-rights-granted = { $file } erhält Rechte: { $what }
settings-plugin-rights-withdrawn = { $file } verliert Rechte: { $what }
settings-plugin-no-network = { $file } hat keine Netzwerkrechte
settings-plugin-network-revoked =
    { $n ->
        [one] { $file }: { $n } Netzwerkrecht widerrufen
       *[other] { $file }: { $n } Netzwerkrechte widerrufen
    }
settings-plugin-network-you = Netzwerk: { $host } (Sie, { $date })
settings-plugin-network-agents = Netzwerk: { $host } (Agenten, { $date })
settings-plugin-tls = TLS-Aufrüstung: { $protocols } (Anfrage sendet Ferris IDEA)
settings-plugin-removed = { $file } entfernt
settings-plugin-by-program = Tasten, die ein Programm sendet, installieren kein Plugin
settings-plugin-list-help = Enter schaltet ein oder aus · Leertaste erteilt oder entzieht die Rechte · ⇧Entf widerruft Netzwerkrechte · zweimal Entf entfernt · ⌘O installiert
settings-plugin-list-empty = Keine Plugins installiert.
settings-plugin-list-no-folder = kein Einstellungsordner
settings-plugin-reads = liest das Projekt
settings-plugin-suggests = schlägt Befehle zum Ausführen vor
settings-plugin-connects = verbindet sich mit Host und Port einer Verbindung, die Sie wählen
settings-plugin-actions =
    { $n ->
        [one] { $n } Aktion
       *[other] { $n } Aktionen
    }
settings-plugin-completion = Vervollständigung
settings-plugin-inspections = Prüfungen
settings-plugin-status-bar = Statusleiste
settings-plugin-tool-window = Werkzeugfenster
settings-plugin-run-configurations = Run-Konfigurationen
settings-plugin-database-connector = Datenbank-Konnektor
settings-plugin-file-types = Dateitypen: { $types }
settings-token-sheet = Claude Agent verbinden
settings-containers-no-project = Öffnen Sie ein Projekt, um seine Schalter zu setzen
settings-containers-no-folder = Kein Einstellungsordner außerhalb des Projekts: Es kann nichts gespeichert werden
settings-containers-kept = Abgelegt in { $folder }
settings-containers-full = Volle Härtung für dieses Projekt
settings-containers-loosened = Für dieses Projekt gelockert: { $what }
settings-containers-removed = { $entry } entfernt: Features von dort werden wieder abgelehnt
settings-containers-not-added = Nicht hinzugefügt: { $why }
settings-containers-already = { $entry } steht schon in der Liste
settings-containers-added = { $entry } hinzugefügt: Features von dort mit festgelegtem Digest können installiert werden
settings-containers-head = Ihre eigenen Einstellungen für Dev-Container, abgelegt in Ihrem Einstellungsordner und nie im Projekt. Agenten lesen sie über devcontainer_plan, können sie aber nicht ändern.
settings-containers-debugger-on = An: Prozesse im Container dieses Projekts dürfen einander verfolgen; jeder Start und jeder Plan sagt das.
settings-containers-debugger-off = Aus: Debugger, die sich an laufende Prozesse hängen, funktionieren im Container nicht.
settings-containers-sudo-on = An: Programme im Container dieses Projekts dürfen ihre Rechte mit sudo erweitern; jeder Start und jeder Plan sagt das.
settings-containers-sudo-off = Aus: Nichts im Container kann Rechte hinzugewinnen; Lifecycle-Befehle, die root brauchen, laufen als root.
settings-containers-registries-help = Ein Feature wird nur installiert, wenn sein Registry-Pfad hier steht und sein Digest festgelegt ist. Entf entfernt den gewählten Eintrag.
settings-containers-registries-none = Keine Registries: Jedes Feature wird abgelehnt.
settings-containers-registry-name = Registry, die erlaubt werden soll
settings-containers-add = Hinzufügen

settings-claude-now-plan = Claude: Mein Claude-Abo — Claude Code läuft mit Ihrer eigenen Anmeldung
settings-claude-now-key = Claude: API-Schlüssel — Claude Code wird nie für eine Antwort gestartet
settings-claude-no-token = Der Claude Agent hat für dieses Projekt kein Anmeldetoken.
settings-claude-token-stays = Das Anmeldetoken wurde nicht entfernt: { $why }
settings-claude-plan-note = Führt das auf diesem Computer installierte Claude Code aus, angemeldet mit Ihrem eigenen Claude-Konto. Die Nutzung zählt zu den Grenzen Ihres Abos, die Anthropic festlegt und ändern kann. Ferris IDEA sieht Ihre Anmeldung nie.
settings-claude-use-plan = Mein Claude-Abo verwenden
settings-claude-keep-key = Beim API-Schlüssel bleiben
settings-never-the-plan = Die Inline-Vervollständigung verwendet nie Ihr Claude-Abo. Wählen Sie eine API, um sie einzuschalten.
settings-approve-pointer = Nur mit dem Zeiger
settings-approve-space-twice = Zweimal Leertaste
settings-approve-system-check = Prüfung durch das System
settings-approve-help = Nur mit dem Zeiger: „Allow once“ und „Anmelden“ brauchen einen Klick. Zweimal Leertaste: Die Leertaste macht ein fokussiertes „Allow once“ nach einer Sekunde scharf, eine zweite Leertaste innerhalb von 2 Sekunden erlaubt; Enter tut das nie. Prüfung durch das System: Die Leertaste öffnet die eigene Prüfung des Systems (Touch ID, Windows Hello, polkit).
settings-approve-no-system = Die Prüfung durch das System wird nicht angeboten: { $why }

settings-stop = Notstopp
settings-stop-holds-since = Gilt seit { $when }; Werkzeuge › Agenten fortsetzen hebt ihn auf
settings-stop-holds = Gilt
settings-stop-not-set = Nicht gesetzt

settings-outside-held = Nicht übernommen, weil es die Sicherheit senkt: { $keys }. Setzen Sie es in den Einstellungen oder starten Sie neu, um es zu verwenden
settings-outside-unread = settings.toml kann nicht gelesen werden: { $why }. Bis es repariert ist, wird keine Änderung einer Einstellung gespeichert
settings-branches-none = Jetzt ist kein Branch geschützt
settings-branches-now = Geschützte Branches: { $names }
settings-part-claude = Claude
settings-part-my-claude-plan = Mein Claude-Abo
settings-part-anthropic-api-key = Anthropic-API-Schlüssel
settings-claude-api-key = API-Schlüssel
settings-revert = Änderungen verwerfen
settings-undo = Rückgängig
settings-undo-name = Rückgängig: { $change }
settings-reset-keep = Behalten
settings-reset-now = Zurücksetzen
# Closing while AI fields are not applied (SPEC-0138 v11 behaviour 13h).
settings-close-ask = Noch nicht angewendet: { $fields }. Trotzdem schließen?
settings-close-stay = Weiter bearbeiten
settings-close-discard = Verwerfen
settings-close-apply = Anwenden und schließen
settings-uses-claude-key = Claude — API-Schlüssel von Anthropic
settings-key-stored-name = API-Schlüssel im Schlüsselbund gespeichert
settings-key-stored-for = im Schlüsselbund für { $account }
settings-key-replace = Ersetzen
settings-key-remove = Entfernen…
settings-key-removing = Der Schlüssel wird entfernt… (falls das System nach dem Zugriff auf den Schlüsselbund fragt, erlauben Sie ihn)
settings-key-removed = Schlüssel entfernt
settings-key-not-removed = Schlüssel nicht entfernt: { $why }
settings-key-storing = Der Schlüssel wird gespeichert… (falls das System nach dem Zugriff auf den Schlüsselbund fragt, erlauben Sie ihn)
settings-key-storing-too = { $note }; der API-Schlüssel wird im Schlüsselbund gespeichert… (falls das System nach dem Zugriff auf den Schlüsselbund fragt, erlauben Sie ihn)
settings-key-stored = Schlüssel im Schlüsselbund gespeichert
settings-key-not-stored = Schlüssel nicht gespeichert: { $why }
settings-key-stored-too = { $note }; API-Schlüssel im Schlüsselbund gespeichert
settings-key-not-stored-too = { $note }; API-Schlüssel nicht gespeichert: { $why }
settings-agents-closing = Wenn ein Fenster mit arbeitenden Agenten schließt
settings-agents-closing-ask = Fragen
settings-agents-closing-keep = Weiterlaufen lassen
settings-agents-closing-stop = Stoppen
