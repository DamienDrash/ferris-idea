### Änderungslisten im Werkzeugfenster Commit (SPEC-0335).
### needs native review

changelists-new = Neue Änderungsliste…
changelists-edit = Änderungsliste bearbeiten…
changelists-set-active = Als aktive Änderungsliste setzen
changelists-delete = Änderungsliste löschen
changelists-move = In andere Änderungsliste verschieben…

changelists-ask-new = Neue Änderungsliste
changelists-ask-edit = Änderungsliste „{ $list }“ bearbeiten
changelists-ask-delete =
    { $n ->
        [one] Änderungsliste „{ $list }“ löschen? Die enthaltene Datei wird in die aktive Änderungsliste verschoben.
       *[other] Änderungsliste „{ $list }“ löschen? Die { $n } enthaltenen Dateien werden in die aktive Änderungsliste verschoben.
    }
changelists-ask-delete-active-empty = Aktive Änderungsliste „{ $list }“ löschen? Wählen Sie die Änderungsliste, die aktiv wird:
changelists-ask-delete-active =
    { $n ->
        [one] Aktive Änderungsliste „{ $list }“ löschen? Wählen Sie die Änderungsliste, in die die enthaltene Datei verschoben wird; sie wird aktiv:
       *[other] Aktive Änderungsliste „{ $list }“ löschen? Wählen Sie die Änderungsliste, in die die { $n } enthaltenen Dateien verschoben werden; sie wird aktiv:
    }
changelists-ask-move =
    { $n ->
        [one] 1 Datei in diese Änderungsliste verschieben:
       *[other] { $n } Dateien in diese Änderungsliste verschieben:
    }
changelists-create = Erstellen
changelists-move-files = Verschieben
changelists-is-new = Neu
changelists-make-active = Aktiv setzen
changelists-files =
    { $n ->
        [one] 1 Datei
       *[other] { $n } Dateien
    }

changelists-name-blank = Eine Änderungsliste braucht einen Namen
changelists-name-long = Der Name einer Änderungsliste hat höchstens { $max } Zeichen
changelists-name-control = Der Name einer Änderungsliste darf keine Steuerzeichen enthalten
changelists-name-taken = Eine Änderungsliste „{ $list }“ gibt es schon
changelists-unknown = Es gibt keine Änderungsliste „{ $list }“
changelists-too-many = Ein Projekt hat höchstens { $max } Änderungslisten
changelists-needs-active = Zum Löschen der aktiven Änderungsliste muss feststehen, welche aktiv wird
changelists-same-list = Die gelöschte Änderungsliste kann nicht die aktive werden
