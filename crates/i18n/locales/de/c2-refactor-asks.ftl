### Umbenennen in einer Datenbank: was die Anweisung ändert und was Rückgängig stehen lässt.
### needs native review

refactor-asks-undo = Rückgängig hat nur { $file } zurückgenommen: In der Datenbank { $keeps }
refactor-asks-keep = Datenbank so lassen
refactor-asks-keeps-column = heißt die Spalte weiterhin { $name }
refactor-asks-keeps-table = heißt die Tabelle weiterhin { $name }
refactor-asks-keeps-view = heißt die Sicht weiterhin { $name }
refactor-asks-keeps-index = heißt der Index weiterhin { $name }
refactor-asks-keeps-routine = heißt die Routine weiterhin { $name }
refactor-asks-keeps-sequence = heißt die Sequenz weiterhin { $name }
refactor-asks-keeps-constraint = heißt das Objekt ({ $kind }) weiterhin { $name }
refactor-asks-keeps-type = ist { $column } weiterhin { $kind }
refactor-asks-type-back = Typ in der Datenbank zurückändern…
refactor-asks-name-back = In der Datenbank zurückbenennen…
refactor-asks-read-only = Verbindung `{ $name }` ist schreibgeschützt; nichts wurde umbenannt
refactor-asks-other-connection = · an { $name } gebunden, nicht geändert: Dessen Datenbank behält den alten Namen
refactor-asks-runs = Führt die Anweisung auf der Verbindung aus und ändert dann die Dateien
refactor-asks-refused = Die Datenbank hat abgelehnt; nichts wurde geändert: { $error }
refactor-asks-rolled-back = { $error } (in `{ $statement }`; das ganze Refactoring wurde zurückgerollt)
