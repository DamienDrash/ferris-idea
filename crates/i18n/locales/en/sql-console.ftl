### SQL consoles, SQL files and the consoles of other stores (SPEC-0093, SPEC-0192).

sql-no-export = No result to export: run a query first
sql-running-on = Running on { $connection }: the file reads like { $content }, the data source is { $offered } (Choose Data Source binds another)
sql-no-statement = No statement at the caret
sql-counting = Counting the rows of `{ $table }`…
sql-not-run = Not run
sql-session-ended = the console's session ended
sql-thread-ended = the statement's thread ended
sql-new-console-for = New console for
sql-no-console = Could not create a console: { $error }
sql-open-to-choose = Open a .sql file to choose its data source
sql-data-source-reads = Data source (the file reads like { $content })
sql-data-source = Data source
sql-choose-data-source = Choose Data Source
sql-no-data-source = <no data source>
sql-not-bound = Could not bind the file: { $error }
sql-runs-against = { $file } runs against { $connection }
sql-tx-auto = Tx: Auto
sql-tx-manual = Tx: Manual
sql-tx-manual-count = Tx: Manual ({ $n })

## History, running, cancelling
sql-history = History
sql-query-history = Query History
sql-history-empty = No statements run on this connection yet
sql-cancel = Cancel Running Statement
sql-cancelling = Cancelling the running statement…
sql-cancel-sent = Cancel request sent
sql-cancel-failed-why = Cancel failed: { $error }
sql-cancel-failed = Cancel failed

## The manual transaction in the output
sql-rolled-back-source =
    { $n ->
        [one] Manual transaction rolled back ({ $n } statement(s)): the data source is now { $connection }
       *[other] Manual transaction rolled back ({ $n } statement(s)): the data source is now { $connection }
    }
sql-rolled-back-auto =
    { $n ->
        [one] Manual transaction rolled back ({ $n } statement(s)): the console is in Auto mode
       *[other] Manual transaction rolled back ({ $n } statement(s)): the console is in Auto mode
    }
sql-committed =
    { $n ->
        [one] Committed { $n } statement(s)
       *[other] Committed { $n } statement(s)
    }
sql-rolled-back =
    { $n ->
        [one] Rolled back { $n } statement(s)
       *[other] Rolled back { $n } statement(s)
    }
sql-failed = { $sql } failed: { $error }

## What to run or explain
sql-need-file = Open a .sql file and put the caret on a statement
sql-need-connection = Choose a connection in the Database tool window
sql-explain-one = Explain needs exactly one statement, the selection has { $n }
sql-explained-caret = The selection is not a whole statement: explained the statement at the caret
sql-explained-nothing = The selection is not a whole statement and the caret is on no statement
sql-at-caret = Statement at caret: { $statement }
sql-whole-script =
    { $n ->
        [one] Whole script ({ $n } statements)
       *[other] Whole script ({ $n } statements)
    }
sql-inline-cte = Inline common table expression `{ $name }`
sql-not-offered = { $refactoring } is not offered in SQL files. Offered: Rename{ $rename }, Inline{ $inline } and the context actions.
sql-not-offered-keys = { $refactoring } is not offered in SQL files. Offered: Rename{ $rename }, Inline{ $inline } and the actions of { $keys }.

## Results
sql-note-rows =
    { $n ->
        [one] { $time } · 1 row
       *[other] { $time } · { $n } rows
    }
sql-note-affected =
    { $n ->
        [one] { $time } · 1 row affected
       *[other] { $time } · { $n } rows affected
    }
sql-note-failed = { $time } · failed
sql-rows =
    { $n ->
        [one] 1 row
       *[other] { $n } rows
    }
sql-rows-affected =
    { $n ->
        [one] 1 row affected
       *[other] { $n } rows affected
    }
sql-first-rows = first { $shown } of { $n } rows · { $time }
sql-at-line-column = at line { $line }, column { $column } of the statement
sql-at-column = at column { $column }
sql-statements-not-run =
    { $n ->
        [one] 1 statement not run
       *[other] { $n } statements not run
    }
sql-no-rows = the query returned no rows
sql-not-found = `{ $name }` was not found
sql-over = Over { $scope }

## Consoles of stores
sql-no-command = No command at the caret
sql-documents =
    { $n ->
        [one] 1 document in { $ms } ms
       *[other] { $n } documents in { $ms } ms
    }
sql-first-documents =
    { $n ->
        [one] First 1 document in { $ms } ms
       *[other] First { $n } documents in { $ms } ms
    }
sql-more-not-run =
    { $n ->
        [one] Not run: 1 more command
       *[other] Not run: { $n } more commands
    }
sql-commands-not-run =
    { $n ->
        [one] Not run: 1 command
       *[other] Not run: { $n } commands
    }
sql-console-closed = The console of this result is closed; run the command again
sql-no-documents = the command gave no documents
sql-no-store = No { $system } connection: add one in the Database tool window

## Comparing schemas and objects
compare-reading-schemas = Reading the schemas of `{ $connection }`…
compare-schema-of = Schema of `{ $connection }` to compare
compare-schema-with = Schema of `{ $connection }` to compare with
compare-not-listed = The schemas of `{ $connection }` could not be listed ({ $error }): its current schema is compared
compare-with = Compare `{ $source }` with
compare-object-of = Compare `{ $source }` with an object of
compare-select-object = Select a table or view in the Database window to compare it
compare-this-connection = { $connection } · this connection
compare-reading-tables = Reading the tables of `{ $target }`…
compare-object-gone = `{ $object }` is no longer in `{ $source }`
compare-no-other = `{ $target }` has no other object of that kind to compare with
compare-reading-schema = Reading the schema of `{ $connection }`… (Cancel Schema Read)
compare-running = Comparing `{ $source }` with `{ $target }`… (Cancel Schema Read)
compare-first-action = Compare two schemas first (Compare Schemas)
compare-first = Compare two schemas first
compare-script = Migration script: { $path } (Open Migration Script)
compare-none-running = No comparison or schema read is running
compare-diagram-cancelled = Reading the schema for the diagram was cancelled
compare-cancelled = The comparison was cancelled

## Copy Table
copy-table-title = Copy Table { $table } To…
copy-table-schema = Target schema
copy-table-table = Target table
copy-table-schema-hint = Empty schema: the table's own schema
copy-table-keep = Keep
copy-table-primary-key = Primary key
copy-table-unique = Unique constraints
copy-table-not-null = NOT NULL
copy-table-defaults = Defaults
copy-table-checks = CHECK constraints
copy-table-foreign-keys = Foreign keys
copy-table-rows = Rows
copy-table-reading = Reading the table…
copy-table-type-name = Type the name of the new table
copy-table-closed = the connection closed
copy-table-read-only = Connection `{ $connection }` is read-only; nothing was copied
copy-table-copying = Copying…
