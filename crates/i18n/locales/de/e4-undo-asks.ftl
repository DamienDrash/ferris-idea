### Die Frage, bevor eine Dateioperation zurückgenommen wird, und was ein Löschen aufbewahrt
### needs native review

e4-ask-undo-one =
    { $kind ->
        [new-folder] Neuer Ordner "{ $name }" rückgängig machen?
        [new-file] Neue Datei "{ $name }" rückgängig machen?
        [rename] Umbenennen "{ $name }" rückgängig machen?
        [move] Verschieben "{ $name }" rückgängig machen?
        [copy] Kopieren "{ $name }" rückgängig machen?
       *[other] Löschen "{ $name }" rückgängig machen?
    }
e4-ask-undo-to =
    { $kind ->
        [new-folder] Neuer Ordner "{ $old }" nach "{ $name }" rückgängig machen?
        [new-file] Neue Datei "{ $old }" nach "{ $name }" rückgängig machen?
        [rename] Umbenennen "{ $old }" nach "{ $name }" rückgängig machen?
        [move] Verschieben "{ $old }" nach "{ $name }" rückgängig machen?
        [copy] Kopieren "{ $old }" nach "{ $name }" rückgängig machen?
       *[other] Löschen "{ $old }" nach "{ $name }" rückgängig machen?
    }
e4-ask-undo-many =
    { $kind ->
        [new-folder] Neuer Ordner von { $n } Elementen rückgängig machen?
        [new-file] Neue Datei von { $n } Elementen rückgängig machen?
        [rename] Umbenennen von { $n } Elementen rückgängig machen?
        [move] Verschieben von { $n } Elementen rückgängig machen?
        [copy] Kopieren von { $n } Elementen rückgängig machen?
       *[other] Löschen von { $n } Elementen rückgängig machen?
    }
e4-ask-redo-one =
    { $kind ->
        [new-folder] Neuer Ordner "{ $name }" wiederholen?
        [new-file] Neue Datei "{ $name }" wiederholen?
        [rename] Umbenennen "{ $name }" wiederholen?
        [move] Verschieben "{ $name }" wiederholen?
        [copy] Kopieren "{ $name }" wiederholen?
       *[other] Löschen "{ $name }" wiederholen?
    }
e4-ask-redo-to =
    { $kind ->
        [new-folder] Neuer Ordner "{ $old }" nach "{ $name }" wiederholen?
        [new-file] Neue Datei "{ $old }" nach "{ $name }" wiederholen?
        [rename] Umbenennen "{ $old }" nach "{ $name }" wiederholen?
        [move] Verschieben "{ $old }" nach "{ $name }" wiederholen?
        [copy] Kopieren "{ $old }" nach "{ $name }" wiederholen?
       *[other] Löschen "{ $old }" nach "{ $name }" wiederholen?
    }
e4-ask-redo-many =
    { $kind ->
        [new-folder] Neuer Ordner von { $n } Elementen wiederholen?
        [new-file] Neue Datei von { $n } Elementen wiederholen?
        [rename] Umbenennen von { $n } Elementen wiederholen?
        [move] Verschieben von { $n } Elementen wiederholen?
        [copy] Kopieren von { $n } Elementen wiederholen?
       *[other] Löschen von { $n } Elementen wiederholen?
    }
e4-does-create-undo =
    { $form ->
        [folder] Der Ordner wird aus dem Projekt entfernt.
        [file] Die Datei wird aus dem Projekt entfernt und ihr Tab geschlossen.
       *[other] Sie werden aus dem Projekt entfernt.
    }
e4-does-copy-undo =
    { $form ->
        [folder] Der Ordner wird aus dem Projekt entfernt.
        [file] Die Datei wird aus dem Projekt entfernt.
       *[other] Sie werden aus dem Projekt entfernt.
    }
e4-does-put-back =
    { $form ->
        [folder] Der Ordner wird wiederhergestellt, wie er war.
        [file] Die Datei wird wiederhergestellt, wie sie war.
       *[other] Sie werden wiederhergestellt, wie sie waren.
    }
e4-does-rename-undo =
    { $form ->
        [folder] Der Ordner erhält seinen alten Namen zurück.
        [file] Die Datei erhält ihren alten Namen zurück.
       *[other] Sie erhalten ihre alten Namen zurück.
    }
e4-does-rename-redo =
    { $form ->
        [folder] Der Ordner erhält wieder den neuen Namen.
        [file] Die Datei erhält wieder den neuen Namen.
       *[other] Sie erhalten wieder die neuen Namen.
    }
e4-does-move-undo =
    { $form ->
        [folder] Der Ordner kommt an seinen alten Ort zurück.
        [file] Die Datei kommt an ihren alten Ort zurück.
       *[other] Sie kommen an ihre alten Orte zurück.
    }
e4-does-move-redo =
    { $form ->
        [folder] Der Ordner wird wieder verschoben.
        [file] Die Datei wird wieder verschoben.
       *[other] Sie werden wieder verschoben.
    }
e4-does-delete-undo =
    { $form ->
        [folder] Der Ordner kommt mit seinem Inhalt an seinen Ort zurück.
        [file] Die Datei kommt mit ihrem Inhalt an ihren Ort zurück.
       *[other] Sie kommen mit ihrem Inhalt an ihre Orte zurück.
    }
e4-does-delete-redo =
    { $form ->
        [folder] Der Ordner wird wieder gelöscht und bleibt für Rückgängig aufbewahrt.
        [file] Die Datei wird wieder gelöscht und bleibt für Rückgängig aufbewahrt.
       *[other] Sie werden wieder gelöscht und bleiben für Rückgängig aufbewahrt.
    }
e4-and-more = und { $n } weitere
