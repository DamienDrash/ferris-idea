### Reasons of the cockpit, problems of the Memory and Knowledge files, refusals of Change Sets (SPEC-0369 behaviour 14)
### needs native review

said-cockpit-no-tests-folder = Es ist kein Einstellungsordner bekannt, daher gibt es keinen Testverlauf
said-cockpit-no-test-run = Im Zeitraum wurde kein Testlauf dieses Projekts beendet
said-cockpit-no-builds = Ferris IDEA zeichnet Builds noch nicht auf; die Testläufe (Kachel Tests) und eine eingerichtete CI sind die späteren Quellen
said-cockpit-no-coverage = Kein lesbarer Coverage-Bericht: gesucht wurde { $a }
said-cockpit-no-lock = Im Projektstamm liegt keine Cargo.lock oder package-lock.json mit Paketen aus einer Registry
said-cockpit-no-advisories-in = Keine lokale Kopie der Sicherheitshinweise in { $a }; Ferris IDEA lädt in dieser Version keine herunter (legen Sie dort OSV-JSON-Einträge ab)
said-cockpit-no-advisories = Keine lokale Kopie der Sicherheitshinweise; Ferris IDEA lädt in dieser Version keine herunter
said-cockpit-no-git = Das Projekt liegt in keinem Git-Repository
said-cockpit-no-branches = Das Repository hat keine Branches
said-cockpit-no-commits = Der Hauptbranch hat keine Commits
said-cockpit-tags-unread = Die Tags konnten nicht gelesen werden: { $a }
said-cockpit-few-deployments = Weniger als zwei Deployments (Tags passend zu { $a }) bis zum Stichtag
said-cockpit-no-queries-folder = Es ist kein Einstellungsordner bekannt, daher gibt es keinen Abfrageverlauf
said-cockpit-no-connection = Keine Datenbankverbindung in diesem Projekt
said-cockpit-no-statement = Keine Anweisung im Zeitraum
said-cockpit-no-tickets-folder = Es ist kein Einstellungsordner bekannt, daher gibt es keine Ticketablage
said-cockpit-no-tickets = Die Ticketablage hat bis zum Stichtag keinen Eintrag
said-cockpit-no-sessions-folder = Es ist kein Einstellungsordner bekannt, daher gibt es keinen Sitzungsverlauf
said-cockpit-no-session = Im Zeitraum wurde keine Agentensitzung dieses Projekts gestartet
said-cockpit-no-service = Kein Dienst verbunden: Verbinden Sie in den Einstellungen des Cockpits ein GitHub-Repository (standardmäßig aus)
said-cockpit-no-cache = Für den Schnappschuss ist kein Cache-Ordner bekannt
said-cockpit-not-fetched = { $a } wurde bis zum Stichtag nicht abgerufen; „Aktualisieren“ ruft es ab

said-memory-inside-workspace = { $a }: liegt im Arbeitsbereich und wird nicht verwendet
said-memory-entry-left-out = { $a }: Eintrag { $b } wird ausgelassen: { $c }
said-memory-graph-left-out = Memory-Eintrag { $a } ausgelassen: { $b }
said-memory-node-left-out = { $a }: Knoten { $b } wird ausgelassen: { $c }
said-memory-edge-left-out = { $a }: Kante { $b } wird ausgelassen: { $c }
said-memory-other-workspace = { $a }: gehört zum Arbeitsbereich { $b }
said-memory-too-large = { $a }: enthält mehr als { $b } Knoten oder { $c } Kanten

said-cs-conflict = Konflikt: { $a }; es wurde nichts geschrieben
said-cs-edited = { $a } wurde geändert, seit die Änderung vorgeschlagen wurde
said-cs-written = { $a } wurde geändert, seit das Änderungsset es geschrieben hat
said-cs-rejected-hunk = { $a }: Block { $b } wurde abgelehnt
said-cs-not-in-set = { $a } gehört nicht zum Änderungsset
said-cs-not-applied = { $a } ist keine angewendete Datei des Änderungssets
said-cs-unknown = Kein Änderungsset `{ $a }`
said-cs-elsewhere = Das Änderungsset { $a } wurde in { $b } begonnen, nicht in diesem Arbeitsbereich; es wurde nichts getan
said-cs-differs = Konflikt: { $a } weichen im Arbeitsbereich von HEAD ab; committen Sie diese Änderungen oder legen Sie sie beiseite und integrieren Sie { $b } erneut; es wurde nichts angelegt
said-java-why-matches = passt zum Java { $a } des Projekts
said-java-why-newer = ist das nächstneuere JDK für das Java { $a } des Projekts
said-java-why-path = java im PATH
said-java-why-newest = neuestes installiertes JDK
