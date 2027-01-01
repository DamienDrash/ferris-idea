### Die Vertrauensfrage und was das Fenster im sicheren Modus sagt (SPEC-0278 Verhalten 2, 3, 5 und 7).
### protected: bundled texts only
### needs native review

trust-question = Vertrauen Sie dem Projekt „{ $name }“?
trust-why = Wenn Sie ihm vertrauen, darf Ferris IDEA Programme aus diesem Ordner starten, einige davon von selbst und ohne noch einmal zu fragen. Sprachserver starten mit allen Funktionen neu, und Build-Dateien dürfen ausgeführt werden, um das Projekt zu lesen. All diese Programme können Ihre Dateien lesen, ändern und löschen. Vertrauen Sie nur Ordnern, deren Herkunft Sie kennen.
trust-found = Hier gefunden:
trust-found-nothing = Noch keine Build-Dateien oder Run-Konfigurationen gefunden; später hinzugefügte dürfen dann auch laufen.
trust-safe-mode = Im sicheren Modus können Sie lesen, suchen, bearbeiten und speichern. Ferris IDEA startet kein Programm des Projekts, und Git ändert nichts. Befehle, die Sie im Terminal eingeben, laufen trotzdem. Sie können dem Projekt später vertrauen.
trust-open-safe = Im sicheren Modus öffnen
trust-stay-safe = Im sicheren Modus bleiben
trust-folder = Jedem Projekt in „{ $name }“ vertrauen
trust-project = Projekt vertrauen
trust-dont-open = Nicht öffnen
trust-done = { $path } ist jetzt vertraut. Ferris IDEA darf seine Programme, Sprach- und Build-Werkzeuge starten. Vorher Abgelehntes wurde nicht wiederholt
trust-done-folder = Jedes Projekt in { $path } ist jetzt vertraut, auch später hinzugefügte. Ferris IDEA darf ihre Programme starten
trust-not-kept = Das Projekt bleibt im sicheren Modus: Ihre Antwort ließ sich nicht speichern ({ $why })
trust-no-folder = Das Projekt bleibt im sicheren Modus: Ferris IDEA hat keinen Einstellungsordner für Ihre Antwort
trust-banner = Sicherer Modus: Sie können lesen, bearbeiten und speichern. Bis Sie diesem Projekt vertrauen, startet Ferris IDEA keines seiner Programme, und Git ändert nichts.
trust-banner-short = Sicherer Modus: Programme und Git-Änderungen sind aus
# The title is the one Find Action lists.
trust-by-key = { $key }, dann „{ $title }“
trust-refused = Nicht gestartet: Dieses Projekt ist im sicheren Modus, Ferris IDEA startet keines seiner Programme
trust-refused-git = Nicht ausgeführt: Dieses Projekt ist im sicheren Modus, Git ändert hier nichts. Git könnte Programme starten, die das Projekt nennt. Ihre Dateien sind unverändert
trust-held = Zurückgehalten: Das Projekt ist im sicheren Modus
trust-held-start = Ferris IDEA startet keines seiner Programme
trust-held-git = Git ändert hier nichts
trust-held-commit = Sicherer Modus: Git ändert hier nichts, darum sind Committen und Zurücksetzen zurückgehalten.

trust-runs-cargo = Programme, die beim Bauen oder Prüfen des Projekts laufen, eigene und die der Abhängigkeiten (Build-Skripte, Makros)
trust-runs-build-rs = ein Programm, das beim Bauen oder Prüfen des Projekts läuft
trust-runs-cargo-config = Programme, die Cargo und rust-analyzer starten
trust-runs-toolchain = der hier genannte Rust-Compiler, der auch aus einem Ordner kommen kann
trust-runs-gradle = Gradle führt diese Datei als Programm aus, wenn es das Projekt liest
trust-runs-gradlew = ein Skript, das Gradle herunterlädt und startet
trust-runs-maven = Maven kann hier genannte Plugins starten, wenn es die Bibliotheken nachschlägt
trust-runs-mvnw = ein Skript, das Maven herunterlädt und startet
trust-runs-sbt = sbt führt diese Datei als Programm aus, wenn es das Projekt liest
trust-runs-swift = Swift führt diese Datei als Programm aus, wenn es das Projekt liest
trust-runs-bundler = Ruby-Programme, die Bundler ausführt
trust-runs-r = R führt diese Datei aus, wenn es im Projekt startet
trust-runs-npm = Skripte, die npm ausführt
trust-runs-svelte = ein Skript, das der Svelte-Sprachserver ausführt
trust-runs-processors = Programme, die Java beim Kompilieren ausführt
trust-runs-node = ESLint, Prettier und TypeScript des Projekts
trust-runs-python = das Python des Projekts
trust-runs-setup-py = ein Programm, das beim Installieren oder Verpacken des Projekts läuft
trust-runs-run = Run-Konfigurationen
trust-runs-gates = Prüfungen, die Programme starten
trust-runs-lua = Plugins, die der Lua-Sprachserver ausführt

## The button of an answer that only trust can change
answer-trust = Projekt vertrauen…
