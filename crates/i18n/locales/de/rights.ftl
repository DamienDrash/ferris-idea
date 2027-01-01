### Buttons of a row in Settings that give or take rights (SPEC-0126 behaviours 3 and 4, SPEC-0278 behaviour 8).
### needs native review

rights-use = Verwenden
rights-leave = Nicht mehr verwenden
rights-enable = Einschalten
rights-disable = Ausschalten
rights-grant = Rechte erteilen
rights-withdraw = Rechte entziehen
rights-revoke-network = Netzwerkzugriff widerrufen
rights-remove = Entfernen
rights-keep = Behalten

# The question of a plugin's row, on the note line.
rights-remove-plugin = { $plugin } und seine Rechte entfernen? Noch einmal Entf oder „Entfernen“ drücken; Esc behält es

# "Approve with the keyboard" asks in its row (SPEC-0388 behaviours 48 and 51).
rights-approval-exposes = Das gibt frei: Zwei Tastendrücke genehmigen die Anfrage eines Agenten; eine festgehaltene oder versehentlich gedrückte Taste kann sie erlauben
rights-keep-off = Ausgeschaltet lassen
rights-turn-on = Einschalten: { $choice }

# Buttons of the AI Assistant page (SPEC-0138 v12 behaviour 1a). $file is a path, $reason an error of the system.
rights-ai-sign-in = Anmelden …
rights-ai-sign-in-plan = Mit Ihrem Abo anmelden …
rights-ai-sign-out = Abmelden
rights-ai-connect = Verbinden …
rights-ai-install = Claude Code installieren …
rights-ai-update = Im Terminal aktualisieren
rights-ai-check = Erneut prüfen
rights-ai-replace-token = Token ersetzen …
rights-ai-remove-token = Token entfernen
rights-ai-details = Details
rights-ai-open-terminal = Im Terminal öffnen
rights-ai-find-agents = Agenten auf diesem Computer suchen …
rights-ai-edit-config = Agenten-Konfiguration bearbeiten
rights-ai-create-config = Datei anlegen
rights-ai-config-missing = { $file } gibt es noch nicht. Darin steht, welche Agenten starten dürfen und mit welchen Rechten. „Datei anlegen“ schreibt eine, die keinen startet; Esc lässt es.
rights-ai-config-failed = { $file } wurde nicht angelegt: { $reason }
rights-ai-person-only = Diese Schaltfläche können nur Sie drücken, kein Programm

# An option that lowers security asks in its row (SPEC-0388 behaviour 48). $setting is its label, $exposes one of these sentences.
rights-exposes-ai = Das gibt frei: Fragen und angehängter Code gehen an den gewählten Dienst
rights-exposes-mcp-http = Das gibt frei: Jedes Programm auf diesem Computer, das das Token lesen kann, darf die IDE aufrufen
rights-exposes-window = Das gibt frei: Agenten und Skripte mit diesem Recht können im Fenster alles, was Sie können
rights-exposes-force-push = Das gibt frei: Commits auf einem entfernten Branch können durch Ihre ersetzt werden
rights-exposes-classic-kex = Das gibt frei: SSH-Verbindungen zu Azure DevOps laufen ohne Schutz vor künftigen Quantencomputern
rights-exposes-proxy-command = Das gibt frei: Für die Verbindung läuft ein Programm, das Ferris IDEA nicht an seine Regeln binden kann; jede Verwendung wird protokolliert
rights-exposes-ptrace = Das gibt frei: Prozesse im Container dieses Projekts dürfen einander verfolgen
rights-exposes-sudo = Das gibt frei: Programme im Container dieses Projekts dürfen ihre Rechte erweitern
rights-turn-on-now = Einschalten
rights-is-on = { $setting } ist eingeschaltet. { $exposes }

# The badge of a row that lowers security, why two of them are on by default, and the question before an address is taken (SPEC-0388 behaviours 47, 48 and 52). $exposes is one of the sentences, $address the address typed.
rights-lowers-security = Senkt die Sicherheit
rights-why-force-push = Standardmäßig eingeschaltet. Warum: Ein eigener Branch nach einem Rebase lässt sich sonst nicht pushen; hat inzwischen jemand anderes gepusht, wird abgelehnt, und geschützte Branches werden nie mit Force gepusht
rights-why-classic-kex = Standardmäßig eingeschaltet. Warum: Dieser Dienst bietet keinen neueren Schlüsselaustausch, Klonen, Abrufen und Pushen über SSH würden dort scheitern; er gilt nur für Hosts von Azure DevOps
rights-exposes-endpoint = Das gibt frei: Fragen und angehängter Code gehen an diese Adresse
rights-exposes-endpoint-key = Das gibt frei: Fragen, angehängter Code und der eingegebene API-Schlüssel gehen an diese Adresse
rights-exposes-completion-endpoint = Das gibt frei: Der Code um die Schreibmarke geht bei jeder Tipppause an diese Adresse
rights-exposes-report-address = Das gibt frei: Ein Problembericht, den Sie senden, geht an diese Adresse
rights-exposes-at = { $exposes }: { $address }
rights-not-this-address = Nicht verwenden
rights-use-this-address = Diese Adresse verwenden

