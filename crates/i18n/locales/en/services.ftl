### The Services tool window: results of queries, data editors, responses, ports (SPEC-0021, SPEC-0099, SPEC-0190).

## Its tabs and its header
services-output = Output
services-ports = Ports
services-response = Response
services-plan = Plan
services-schema-diff = Schema Diff
services-result = Result { $n }
services-running = Running…
services-output-empty = Run SQL or an HTTP request from its file with ⌘↩ (Ctrl+Enter)
services-environment = HTTP environment
services-environment-short = Env: { $name } ▾
services-environment-name = Environment { $name }
services-environment-none = none

## The ports of a remote host
services-ports-none = No program started on { $host } listens on a port
services-port-forwarded = Port { $port } → { $local }
services-port-debug = Port { $port } — debug port, reached by the debugger through the session
services-port-of = Port { $port } — { $kind } — { $command }
services-port-open = Open in Browser
services-port-stop = Stop Forwarding
services-port-forward = Forward

## The row above a result: what it shows, its pages, its buttons
services-rows =
    { $n ->
        [one] 1 row
       *[other] { $n } rows
    }
services-rows-range = { $from }–{ $to } of { $total }
services-rows-none = 0 of { $total }
services-rows-filtered = { $rows } (filtered from { $total })
services-filter = Filter
services-page-size = Page: { $size } ▾
services-page-size-title = Rows per page
services-page-size-all = All
services-page-size-default = { $size } (default)
services-transpose = Transpose
services-view-table = Table
services-view-tree = Tree
services-view-text = Text
services-add-row = + Row
services-delete-row = − Row
services-preview = Preview
services-copy-as = Copy as: { $format } ▾
services-record = Record
services-export = Export…
services-header-row = Header row
services-tx = Tx: { $mode } ▾
services-tx-mode = Transaction mode
services-tx-auto = Auto
services-tx-manual = Manual
services-isolation = Isolation
services-isolation-default = Database default

## The list of a column's values
services-values-of = Values of { $name }
services-values-only = Only
services-values-all = Select all

## The side panel
services-side-value = Value
services-side-summary = Summary
services-value-edit = Edit
services-value-apply = Apply (⌘↩)
services-value-cancel = Cancel (Esc)

## The line under a result
services-line = { $rows } · { $ms } ms
services-loading = loading…
services-editing = editing `{ $table }`
services-note-where = A data editor filters on the server: type the WHERE clause
services-note-isolation = Commit or roll back before changing the isolation level
services-note-one-table = Read-only: the query does not select from one table with its key
services-note-view = Read-only: `{ $name }` is a view
services-note-read-only = Read-only: { $why }
services-note-not-a-column = `{ $column }` is not a column of `{ $table }`
services-note-table-view = Cells are edited in the table view
services-note-no-result = no result
services-note-no-key = The table has no key: pages may overlap
services-note-closed = the connection closed
services-note-submitting = Submitting { $n } change(s)…
services-note-committed = { $n } change(s) committed
services-note-rolled-back = { $n } change(s) rolled back
services-note-applied = { $n } change(s) applied in the transaction; Commit or Rollback
services-note-batch-failed = failed; this batch was rolled back, earlier ones stay: { $why }
services-note-batch-failed-at = change { $n } failed; this batch was rolled back, earlier ones stay: { $why }
services-note-failed = failed, nothing was changed: { $why }
services-note-failed-at = change { $n } failed, nothing was changed: { $why }
services-said-closed = { $title }: closed with an open transaction; { $n } change(s) rolled back
services-said-auto = { $title }: switched to Auto; { $n } uncommitted change(s) rolled back
## The statements that submitting would run
services-pending = Pending statements
services-pending-none = No pending changes

## The dialog Export Data
services-export-title = Export Data
services-export-formats = Formats
services-export-rows = Rows
services-export-selection = Selection
services-export-loaded = Loaded rows
services-export-all = All rows of the table
services-export-options = Options
services-export-options-name = Export options
services-export-to = To
services-export-file = File
services-export-clipboard = Clipboard
services-export-do = Export
services-export-reading = Reading all rows…
services-export-done = { $n } row(s) exported to { $file }
services-export-copied = { $n } row(s) copied to the clipboard

## The tab Plan: its views, the measures of the flame view, its hints
services-plan-tree = Tree
services-plan-diagram = Diagram
services-plan-flame = Flame
services-plan-raw = Raw
services-plan-total = Total cost
services-plan-startup = Startup cost
services-plan-time = Time
services-plan-fit = Fit
services-plan-keys = ⌥R switches · ↑↓ step · ⌘C copies
services-plan-keys-hints = ⌥R switches · ↑↓ step · ⌘C copies · ⌥H hints
services-plan-measured = Measured
services-plan-rolled-back = Measured; the statement's changes were rolled back
services-plan-more-hints =
    { $n ->
        [one] 1 more hint ▾
       *[other] { $n } more hints ▾
    }
services-plan-fewer-hints = fewer hints ▴
services-plan-share = Share of the plan's cost
services-plan-hint = ⚠ Hint

## The tab Schema Diff
services-schema-direction = `{ $target }` becomes like `{ $source }`
services-schema-swap = Swap
services-schema-open = Open Script
