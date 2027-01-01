### Refactorings über mehrere Dateien: Umbenennen, Signatur ändern, Verschieben, gemeinsames Rückgängigmachen (SPEC-0148, SPEC-0193).
### needs native review

refactor-renaming = Wird in { $name } umbenannt…
refactor-rename-nothing = Hier gibt es nichts umzubenennen.
refactor-rename-failed = Umbenennen fehlgeschlagen: { $why }
refactor-rename-cancelled = Umbenennen abgebrochen.
refactor-renamed =
    { $n ->
        [one] { $old } in { $n } Datei in { $new } umbenannt.
       *[other] { $old } in { $n } Dateien in { $new } umbenannt.
    }
refactor-renamed-extra =
    { $n ->
        [one] 1 Vorkommen steht in Kommentaren, Zeichenketten oder Textdateien.
       *[other] { $n } Vorkommen stehen in Kommentaren, Zeichenketten oder Textdateien.
    }
refactor-renamed-file = Die Datei heißt jetzt { $file }.
refactor-signature-reading = Signatur wird gelesen…
refactor-signature-changing = Signatur wird geändert…
refactor-signature-refused = Signatur ändern: { $why }
refactor-signature-failed = Ändern der Signatur fehlgeschlagen: { $why }
refactor-move-save-first = Vor dem Verschieben die Datei speichern
refactor-moving = Wird nach { $folder } verschoben…
refactor-move-failed = Verschieben: { $why }
refactor-move-no-target = kein Zielordner
refactor-move-outside = { $folder } liegt außerhalb des Projekts
refactor-moved = Nach { $path } verschoben
refactor-schema-not-read = Das Schema von { $name } konnte nicht gelesen werden
refactor-cannot-undo = { $name } kann nicht rückgängig gemacht werden: { $file } wurde seitdem geändert. Zuerst diese Änderung rückgängig machen oder aus dem lokalen Verlauf wiederherstellen.
refactor-cannot-redo = { $name } kann nicht wiederholt werden: { $file } wurde seitdem geändert. Zuerst diese Änderung wiederholen oder aus dem lokalen Verlauf wiederherstellen.
refactor-undone = Rückgängig gemacht: { $name } ({ $n } Dateien)
refactor-redone = Wiederholt: { $name } ({ $n } Dateien)
refactor-undo-failed = { $name } rückgängig machen: Schreiben fehlgeschlagen: { $why }
refactor-redo-failed = { $name } wiederholen: Schreiben fehlgeschlagen: { $why }
