### Die Frage vor dem Löschen von Dateien (SPEC-0275 Verhalten 6 und 25).
### needs native review

delete-asks-title = Löschen
delete-asks-cancel = Abbrechen
delete-asks-kept = Gelöschte Dateien bleiben im lokalen Verlauf.
delete-asks-file = Datei „{ $name }“ löschen?
delete-asks-empty-folder = Leeren Ordner „{ $name }“ löschen?
delete-asks-folder =
    Ordner „{ $name }“ mit { $files ->
        [one] 1 Datei
       *[other] { $files } Dateien
    } und { $dirs ->
        [one] 1 Ordner
       *[other] { $dirs } Ordnern
    } löschen?
delete-asks-items =
    { $n } Elemente löschen: { $files ->
        [one] 1 Datei
       *[other] { $files } Dateien
    } und { $dirs ->
        [one] 1 Ordner
       *[other] { $dirs } Ordner
    }?
delete-asks-anyway = Trotzdem löschen
delete-asks-usages =
    { $n ->
        [one] Löschen mit Verwendungsprüfung, { $name }: 1 Verwendung
       *[other] Löschen mit Verwendungsprüfung, { $name }: { $n } Verwendungen
    }
delete-asks-occurrences =
    { $n ->
        [one] Löschen mit Verwendungsprüfung, { $name }: 1 Vorkommen im Text
       *[other] Löschen mit Verwendungsprüfung, { $name }: { $n } Vorkommen im Text
    }
delete-asks-mentions =
    { $n ->
        [one] Löschen mit Verwendungsprüfung, { $name }: 1 Erwähnung
       *[other] Löschen mit Verwendungsprüfung, { $name }: { $n } Erwähnungen
    }