# The page Permissions & Access (SPEC-0388 behaviours 54 to 63): the plain name of each right and what it allows. The names are quoted in two of the sentences: “Use Git remotes” and “Change the repository”
rights-name-write = Dateien ändern
rights-name-vcs-write = Das Repository ändern
rights-name-vcs-history = Den Git-Verlauf umschreiben
rights-name-trust = Dem Projekt vertrauen
rights-name-secret-read = Geheime Dateien lesen
rights-name-run = Programme starten
rights-name-debug = Debuggen
rights-name-terminal-read = Das Terminal lesen
rights-name-http = HTTP-Anfragen senden
rights-name-remote = Git-Remotes verwenden
rights-name-ssh = SSH-Hosts erreichen
rights-name-ports = Ports weiterleiten
rights-name-ui = Das Fenster bedienen
rights-name-settings = Ihre Einstellungen ändern
rights-name-quit = Beenden
rights-name-agents = Andere Agenten steuern
rights-name-recent-projects = Letzte Projekte lesen
rights-name-vault = Zugangsdaten ablegen
rights-name-ticket-write = Tickets ändern
rights-name-portfolio = Das Portfolio lesen
rights-name-audit-read = Das Audit-Protokoll lesen
rights-means-write = Dateien des Projekts anlegen, ändern, verschieben und löschen.
rights-means-vcs-write = Committen, Branches anlegen und wechseln, mergen, stashen, pullen und pushen. Pushen erlaubt auch „Git-Remotes verwenden“.
rights-means-vcs-history = Rebase, Reset, Commits ändern oder verwerfen, Branches löschen, gepushte oder ältere Arbeit rückgängig machen.
rights-means-trust = Das Projekt als vertrauenswürdig markieren, sodass sein eigener Code laufen darf.
rights-means-secret-read = Dateien lesen, die oft Geheimnisse enthalten (.env, Schlüssel, Zugangsdaten), und die privaten Werte des HTTP-Clients.
rights-means-run = Startkonfigurationen und Befehle auf diesem Computer starten.
rights-means-debug = Debug-Sitzungen starten.
rights-means-terminal-read = Die Ausgabe der Terminal-Tabs lesen; Geheimnisse sind verdeckt.
rights-means-http = Anfragen über den HTTP-Client senden.
rights-means-remote = Abrufen, pullen und pushen. Pushen erlaubt auch „Das Repository ändern“.
rights-means-ssh = Dateien auf Ihren SSH-Hosts durchsuchen, lesen und schreiben.
rights-means-ports = Einen Port vom Host eines entfernten Projekts nur auf diesem Computer erreichbar machen.
rights-means-ui = Die Oberfläche lesen, darin klicken, tippen und Tasten drücken.
rights-means-settings = Einstellungen, Tastenbelegung, Design und Plugin-Rechte ändern; sie gelten für jedes Projekt.
rights-means-quit = Ferris IDEA beenden oder das Fenster eines Projekts schließen.
rights-means-agents = Die von Ihnen eingerichteten Agenten starten, beauftragen und stoppen, ihre Ausgabe lesen, ihre Rechteanfragen beantworten.
rights-means-recent-projects = Die Ordner der anderen Projekte sehen, die Sie zuletzt geöffnet haben.
rights-means-vault = Einträge im Tresor ablegen, erzeugen, auflisten und entfernen, nie einen Wert lesen; jede Verwendung geben Sie frei.
rights-means-ticket-write = Tickets anlegen, kommentieren und weiterbewegen; das Schließen braucht weiterhin Ihre Bestätigung.
rights-means-portfolio = Die wichtigsten Kennzahlen aller Projekte Ihres Portfolios lesen.
rights-means-audit-read = Das Audit-Protokoll eines Servers lesen; es nennt Personen und die Adressen, von denen sie kamen.

