### The Database tool window (SPEC-0089).

database-panel = Database
database-from-idea = From the project's .idea, not added yet
database-add = Add…

## The buttons of the header, as a screen reader says them
database-new = New Data Source…
database-edit = Edit
database-refresh = Refresh
database-show-ddl = Show DDL
database-console = SQL Console
database-table-data = Table Data
database-doc = Quick Documentation
database-filter = Filter Schemas
database-collapse-all = Collapse All
database-collapse = Collapse
database-expand = Expand

## Titles of Rename and Change Type
database-rename-index = Rename index { $name } of { $table }
database-rename-routine = Rename routine { $name }
database-rename-sequence = Rename sequence { $name }
database-rename-constraint = Rename { $kind } { $name } of { $table }
database-rename-foreign-key = Rename foreign key { $name } of { $table }
database-rename-column = Rename column { $table }.{ $column }
database-rename-table = Rename table { $table }
database-rename-view = Rename view { $table }
database-change-type = Change type of column { $table }.{ $column }
database-change-type-in = Change column type in { $table }
database-change-type-first = Select a column of a loaded table to change its type
database-rename-first = Rename works on a table, view, column, index, sequence or named foreign key of a loaded connection

## Quick documentation of a connection
database-doc-none = No documentation: select a connection, table, view or column
database-doc-connection = connection { $name }
database-doc-tunnel = SSH tunnel through { $host }
database-doc-manual = Consoles and editors start in Manual
database-doc-timeout = Statements end after { $seconds } s
database-doc-startup = Runs a startup script after connecting
database-doc-schemas = Schemas: { $schemas }

## Rows of the tree
database-loading = Loading…
database-loading-keychain = Loading… (if the system asks for keychain access, allow it)
database-loading-more = Loading more…
database-no-tables = No tables
database-empty = Empty
database-unread = Could not read it: { $error }
database-unread-more = Could not read more, click or Enter tries again: { $error }
database-unread-schema = Could not read the schema: { $error }
database-retry = Retry
database-sequences = sequences
database-schema = schema
database-tls-no = TLS: no
database-unreadable = cannot be read: { $reason }
database-index-where = where { $condition }
database-primary-key = primary key
database-foreign-key = foreign key
database-not-null = not null
database-generated = generated ({ $kind })

## Definitions
database-ddl-reading = Reading the definition of `{ $name }`…
database-ddl-none = { $connection } has no { $kind } `{ $name }`
database-ddl-no-table = { $connection } has no table or view `{ $name }`
database-ddl-no-folder = no cache folder for the DDL
database-ddl-stated = DDL of `{ $name }`: as the database states it, read-only
database-ddl-generated = DDL of `{ $name }`: generated from the schema, read-only
## Folders of the tree
database-tables = tables
database-views = views
database-view = view
database-columns = columns
database-keys = keys
database-indexes = indexes
database-unique = unique
database-functions = functions
database-procedures = procedures
database-triggers = triggers
database-types = types
database-aggregates = aggregates
