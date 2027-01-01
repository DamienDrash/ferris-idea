### Der Dialog Run-/Debug-Konfigurationen (SPEC-0327).
### needs native review

run-config-title = Run-/Debug-Konfigurationen
run-config-select-first = Wählen Sie eine Konfiguration zum Ausführen
run-config-remote = Die Konfigurationen eines entfernten Projekts liegen auf seinem Host; hier werden sie nur zum Lesen gezeigt.

run-config-back = ‹ Konfigurationen
run-config-back-name = Konfigurationen
run-config-templates = Vorlagen
run-config-add = Hinzufügen ⌘N
run-config-remove = Entfernen ⌫
run-config-copy = Kopieren ⌘D
run-config-up = Nach oben ⌥↑
run-config-down = Nach unten ⌥↓
run-config-new-folder = Neuer Ordner
run-config-edit-templates = Vorlagen je Typ bearbeiten…
run-config-edit-templates-name = Vorlagen je Typ bearbeiten
run-config-no-configurations = Keine Run-Konfigurationen
run-config-add-first = Konfiguration hinzufügen…
run-config-add-new = Neue Konfiguration hinzufügen
run-config-empty = leer
run-config-folder-of = Ordner { $name }
run-config-template-name = Vorlage { $kind }

run-config-folder-empty = In diesem Ordner ist noch keine Konfiguration. Er wird mit der ersten in run.toml geschrieben: Wählen Sie eine Konfiguration und dort unter „Ordner“ diesen Ordner.
run-config-folder-members = In diesem Ordner: { $names }
run-config-folder-remove = Ordner entfernen
run-config-folder-remove-hint = Seine Konfigurationen bleiben; sie stehen dann ohne Ordner in der Liste.
run-config-no-folder = Kein Ordner

run-config-template-of = Vorlage: { $kind }
run-config-template-about = Eine neue Konfiguration dieses Typs beginnt als Kopie dieser Vorlage. Bestehende Konfigurationen ändern sich nicht. Gespeichert in .ferris-idea/run.toml.
run-config-interpreter-hint = anstelle von `{ $program }`; leer für `{ $program }`
run-config-options-hint = steht direkt nach dem Programm, Anführungszeichen wie in einer Shell

run-config-choose = Wählen Sie eine Konfiguration oder fügen Sie mit ⌘N eine hinzu
run-config-detected = Aus den Build-Dateien erkannt: Kopieren (⌘D) macht daraus eine bearbeitbare Konfiguration.
run-config-temporary = Temporär: nur für diese Sitzung behalten.
run-config-save-temporary = Konfiguration speichern
run-config-kind = Art
run-config-kind-run = Ausführen
run-config-kind-test = Test
run-config-instances = Instanzen
run-config-single = Nur eine zur Zeit
run-config-multiple = Mehrere Instanzen erlauben
run-config-name = Name
run-config-command = Befehlszeile
run-config-command-hint = das Programm und seine Argumente, Anführungszeichen wie in einer Shell: node main.js "two words"
run-config-cwd = Arbeitsverzeichnis
run-config-cwd-hint = relativ zum Arbeitsbereich; ${"{"}workspace{"}"} ist erlaubt
run-config-environment = Umgebung
run-config-environment-hint = je Zeile ein NAME=Wert
run-config-report = Berichtsformat
run-config-report-hint = libtest, tap oder junit
run-config-report-file = Berichtsdatei
run-config-report-file-hint = JUnit-Datei, die das Werkzeug schreibt, relativ zum Arbeitsbereich
run-config-timeout = Zeitlimit (Sekunden)
run-config-timeout-hint = leer für 600
run-config-folder = Ordner
run-config-folder-hint = gruppiert die Konfiguration in den Listen; leer für keinen
run-config-tasks = Aufgaben vor dem Start
run-config-tasks-hint = je Zeile eine, in dieser Reihenfolge nach den Konfigurationen darüber: build · tool [cwd=Ordner] Befehlszeile · browser [wait=Port] URL (nach dem Start geöffnet; mit wait=, sobald dieser lokale Port antwortet)
run-config-interpreter = Interpreter
run-config-options = Optionen
run-config-folder-name = Ordnername
run-config-before = Vor dem Start
run-config-before-add = Aufgabe vor dem Start hinzufügen
run-config-task-build = Build
run-config-task-tool = Externes Werkzeug ausführen…
run-config-task-browser = Browser öffnen…

run-config-problem = Run-Konfigurationen: { $why }
run-config-none-yet = Keine Ausführungskonfigurationen: [[run]]-Einträge in { $file } ergänzen
run-config-gone = die Konfiguration gibt es nicht mehr
run-config-pin-not-kept = Anheften konnte nicht gespeichert werden: { $why }
run-config-saved-file = { $file } gespeichert
run-config-deleted-temporary = Temporäre Konfiguration { $name } gelöscht
run-config-deleted = { $name } aus { $file } gelöscht
run-config-not-deleted = { $name } konnte nicht gelöscht werden: { $why }
run-config-saved = { $name } in { $file } gespeichert
run-config-not-saved = { $name } konnte nicht gespeichert werden: { $why }
run-config-copied = { $name } nach { $file } kopiert
run-config-not-copied = { $name } konnte nicht kopiert werden: { $why }
