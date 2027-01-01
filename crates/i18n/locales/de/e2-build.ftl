### Build-Werkzeuge: Synchronisieren, Laufkonfigurationen und Projekt bauen (SPEC-0369).
### needs native review

build-say-keymap = Tastaturbelegung nicht gespeichert: { $why }
build-say-waiting = Synchronisieren wartet auf die Aufgaben „Before Sync“…
build-say-stopped = Synchronisieren abgebrochen: eine Aufgabe „Before Sync“ ist fehlgeschlagen (siehe ihren Ausführen-Tab)
build-say-read-again = Build-Dateien neu eingelesen; im abgesicherten Modus werden keine Abhängigkeiten aufgelöst
build-say-syncing = Build-Änderungen werden synchronisiert…
build-say-exists = Eine Laufkonfiguration namens „{ $name }“ gibt es schon
build-say-saved = Laufkonfiguration „{ $name }“ gespeichert
build-say-not-saved = Die Laufkonfiguration konnte nicht gespeichert werden: { $why }
build-say-copied = Kopiert: { $line }
build-say-no-port = Kein freier Port für den Debugger: { $why }
build-say-jvm-port = { $name }: warte, bis die JVM auf Port { $port } lauscht…
build-say-no-jvm = { $name }: die Aufgabe hat keine JVM zum Debuggen gestartet
build-say-nothing = Nichts zu bauen: kein Maven-, Gradle-, Cargo- oder Go-Modul
build-say-steps = Projekt bauen: { $steps }
build-say-no-task = { $id }: in diesem Projekt gibt es diese Aufgabe nicht
build-say-type-goal = Ein Ziel oder eine Aufgabe eingeben, z. B. clean install