# The page Permissions & Access: headings, counts, the words of a cell for screen readers, taking rights back. $project is a folder name, $right one of the names, $file the file that was written
rights-group-files = Dateien und Code
rights-group-run = Ausführen
rights-group-network = Netzwerk
rights-group-ide = Die IDE selbst
rights-group-other = Andere Daten
rights-page-scope = IDE · { $file }, ein Eintrag je Projekt; settings.toml für die zwei Schalter; nichts in einem Projekt kann ein Recht erteilen
rights-page-intro = Was Agenten in jedem Projekt dürfen. Ein Klick auf einen Haken oder die Leertaste nimmt das Recht zurück. Erteilt wird ein Recht dort, wo ein Agent danach fragt, nicht hier.
rights-page-count = { $count } von { $total } erteilt
rights-page-shown = Projekte { $first } bis { $last } von { $total }
rights-page-earlier = Vorherige Projekte
rights-page-later = Weitere Projekte
rights-cell-granted = { $right }, { $project }, erteilt
rights-cell-not-granted = { $right }, { $project }, nicht erteilt
rights-page-nothing = „{ $right }“ ist in { $project } nicht erteilt. Erteilt wird ein Recht dort, wo ein Agent danach fragt
rights-page-withdrawn = „{ $right }“ Agenten in { $project } entzogen, gespeichert in { $file }
rights-page-returned = „{ $right }“ Agenten in { $project } zurückgegeben
rights-page-withdraw-all = Alle entziehen…
rights-page-withdraw-all-in = Alle entziehen…: { $project }
rights-page-withdraw = Entziehen
rights-page-own-program = Rechte ändern können hier nur Sie, kein Programm
rights-page-unreadable = Die Rechte sind nicht lesbar: { $reason }
rights-page-all-ask = { $count ->
    [one] Agenten in { $project } 1 Recht entziehen?
   *[other] Agenten in { $project } { $count } Rechte entziehen?
}
rights-page-all-withdrawn = { $count ->
    [one] Agenten in { $project } 1 Recht entzogen, gespeichert in { $file }
   *[other] Agenten in { $project } { $count } Rechte entzogen, gespeichert in { $file }
}
rights-page-all-returned = { $count ->
    [one] Agenten in { $project } 1 Recht zurückgegeben
   *[other] Agenten in { $project } { $count } Rechte zurückgegeben
}

# Under the table of Permissions & Access (SPEC-0388 behaviours 61 and 62): where agents may push, and their rights on database connections. $connection is the name of a connection, $rights a list of the four names
rights-page-push = { $count ->
    [0] Agenten dürfen in keinem von { $total } Projekten pushen
   *[other] Agenten dürfen in { $count } von { $total } Projekten pushen
}
rights-page-kept-in = Gespeichert in { $file }
rights-page-db = Datenbankverbindungen
rights-page-db-none = Kein Agent hat Rechte an einer Datenbankverbindung.
rights-db-read-schema = Struktur lesen
rights-db-read-data = Daten lesen
rights-db-modify-data = Daten ändern
rights-db-modify-schema = Struktur ändern
rights-page-db-row = { $connection } in { $project }: { $rights }
rights-page-db-remove = Entfernen
rights-page-db-remove-in = Rechte an { $connection } in { $project } entfernen
rights-page-db-withdrawn = Rechte an { $connection } Agenten in { $project } entzogen, gespeichert in { $file }
rights-page-db-returned = Rechte an { $connection } Agenten in { $project } zurückgegeben

# Under them the paired devices, such as a phone (SPEC-0388 behaviour 62a), and what each may do. $device is the name the device gave itself, $rights a list of the nine names, $folders a list of folder names
rights-device-view = Das Projekt lesen
rights-device-edit = Dateien ändern
rights-device-run = Programme und Terminals starten
rights-device-debug = Debuggen
rights-device-vcs-write = Das Repository ändern
rights-device-push = Pushen und pullen
rights-device-ports = Ports weiterleiten
rights-device-agents = Agentenwerkzeuge nutzen
rights-device-ui = Das Fenster bedienen
rights-page-devices = Gekoppelte Geräte
rights-page-devices-none = Kein Gerät ist gekoppelt.
rights-page-device = { $device }: { $rights }
rights-page-device-folders = Darf nur öffnen: { $folders }
rights-page-device-nowhere = Darf kein Projekt öffnen
rights-page-devices-help = Die Rechte eines Geräts gelten für das Gerät, nicht für ein einzelnes Projekt. In der Geräteliste entziehen Sie sie oder entfernen das Gerät.
rights-page-devices-open = Geräte…
rights-page-devices-unreadable = Die Liste der gekoppelten Geräte ist nicht lesbar: { $reason }

# The filter of Settings for what lowers security, the state of each row, its help and a search without a hit (SPEC-0388 behaviours 37 and 38). $count is the number of rows, $project a folder name, $query the text typed.
rights-filter-lowers = Senkt die Sicherheit ({ $count })
rights-state-on = Eingeschaltet
rights-state-off = Ausgeschaltet
rights-state-empty = Leer
rights-state-granted = Erteilt in { $project }
rights-filter-lowers-help = Alles, was die Sicherheit senkt, ob ein- oder ausgeschaltet, und die Rechte der Agenten. Wählen Sie eine Zeile, um zu ihrer Einstellung zu gelangen
rights-filter-lowers-none = Nichts, was die Sicherheit senkt, passt zu „{ $query }“
