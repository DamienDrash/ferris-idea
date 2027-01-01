### The rename dialog of a database object and the SQL refactorings (SPEC-0164).

refactor-type-new-type = Type the new type
refactor-type-new-name = Type the new name
refactor-db-renaming = Renaming…
refactor-new-type = New type
refactor-new-name = New name
refactor-places =
    { $n ->
        [one] { $n } place
       *[other] { $n } places
    }
refactor-files-change =
    { $n ->
        [one] in { $n } file changes
       *[other] in { $n } files change
    }
refactor-ambiguous-stay =
    { $n ->
        [one] ; { $n } ambiguous place stays as it is
       *[other] ; { $n } ambiguous places stay as they are
    }
refactor-statement = Statement
refactor-changes =
    { $n ->
        [one] { $n } change
       *[other] { $n } changes
    }
refactor-include = , click to include
refactor-line-reason = · line { $line }: { $reason }
refactor-derived = Names that contain the old name
refactor-do = Refactor
refactor-open-bundle = Open a .properties file of a resource bundle first
refactor-not-bundle = Not a .properties file of a resource bundle
refactor-choose-connection = Choose a connection in the Database tool window
refactor-schema-failed = Could not read the schema of { $name }
refactor-caret-on-column = Put the caret on a column to change its type
refactor-expand-columns = Expand column list
refactor-inlined = Inlined `{ $name }`
refactor-inline-caret = Inline: put the caret on the name of a WITH query
refactor-inline-why = Inline: { $why }
refactor-type-now = { $column } is now { $kind }
refactor-db-renamed =
    { $n ->
        [one] Renamed { $old } to { $new }: { $n } place changed
       *[other] Renamed { $old } to { $new }: { $n } places changed
    }
refactor-ambiguous-left =
    { $n ->
        [one] , { $n } ambiguous place left as it is
       *[other] , { $n } ambiguous places left as they are
    }
refactor-skipped = ; changed meanwhile, not edited: { $files }
refactor-derived-renamed =
    { $n ->
        [one] ; { $n } constraint or index name renamed
       *[other] ; { $n } constraint and index names renamed
    }
refactor-undo-hint = ; { $undo } in an open file takes its change back, Show History has the old text of the others
refactor-undo-word = Undo
