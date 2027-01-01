### Dateioperationen: ihre Namen, warum Rückgängig abgelehnt wurde, und Kodierungen
### needs native review

e4-step-one =
    { $kind ->
        [new-folder] Neuer Ordner: { $name }
        [new-file] Neue Datei: { $name }
        [rename] Umbenennen: { $name }
        [move] Verschieben: { $name }
        [copy] Kopieren: { $name }
       *[other] Löschen: { $name }
    }
e4-step-many =
    { $kind ->
        [new-folder] Neuer Ordner: { $n } Elemente
        [new-file] Neue Datei: { $n } Elemente
        [rename] Umbenennen: { $n } Elemente
        [move] Verschieben: { $n } Elemente
        [copy] Kopieren: { $n } Elemente
       *[other] Löschen: { $n } Elemente
    }
e4-step-rename = { $old } in { $name } umbenennen
e4-step-move = { $name } nach { $dir } verschieben
e4-step-move-root = { $name } in den Projektordner verschieben
e4-undo-changed = { $path } wurde seit der Operation geändert; nichts wurde angefasst
e4-undo-exists = { $path } ist schon vorhanden; nichts wurde angefasst
e4-undo-gone = { $path } ist nicht mehr vorhanden; nichts wurde angefasst
e4-undo-store-changed = die aufbewahrte Kopie von { $path } wurde im Rückgängig-Speicher geändert; nichts wurde angefasst
e4-undo-store-gone = die aufbewahrte Kopie von { $path } fehlt im Rückgängig-Speicher
e4-undo-no-store = der Rückgängig-Speicher ({ $dir }) ist kein Ordner im Projekt
e4-enc-marked = ihre Bytes beginnen mit der Byte-Order-Markierung von { $charset }
e4-enc-needs-mark = { $charset } braucht seine Byte-Order-Markierung, die die Datei nicht hat
e4-enc-not-valid = ihre Bytes sind kein gültiges { $charset }
e4-enc-no-mark = { $charset } hat keine Byte-Order-Markierung
e4-enc-always-mark = { $charset } hat immer seine Byte-Order-Markierung
e4-enc-has-mark = die Datei hat schon eine Byte-Order-Markierung
e4-enc-lacks-mark = die Datei hat keine Byte-Order-Markierung
