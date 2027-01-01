### The connection dialog (SPEC-0108).

conn-title-new = New Connection
conn-title-edit = Edit Connection
conn-form = Connection form
conn-page-general = General
conn-page-options = Options

## Fields; at most 16 characters, or the label does not fit in its column
conn-field-name = Name
conn-field-host = Host
conn-field-port = Port
conn-field-database = Database
conn-field-user = User
conn-field-password = Password
conn-field-file = File
conn-field-comment = Comment
conn-field-url = URL
conn-field-ssh-host = SSH host
conn-field-ssh-port = SSH port
conn-field-ssh-user = SSH user
conn-field-ca-file = CA file
conn-field-cert-file = Cert file
conn-field-key-file = Key file
conn-field-startup-script = Startup script
conn-field-connect-timeout = Connect timeout
conn-field-query-timeout = Query timeout
conn-field-keep-alive = Keep-alive
conn-field-schemas = Schemas
conn-field-system = System

## Hints beside the fields
conn-hint-password-stored = stored in the keychain; type to replace
conn-hint-password = kept in the system keychain
conn-hint-port = { $port } when empty
conn-hint-port-default = default port when empty
conn-hint-url = paste a URL, Enter fills the fields
conn-hint-ssh-host = alias or host; keys and agent only
conn-hint-ssh-config = from ~/.ssh/config when empty
conn-hint-ca = PEM; with verify-ca or verify-full
conn-hint-cert = PEM, or .p12 (MySQL: .p12)
conn-hint-key = PEM, mode 600, no passphrase
conn-hint-connect-timeout = seconds, 10 when empty
conn-hint-seconds = seconds
conn-hint-schemas = e.g. app*, audit; all when empty

## Why the form cannot be saved
conn-seconds = { $field } must be a whole number of seconds
conn-ssh-port-range = SSH port must be between 1 and 65535
conn-ssh-needs-host = SSH port and user need an SSH host

## The database system
conn-system = System: { $system }
conn-system-import = Import database system…
conn-system-export = Export definition…
conn-system-share = Share…
conn-imported = Imported { $name }
conn-exported = Exported { $name } to { $path }
conn-removed-system = Removed { $name }
conn-shared = Opened the issue form in the browser; the definition is also on the clipboard.
conn-shared-cut = Opened the issue form; the definition is on the clipboard — attach it as a file.
conn-category-relational = Relational
conn-category-distributed = Distributed SQL
conn-category-cloud = Cloud
conn-category-analytics = Analytics
conn-category-time-series = Time series
conn-category-embedded = Embedded
conn-category-other = Other
conn-category-document = Document
conn-category-key-value = Key-value
conn-category-wide-column = Wide column
conn-badge-beta = Beta
conn-badge-user = User
conn-badge-imported = Imported
conn-level-tested = Tested with { $system }
conn-level-reference-server = { $system } (local reference server)
conn-level-supported = Supported
conn-level-beta = Beta: Ferris IDEA has not tested this system against a server
conn-level-user = Your own definition; Ferris IDEA has not tested it
conn-level-imported = Imported definition; Ferris IDEA has not tested it
conn-level-note = { $level }. { $note }

## Under the fields
conn-url = URL: { $url }
conn-driver = Driver: { $driver }
conn-color = Colour: { $color }
conn-color-none = none
conn-color-red = red
conn-color-orange = orange
conn-color-yellow = yellow
conn-color-green = green
conn-color-blue = blue
conn-color-violet = violet
conn-color-gray = gray
conn-ssl = SSL: { $mode }
conn-no-tunnel = SSH tunnels and certificate files are available for PostgreSQL, MySQL and MariaDB.
conn-no-tunnel-sqlserver = SQL Server takes a CA file; SSH tunnels and client certificates are available for PostgreSQL, MySQL and MariaDB.
conn-auto-commit = Auto-commit in consoles and editors
conn-choose-file = Choose

## A pasted URL
conn-url-taken = Fields taken from the URL
conn-url-taken-kept = Fields taken from the URL, which also says: { $kept }
conn-url-kept = Kept from the saved URL: { $kept }
conn-url-other-system = invalid connection URL: a saved connection keeps its database system; add a new one
conn-url-says-more = invalid connection URL: it says more than the fields show ({ $kept }); add a new connection for it

## Test, create, save
conn-test = Test Connection
conn-test-result = Test result
conn-test-outdated = Outdated — the fields changed since the test: { $result }
conn-connecting = Connecting…
conn-test-connected = Connected to { $name }
conn-test-server = Server: { $server }
conn-test-round-trip = Round trip: { $time }
conn-test-tls-yes = TLS: yes
conn-test-tls-no = TLS: no
conn-test-file = File: { $file }
conn-test-tunnel = SSH tunnel: { $host } (local end 127.0.0.1)
conn-create-file = Create File
conn-creating-file = Creating the file…
conn-created-file = Created { $path }
conn-report = Report a problem with this database…
conn-saving = Saving…
conn-saved = Connection `{ $name }` saved
conn-removed = Connection `{ $name }` removed
conn-from-idea-file = From the project's .idea: check the fields, then Save
conn-from-idea-server = From the project's .idea: check the fields, add the user, then Save
conn-from-file = { $file } is a { $system } database. Save adds it to the Database window; nothing connects to it before.

## Through a plugin, and what needs a selected connection
conn-no-plugins = No plugins folder
conn-plugin-refused = Not connected: plugin “{ $name }” was not allowed to connect.
conn-plugin-connected = Connected through the plugin
conn-plugin-failed = The plugin could not connect
conn-select-first = Select a connection in the Database tool window first
conn-unknown-system = Unknown database system `{ $system }`
conn-first = No connection yet: add the database here
conn-first-then-run = No connection yet: add the database here, then run the statement again
