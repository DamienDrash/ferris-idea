### Die Antwort nach dem Löschen im Projektbaum, mit dem Weg zurück (SPEC-0275 Verhalten 51).
### needs native review

delete-done = { $name } gelöscht.
delete-done-items = { $count } Elemente gelöscht.
delete-bring-back = Zurückholen
delete-back = { $name } ist wieder da.
delete-back-items = { $count } Elemente sind wieder da.
delete-gone = Nichts zurückgeholt: Die letzte Dateioperation ist kein Löschen, das sich zurücknehmen lässt.
delete-row = gelöscht
delete-row-name = { $name }, gelöscht
delete-row-bring-back = { $name } zurückholen
delete-not-back = { $name } wurde nicht zurückgeholt: { $why }.
delete-not-back-occupied = Nichts zurückgeholt: Unter { $path } liegt jetzt etwas anderes. Es bleibt, wie es ist.
delete-not-back-folder = { $name } wurde nicht zurückgeholt: Der Ordner { $folder } ist nicht mehr da.
delete-safe-needs = „Löschen mit Verwendungsprüfung“ braucht eine Deklaration im Editor oder eine Datei im Projektbaum
delete-safe-no-language = „Löschen mit Verwendungsprüfung“ braucht einen Sprachserver: Ferris IDEA kennt keine Sprache für { $name }
delete-safe-remote = „Löschen mit Verwendungsprüfung“ ist für ein entferntes Dokument nicht verfügbar
delete-safe-looking = Löschen mit Verwendungsprüfung: Verwendungen von `{ $name }` werden gesucht…
delete-safe-mentions = Löschen mit Verwendungsprüfung: Erwähnungen von { $name } werden gesucht…
delete-safe-mentions-many = Löschen mit Verwendungsprüfung: Erwähnungen von { $n } Elementen werden gesucht…
delete-items = { $n } Elemente
delete-safe-changed = Die Datei hat sich seit der Suche geändert; nichts wurde gelöscht, starten Sie „Löschen mit Verwendungsprüfung“ noch einmal
delete-safe-done = `{ $name }` gelöscht; { $key } holt es zurück
delete-safe-done-in = `{ $name }` in { $file } gelöscht; der alte Text steht im lokalen Verlauf
delete-safe-left =
    { $n ->
        [one] { $done }; 1 Verwendung bleibt übrig
       *[other] { $done }; { $n } Verwendungen bleiben übrig
    }
