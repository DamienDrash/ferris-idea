### Renaming in a database: what the statement changes and what undo leaves (SPEC-0164).
### protected: bundled texts only

refactor-asks-undo = Undo took back { $file } only: in the database { $keeps }
refactor-asks-keep = Keep the database as it is
refactor-asks-keeps-column = the column is still { $name }
refactor-asks-keeps-table = the table is still called { $name }
refactor-asks-keeps-view = the view is still called { $name }
refactor-asks-keeps-index = the index is still called { $name }
refactor-asks-keeps-routine = the routine is still called { $name }
refactor-asks-keeps-sequence = the sequence is still called { $name }
refactor-asks-keeps-constraint = the { $kind } is still called { $name }
refactor-asks-keeps-type = { $column } is still { $kind }
refactor-asks-type-back = Change the type back in the database…
refactor-asks-name-back = Rename back in the database…
refactor-asks-read-only = Connection `{ $name }` is read-only; nothing was renamed
refactor-asks-other-connection = · bound to { $name }, not changed: its database keeps the old name
refactor-asks-runs = Runs the statement on the connection, then changes the files
refactor-asks-refused = The database refused it; nothing changed: { $error }
refactor-asks-rolled-back = { $error } (in `{ $statement }`; the whole refactoring was rolled back)
