### Comparing schemas, the ER diagram and the values of a store (SPEC-0150, SPEC-0310).

dbx-est-rows = rows { $n }
dbx-est-cost = cost { $n }
dbx-loops = loops { $n }
dbx-actual = actual { $what }
dbx-op-on = { $operation } on { $object }
dbx-estimated = Estimated: { $what }
dbx-measured = Measured: { $what }
dbx-full-scan = Reads the whole table
dbx-index = index { $name } ({ $columns })
dbx-unique-index = unique index { $name } ({ $columns })
dbx-index-where = where { $condition }
dbx-foreign-key = foreign key ({ $columns }) → { $table } ({ $referenced })
dbx-table = table { $name }
dbx-view = view { $name }
dbx-view-definition = view { $name } (definition)
dbx-column = column { $column }
dbx-column-change = column { $from } → { $to }
dbx-primary-key = primary key ({ $from }) → ({ $to })
dbx-constraint = constraint { $name } { $definition }
dbx-other-schema = { $name } · other schema
dbx-nothing-to-compare = Nothing to compare `{ $name }` with: no other { $dialect } connection and no other schema
dbx-dependency-name = Dependency diagram
dbx-er-name = ER diagram
dbx-exported = { $what } exported to { $file }
dbx-copied-exported = { $what } copied and exported to { $file }
dbx-export-failed = Export failed: { $error }
dbx-artifacts =
    { $n ->
        [one] { $n } artifact
       *[other] { $n } artifacts
    }
dbx-dependencies =
    { $n ->
        [one] { $n } dependency
       *[other] { $n } dependencies
    }
dbx-in-conflict = , { $n } in conflict
dbx-tables =
    { $n ->
        [one] { $n } table
       *[other] { $n } tables
    }
dbx-relationships =
    { $n ->
        [one] { $n } relationship
       *[other] { $n } relationships
    }
dbx-not-shown = { $from } → { $to } (not shown)
dbx-fit = Fit
dbx-layout = Layout
dbx-export = Export ▾
dbx-dependency-title = Dependency Diagram
dbx-er-title = ER Diagram

## Values of a store
dbx-reading = Reading…
dbx-not-read = Not read
dbx-reading-page = Reading page { $page }…
dbx-documents =
    { $n ->
        [one] { $n } document
       *[other] { $n } documents
    }
dbx-page-more = Page { $page } · { $count } documents, more follow
dbx-page-last = Page { $page }, the last · { $count } documents
dbx-spans = the change spans project windows of different kinds; apply it per window
dbx-no-settings-folder = no settings folder for remote projects
dbx-not-project-window = the window is no project window
dbx-not-this-computer = the window has no project of this computer
dbx-typing-late = the window's typing did not reach the store in time
dbx-key-not-text = The name of this key is not text; read it in a console
dbx-connection-changed = The connection "{ $name }" was changed or removed; open it from the tree again
dbx-session-ended-write = the session of the tab ended; whether the change was written shows when the tab is read again
dbx-session-ended = the session of the tab ended
dbx-no-documents = the command gave no documents
