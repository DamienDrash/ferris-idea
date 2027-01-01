### Das Werkzeugfenster Datenbank (SPEC-0089).
### needs native review

database-panel = Datenbank
database-from-idea = Aus .idea des Projekts, noch nicht hinzugefügt
database-add = Hinzufügen…

database-new = Neue Datenquelle…
database-edit = Bearbeiten
database-refresh = Aktualisieren
database-show-ddl = DDL anzeigen
database-console = SQL-Konsole
database-table-data = Tabellendaten
database-doc = Schnelldokumentation
database-filter = Schemas filtern
database-collapse-all = Alle einklappen
database-collapse = Einklappen
database-expand = Ausklappen

database-rename-index = Index { $name } von { $table } umbenennen
database-rename-routine = Routine { $name } umbenennen
database-rename-sequence = Sequenz { $name } umbenennen
database-rename-constraint = { $kind } { $name } von { $table } umbenennen
database-rename-foreign-key = Fremdschlüssel { $name } von { $table } umbenennen
database-rename-column = Spalte { $table }.{ $column } umbenennen
database-rename-table = Tabelle { $table } umbenennen
database-rename-view = Sicht { $table } umbenennen
database-change-type = Typ der Spalte { $table }.{ $column } ändern
database-change-type-in = Spaltentyp in { $table } ändern
database-change-type-first = Wählen Sie eine Spalte einer geladenen Tabelle, um ihren Typ zu ändern
database-rename-first = Umbenennen gilt für Tabelle, Sicht, Spalte, Index, Sequenz oder benannten Fremdschlüssel einer geladenen Verbindung

database-doc-none = Keine Dokumentation: Wählen Sie eine Verbindung, Tabelle, Sicht oder Spalte
database-doc-connection = Verbindung { $name }
database-doc-tunnel = SSH-Tunnel über { $host }
database-doc-manual = Konsolen und Editoren starten im Modus Manuell
database-doc-timeout = Anweisungen enden nach { $seconds } s
database-doc-startup = Führt nach dem Verbinden ein Startskript aus
database-doc-schemas = Schemas: { $schemas }

database-loading = Wird geladen…
database-loading-keychain = Wird geladen… (fragt das System nach dem Schlüsselbund, erlauben Sie den Zugriff)
database-loading-more = Weitere werden geladen…
database-no-tables = Keine Tabellen
database-empty = Leer
database-unread = Konnte nicht gelesen werden: { $error }
database-unread-more = Weitere konnten nicht gelesen werden, ein Klick oder Enter versucht es erneut: { $error }
database-unread-schema = Schema konnte nicht gelesen werden: { $error }
database-retry = Erneut versuchen
database-sequences = Sequenzen
database-schema = Schema
database-tls-no = TLS: nein
database-unreadable = nicht lesbar: { $reason }
database-index-where = wo { $condition }
database-primary-key = Primärschlüssel
database-foreign-key = Fremdschlüssel
database-not-null = not null
database-generated = generiert ({ $kind })

database-ddl-reading = Definition von `{ $name }` wird gelesen…
database-ddl-none = { $connection } hat kein Objekt `{ $name }` ({ $kind })
database-ddl-no-table = { $connection } hat keine Tabelle oder Sicht `{ $name }`
database-ddl-no-folder = Kein Cache-Ordner für die DDL
database-ddl-stated = DDL von `{ $name }`: wie die Datenbank sie angibt, schreibgeschützt
database-ddl-generated = DDL von `{ $name }`: aus dem Schema erzeugt, schreibgeschützt
database-tables = Tabellen
database-views = Sichten
database-view = Sicht
database-columns = Spalten
database-keys = Schlüssel
database-indexes = Indexe
database-unique = eindeutig
database-functions = Funktionen
database-procedures = Prozeduren
database-triggers = Trigger
database-types = Typen
database-aggregates = Aggregate
