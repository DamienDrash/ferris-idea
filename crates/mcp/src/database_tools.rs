//! The database tools of the MCP server: connections, connectors, NoSQL stores, plugin network grants,
//! SQL runs, schemas, table data, DDL, refactorings and diagrams. Moved out of `lib.rs` without a
//! change (ROADMAP M8.8); the rows of their effects and groups stay in the shared tables.

use crate::*;

/// SQL dialect accepted by `split_sql_statements`.
#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DialectArg {
    /// PostgreSQL
    Postgresql,
    /// MySQL
    Mysql,
    /// MariaDB
    Mariadb,
    /// Microsoft SQL Server (T-SQL, `GO` batches)
    Sqlserver,
    /// Oracle (PL/SQL blocks end at a `/` line, `q'[…]'` literals)
    Oracle,
    /// SQLite
    Sqlite,
    /// DuckDB (PostgreSQL-like lexis, dollar quotes)
    Duckdb,
}

/// Arguments of `database_problem_report`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProblemReportArgs {
    /// Connection id or name from `list_connections`; its system is reported.
    #[serde(default)]
    pub connection: Option<String>,
    /// Database system id from `list_connectors`, beside or instead of `connection`.
    #[serde(default)]
    pub system: Option<String>,
    /// Failing step: connect, test-query, list-schemas, introspect, run-statement, explain, edit, other.
    #[serde(default)]
    pub step: Option<String>,
    /// The error message as shown.
    pub error: String,
    /// The server's version text, if known.
    #[serde(default)]
    pub server_version: Option<String>,
    /// The failing statement; included when given.
    #[serde(default)]
    pub statement: Option<String>,
    /// Keep host, port and database names (default false).
    #[serde(default)]
    pub include_hosts: Option<bool>,
}

/// Arguments of `import_connector`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ImportConnectorArgs {
    /// The definition text (TOML).
    #[serde(default)]
    pub text: Option<String>,
    /// A `.idcconnector` or `.toml` file, absolute or workspace-relative.
    #[serde(default)]
    pub path: Option<String>,
    /// An `https://` address, fetched once (10 s, 64 KiB, 3 redirects).
    #[serde(default)]
    pub url: Option<String>,
    /// Replace a user or imported system with the same id.
    #[serde(default)]
    pub replace: Option<bool>,
    /// Dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments naming one database system.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ConnectorIdArgs {
    /// System id from `list_connectors`.
    pub id: String,
}

/// Arguments of `export_connection`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExportConnectionArgs {
    /// Connection id or name from `list_connections`.
    pub connection: String,
    /// Keep the user name (default false).
    #[serde(default)]
    pub include_user: Option<bool>,
}

/// Arguments of `split_sql_statements`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SplitSqlArgs {
    /// SQL script text.
    pub sql: String,
    /// Dialect whose lexical rules apply.
    pub dialect: DialectArg,
}

/// Arguments of `grant_plugin_network`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GrantPluginNetworkArgs {
    /// Connection name or id from `list_connections` whose system is a plugin connector.
    pub connection: String,
}

/// Arguments of `revoke_plugin_network`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RevokePluginNetworkArgs {
    /// Plugin file stem (the connector's `plugin` from `list_connectors`).
    pub plugin: String,
    /// Only grants for this host.
    #[serde(default)]
    pub host: Option<String>,
    /// Only grants for this port.
    #[serde(default)]
    pub port: Option<u16>,
    /// Only grants of this holder: `user` or `agent`.
    #[serde(default)]
    pub holder: Option<String>,
}

/// Arguments of `plugin_network`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PluginNetworkArgs {
    /// Only this plugin (file stem).
    #[serde(default)]
    pub plugin: Option<String>,
}

/// Arguments of `save_store` (`SPEC-0310` behaviour 8).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SaveStoreArgs {
    /// Id of the store to change; a new store when omitted.
    #[serde(default)]
    pub id: Option<String>,
    /// Display name.
    pub name: String,
    /// `mongodb://`, `mongodb+srv://`, `redis://` or `rediss://` URL without password.
    pub url: String,
    /// Refuse every command that is not a read.
    #[serde(default)]
    pub read_only: Option<bool>,
    /// Dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments of `browse_store`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BrowseStoreArgs {
    /// Store id or name from `list_stores`.
    pub store: String,
    /// Tree path: `[]` databases; MongoDB `[db]` collections, `[db, coll]` groups,
    /// `[db, coll, "indexes"|"fields"]`; Redis `[db]` keys and groups, `[db, "prefix:"]`.
    #[serde(default)]
    pub path: Vec<String>,
    /// Redis: `SCAN` cursor of the next page (from a previous answer); 0 starts.
    #[serde(default)]
    pub cursor: Option<u64>,
}

/// Arguments of `run_store_command`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunStoreCommandArgs {
    /// Store id or name from `list_stores`.
    pub store: String,
    /// MongoDB: one console command such as `db.items.find({price: {$gt: 5}}).limit(10)`
    /// (SPEC-0311 subset, no JavaScript); Redis: commands, one per line, quoted as in redis-cli.
    pub command: String,
    /// MongoDB: database for the command (default the URL's).
    #[serde(default)]
    pub database: Option<String>,
    /// MongoDB: page of a find/aggregate result (0-based).
    #[serde(default)]
    pub page: Option<usize>,
    /// MongoDB: documents per page (default 50, at most 1000).
    #[serde(default)]
    pub page_size: Option<usize>,
    /// Confirms deleteMany/updateMany with an empty filter, drop(), FLUSHDB and FLUSHALL (a first
    /// call without it reports what is affected).
    #[serde(default)]
    pub confirm: Option<bool>,
    /// Really send a command that changes the store; without it, it returns its class and the
    /// permission it needs. Reads run at once (`SPEC-0012` v3 behaviour 14).
    #[serde(default)]
    pub apply: Option<bool>,
}

/// Arguments of `export_store_result`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExportStoreArgs {
    /// Store id or name.
    pub store: String,
    /// MongoDB: a find or aggregate command (every page is exported). Redis: key names, one per
    /// line.
    pub command: String,
    /// MongoDB: database for the command.
    #[serde(default)]
    pub database: Option<String>,
    /// `json`, `jsonl` or `csv`.
    pub format: String,
    /// Workspace-relative file to write.
    pub path: String,
    /// Replace an existing file.
    #[serde(default)]
    pub overwrite: Option<bool>,
}

/// Arguments of `save_connection`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SaveConnectionArgs {
    /// Id of the connection to change; a new connection when omitted.
    #[serde(default)]
    pub id: Option<String>,
    /// A handle of Ferris IDEA's vault (`vlt_…`, `SPEC-0353` behaviour 14) whose entry allows
    /// `database` and this host and port: becomes the password after the person's approval. Not for
    /// file databases.
    #[serde(default)]
    pub vault: Option<String>,
    /// Display name, unique in the workspace.
    pub name: String,
    /// `postgresql`, `mysql`, `mariadb`, `sqlserver`, `oracle`, `sqlite`, `duckdb`, or the id of a
    /// database system from `list_connectors` (e.g. `tidb`), for its family.
    pub dialect: String,
    /// Database system from `list_connectors` on top of the dialect (optional).
    #[serde(default)]
    pub system: Option<String>,
    /// Server host (not for SQLite; default `localhost`).
    #[serde(default)]
    pub host: Option<String>,
    /// Server port; the dialect's default when omitted.
    #[serde(default)]
    pub port: Option<u16>,
    /// Database name.
    #[serde(default)]
    pub database: Option<String>,
    /// User name.
    #[serde(default)]
    pub user: Option<String>,
    /// Database file, workspace-relative or absolute (SQLite and DuckDB; it must exist, or pass
    /// create_file).
    #[serde(default)]
    pub path: Option<String>,
    /// `disable`, `prefer`, `require`, `verify-ca` or `verify-full` (default for a new connection:
    /// `verify-full`, SPEC-0016 v2).
    #[serde(default)]
    pub ssl: Option<String>,
    /// Refuse statements that change data or schema.
    #[serde(default)]
    pub read_only: Option<bool>,
    /// SSH tunnel host (alias from ~/.ssh/config or name); empty removes it. Uses keys and the SSH
    /// agent, never a password (SPEC-0108 v4).
    #[serde(default)]
    pub ssh_host: Option<String>,
    /// SSH port, when not the config's.
    #[serde(default)]
    pub ssh_port: Option<u16>,
    /// SSH user, when not the config's.
    #[serde(default)]
    pub ssh_user: Option<String>,
    /// PEM file of the authorities to trust (needs verify-ca or verify-full); empty removes it.
    #[serde(default)]
    pub ca_file: Option<String>,
    /// Client certificate: PEM with key_file, or a .p12 bundle (MySQL/MariaDB: .p12 only).
    #[serde(default)]
    pub cert_file: Option<String>,
    /// PEM file of the client key (mode 600, no passphrase).
    #[serde(default)]
    pub key_file: Option<String>,
    /// Consoles and data editors start in automatic commit mode (default true).
    #[serde(default)]
    pub auto_commit: Option<bool>,
    /// SQL run after every connect; empty removes it.
    #[serde(default)]
    pub startup_script: Option<String>,
    /// Seconds allowed for connecting (1–86400; 0 removes the setting).
    #[serde(default)]
    pub connect_timeout_secs: Option<u32>,
    /// Seconds before the server ends a statement (1–86400; 0 removes it).
    #[serde(default)]
    pub query_timeout_secs: Option<u32>,
    /// Seconds between TCP keep-alive probes (1–86400; 0 removes the setting).
    #[serde(default)]
    pub keep_alive_secs: Option<u32>,
    /// Schema patterns shown besides the current one (`*` matches anything); empty shows all.
    #[serde(default)]
    pub schemas: Option<Vec<String>>,
    /// Colour: red, orange, yellow, green, blue, violet, gray; empty removes it.
    #[serde(default)]
    pub color: Option<String>,
    /// A note shown in the tree's tooltip; empty removes it.
    #[serde(default)]
    pub comment: Option<String>,
    /// Dry run (default true).
    #[serde(default)]
    pub dry_run: Option<bool>,
    /// SQLite and DuckDB: create the empty file first. Only with dry_run false and the write
    /// permission, inside the workspace (no `..`, no link out), never over a file, in an existing
    /// folder (SPEC-0108 v13 behaviour 23).
    #[serde(default)]
    pub create_file: Option<bool>,
}

impl SaveConnectionArgs {
    /// The tunnel, TLS files, options, colour and comment of the arguments over `base`
    /// (SPEC-0108 v4 behaviour 7).
    fn extras(
        &self,
        base: Option<&ferris_idea_database::ConnectionProfile>,
    ) -> Result<ferris_idea_database::ConnectionExtras, String> {
        use ferris_idea_database::{ConnectionColor, ConnectionExtras, SshTunnel};
        let mut e = base.map_or_else(ConnectionExtras::default, |b| {
            ferris_idea_database::ConnectionForm::from_profile(b).extras
        });
        let path = |s: &str| (!s.trim().is_empty()).then(|| std::path::PathBuf::from(s.trim()));
        if let Some(h) = &self.ssh_host {
            e.ssh = (!h.trim().is_empty()).then(|| SshTunnel {
                host: h.trim().to_owned(),
                port: None,
                user: None,
            });
        }
        if let Some(ssh) = &mut e.ssh {
            if self.ssh_port.is_some() {
                ssh.port = self.ssh_port;
            }
            if let Some(u) = &self.ssh_user {
                ssh.user = (!u.trim().is_empty()).then(|| u.trim().to_owned());
            }
        }
        if let Some(f) = &self.ca_file {
            e.tls.ca_file = path(f);
        }
        if let Some(f) = &self.cert_file {
            e.tls.cert_file = path(f);
        }
        if let Some(f) = &self.key_file {
            e.tls.key_file = path(f);
        }
        let o = &mut e.options;
        if let Some(a) = self.auto_commit {
            o.auto_commit = a;
        }
        if let Some(s) = &self.startup_script {
            o.startup_script = (!s.trim().is_empty()).then(|| s.clone());
        }
        let secs = |v: u32| (v != 0).then_some(v);
        if let Some(v) = self.connect_timeout_secs {
            o.connect_timeout_secs = secs(v);
        }
        if let Some(v) = self.query_timeout_secs {
            o.query_timeout_secs = secs(v);
        }
        if let Some(v) = self.keep_alive_secs {
            o.keep_alive_secs = secs(v);
        }
        if let Some(s) = &self.schemas {
            o.schemas = s.clone();
        }
        if let Some(c) = &self.color {
            e.color = if c.trim().is_empty() {
                None
            } else {
                Some(ConnectionColor::parse(c).ok_or_else(|| {
                    format!("unknown colour `{c}` (red, orange, yellow, green, blue, violet, gray)")
                })?)
            };
        }
        if let Some(c) = &self.comment {
            e.comment = c.trim().to_owned();
        }
        Ok(e)
    }
}

/// Arguments of `remove_connection` and `test_connection`: the connection by the name every other
/// database tool uses, or by the older `id` (`SPEC-0108` v11 behaviour 21).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ConnectionIdArgs {
    /// Connection id from `list_connections`.
    pub connection: Option<String>,
    /// The same, by its older name.
    pub id: Option<String>,
}

impl ConnectionIdArgs {
    /// The connection named, by either field; neither, or two different ones, is an error.
    fn connection(&self) -> Result<String, McpError> {
        match (self.connection.as_deref(), self.id.as_deref()) {
            (Some(a), Some(b)) if a != b => Err(McpError::invalid_params(
                format!("`connection` ({a}) and `id` ({b}) name different connections"),
                None,
            )),
            (Some(a), _) | (None, Some(a)) => Ok(a.to_owned()),
            (None, None) => Err(McpError::invalid_params(
                "name the connection as `connection` (or `id`): an id from list_connections",
                None,
            )),
        }
    }
}

/// Arguments of `list_tables`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListTablesArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Schema from `list_schemas` (default: the current schema).
    #[serde(default)]
    pub schema: Option<String>,
}

/// Arguments of `schema_objects`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SchemaObjectsArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Schema from `list_schemas` (default: the current schema).
    #[serde(default)]
    pub schema: Option<String>,
    /// Only objects of this kind, one of the `kinds` the answer names (e.g. `function`).
    #[serde(default)]
    pub kind: Option<String>,
}

/// Arguments of `object_definition`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ObjectDefinitionArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Schema from `list_schemas` (default: the current schema).
    #[serde(default)]
    pub schema: Option<String>,
    /// The object's kind as `schema_objects` gives it: `function`, `procedure`, `aggregate`,
    /// `trigger` or `type`.
    pub kind: String,
    /// The object's name.
    pub name: String,
    /// A trigger's table, when triggers of several tables share the name.
    #[serde(default)]
    pub table: Option<String>,
    /// A PostgreSQL routine's arguments as `schema_objects` gives them, e.g. `(amount numeric)`,
    /// when the name is overloaded.
    #[serde(default)]
    pub detail: Option<String>,
}

/// Arguments of `list_schemas` and `sql_console`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ConnectionArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
}

/// Arguments of `sql_file_data_source`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SqlFileDataSourceArgs {
    /// `.sql` file, relative to the workspace.
    pub path: String,
    /// Connection name to bind the file to; omitted: only report the binding; empty: remove it.
    #[serde(default)]
    pub connection: Option<String>,
}

/// Arguments of `describe_table`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DescribeTableArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table or view name.
    pub table: String,
    /// Schema from `list_schemas` (default: the current one).
    #[serde(default)]
    pub schema: Option<String>,
}

/// Arguments of `object_doc`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ObjectDocArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table or view name.
    pub table: String,
    /// One of its columns, for the column's documentation.
    #[serde(default)]
    pub column: Option<String>,
}

/// Arguments of `sql_history`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SqlHistoryArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Only statements containing this text (case-insensitive).
    #[serde(default)]
    pub query: Option<String>,
    /// At most this many entries, newest first (default 50).
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Arguments of `complete_sql`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CompleteSqlArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// SQL text being edited.
    pub sql: String,
    /// Cursor position as byte offset into `sql`.
    pub cursor: usize,
}

/// Arguments of `inspect_sql`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct InspectSqlArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// SQL script to inspect.
    pub sql: String,
}

/// Arguments of `edit_table_data`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditTableDataArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table name.
    pub table: String,
    /// Changes in order.
    pub changes: Vec<ChangeArg>,
    /// Apply the changes in one transaction (default: only return the SQL).
    pub apply: Option<bool>,
}

/// One change of `edit_table_data`. Values are strings, numbers, booleans or null.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ChangeArg {
    /// Change cells of one row.
    Update {
        /// The row as loaded: key columns and the old values of the changed columns.
        row: BTreeMap<String, serde_json::Value>,
        /// New values by column.
        set: BTreeMap<String, serde_json::Value>,
    },
    /// Add a row; columns left out get their defaults.
    Insert {
        /// Values by column.
        values: BTreeMap<String, serde_json::Value>,
    },
    /// Delete one row.
    Delete {
        /// The row as loaded: key columns and any values to check before deleting.
        row: BTreeMap<String, serde_json::Value>,
    },
}

/// Arguments of `generate_ddl`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GenerateDdlArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Tables to include (default: all tables).
    pub tables: Option<Vec<String>>,
}

/// Arguments of `compare_schemas`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CompareSchemasArgs {
    /// Connection whose schema is the desired state.
    pub source: String,
    /// Connection to change; may be `source` with another `target_schema`.
    pub target: String,
    /// Schema of `source` to compare (default: its current schema). PostgreSQL, DuckDB, MySQL and
    /// MariaDB only.
    pub source_schema: Option<String>,
    /// Schema of `target` to change (default: its current schema); `script` then starts by making it
    /// current. PostgreSQL, DuckDB, MySQL and MariaDB only.
    pub target_schema: Option<String>,
    /// Put destructive statements (dropping, converting types) into `script` too (default false:
    /// listed only).
    pub include_destructive: Option<bool>,
    /// One table or view of the source to compare alone (SPEC-0110 v12 behaviour 18); give
    /// `target_object` with it.
    pub source_object: Option<String>,
    /// The table or view of the target it is compared with; the statements change it in place.
    pub target_object: Option<String>,
}

/// Arguments of `rename_sql_object`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RenameSqlObjectArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table or view to rename, or whose column to rename (not needed for `index` or `routine`).
    #[serde(default)]
    pub table: String,
    /// Column to rename (default: rename the table).
    pub column: Option<String>,
    /// Index to rename instead (SPEC-0164).
    pub index: Option<String>,
    /// Function or procedure to rename instead (SPEC-0164).
    pub routine: Option<String>,
    /// Sequence to rename instead (SPEC-0164 v3).
    pub sequence: Option<String>,
    /// Named constraint of `table` to rename instead (SPEC-0164 v3).
    pub constraint: Option<String>,
    /// New name.
    pub new_name: String,
    /// SQL text to rewrite (default: all `.sql` files of the workspace).
    pub sql: Option<String>,
    /// Run the ALTER TABLE, then write the `.sql` files (default false; needs the `modify-schema`
    /// permission; not with `sql`).
    pub apply: Option<bool>,
    /// With `apply`: also change files of another dialect (default false; SPEC-0019 v2).
    pub include_other_dialects: Option<bool>,
    /// With `apply`: also rename the offered constraints and indexes whose names embed the old
    /// name (default true; SPEC-0019 v2).
    pub rename_derived: Option<bool>,
    /// With `apply`: indexes into the preview's `outside_project` to change too (none by default);
    /// a file of another dialect also needs `include_other_dialects` (SPEC-0019 v4 behaviour 12).
    /// They are `.sql` files of a virtual environment, build output, excluded or ignored files.
    pub include_outside: Option<Vec<usize>>,
}

/// Arguments of `change_column_type`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ChangeColumnTypeArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table of the column.
    pub table: String,
    /// The column.
    pub column: String,
    /// New type, e.g. `bigint` or `varchar(200)`.
    pub new_type: String,
    /// Run the statement (default false; needs the `modify-schema` permission).
    pub apply: Option<bool>,
}

/// Arguments of `sql_refactorings_at`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SqlRefactoringsAtArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// SQL text.
    pub sql: String,
    /// 0-based line of the caret.
    pub line: usize,
    /// 0-based column (in characters) of the caret.
    pub column: usize,
}

/// Arguments of `explain_sql`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExplainSqlArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Exactly one statement.
    pub sql: String,
    /// Run the statement and measure it (default false). Data changes are rolled back.
    pub analyze: Option<bool>,
}

/// Arguments of `export_data`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExportDataArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// One reading statement, e.g. `select * from item`.
    pub sql: String,
    /// `csv`, `tsv`, `psv`, `json`, `markdown`, `html`, `xml`, `sql-insert`, `sql-update` or
    /// `where-clause`.
    pub format: String,
    /// Table name for `sql-insert` and `sql-update`.
    pub table: Option<String>,
    /// Key columns for `sql-update` (default: the first column).
    pub key: Option<Vec<String>>,
    /// Write column names first (default true; csv, tsv, psv, markdown, html).
    pub header: Option<bool>,
}

/// Arguments of `read_table_data`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReadTableDataArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table or view of the connection's current schema.
    pub table: String,
    /// Body of the WHERE clause, e.g. `qty > 5`.
    pub r#where: Option<String>,
    /// Body of the ORDER BY clause, e.g. `name desc` (default: the table's key).
    pub order_by: Option<String>,
    /// 0-based page of 500 rows (default 0).
    pub page: Option<usize>,
}

/// Arguments of `copy_table`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CopyTableArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Table to copy, in the connection's current schema.
    pub table: String,
    /// Target schema (default: the same schema).
    pub target_schema: Option<String>,
    /// Target table (default `<table>_copy` in the same schema, else its name).
    pub target_table: Option<String>,
    /// Keep the primary key (default true).
    pub primary_key: Option<bool>,
    /// Keep unique constraints (default true).
    pub unique: Option<bool>,
    /// Keep NOT NULL (default true).
    pub not_null: Option<bool>,
    /// Keep defaults (default true).
    pub defaults: Option<bool>,
    /// Keep CHECK constraints (default true).
    pub checks: Option<bool>,
    /// Add foreign keys to the same referenced tables (default false).
    pub foreign_keys: Option<bool>,
    /// Copy the rows (default true).
    pub rows: Option<bool>,
    /// Run the copy (default false: only return the statements).
    pub apply: Option<bool>,
}

/// Arguments of `er_diagram`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ErDiagramArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// Tables to start from (default: all tables).
    pub tables: Option<Vec<String>>,
    /// Also include tables up to this many foreign keys away (default 0).
    pub depth: Option<usize>,
    /// `mermaid` (default), `plantuml`, `dot`, `svg`, `png`, `graphml` (yEd), `drawio` (draw.io),
    /// `layout` or `json`.
    pub format: Option<String>,
    /// Leave views out (default false: views and what they use are included).
    pub without_views: Option<bool>,
    /// `png`: scale factor 1–4 (default 2).
    pub scale: Option<f32>,
    /// `png`: workspace-relative file to write (required for `png`).
    pub path: Option<String>,
    /// `layout`, `svg`, `png`, `graphml`, `drawio`: table → [x, y] to move boxes to, as dragging
    /// does in the window.
    pub positions: Option<std::collections::BTreeMap<String, [f32; 2]>>,
    /// `layout`: width and height of the visible area, for the fit zoom.
    pub viewport: Option<[f32; 2]>,
}

#[tool_router(router = database_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Split an SQL script into statements with byte ranges, using the lexical rules of the dialect."
    )]
    pub(crate) async fn split_sql_statements(
        &self,
        Parameters(args): Parameters<SplitSqlArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = match args.dialect {
            DialectArg::Postgresql => Dialect::PostgreSql,
            DialectArg::Mysql => Dialect::MySql,
            DialectArg::Mariadb => Dialect::MariaDb,
            DialectArg::Sqlserver => Dialect::SqlServer,
            DialectArg::Oracle => Dialect::Oracle,
            DialectArg::Sqlite => Dialect::Sqlite,
            DialectArg::Duckdb => Dialect::DuckDb,
        };
        let out: Vec<StatementOut> = split_statements(&args.sql, dialect)
            .into_iter()
            .map(|s| StatementOut {
                start: s.range.start,
                end: s.range.end,
                text: s.text,
            })
            .collect();
        json_result(out)
    }

    #[tool(
        description = "Add or change a workspace database connection as the connection dialog does: server or SQLite/DuckDB file, user, SSL (new default verify-full; a weaker mode returns `ssl_warning` saying what is not checked — tell the user), read-only, SSH tunnel (strict host keys, local end on 127.0.0.1), TLS files and options; omitted fields of a changed connection are kept. New connections get read-only agent permissions. Passwords are never taken here: the user types them in the dialog, or `vault` names a vault handle the person approves in the window. Dry run unless `dry_run` false. `create_file` creates an empty database file in the workspace, never over an existing one."
    )]
    pub(crate) async fn save_connection(
        &self,
        Parameters(args): Parameters<SaveConnectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_database::{ConnectionForm, Dialect, SslMode, SslWarning};
        let invalid = |m: String| McpError::invalid_params(m, None);
        let catalogue = ferris_idea_database::catalogue();
        let family: Option<Dialect> = serde_json::from_value(serde_json::json!(args.dialect)).ok();
        let system_id = args
            .system
            .clone()
            .or_else(|| family.is_none().then(|| args.dialect.clone()));
        let connector = match &system_id {
            Some(id) => Some(catalogue.get(id).ok_or_else(|| {
                invalid(format!(
                    "unknown dialect or database system `{id}` (postgresql, mysql, mariadb, sqlserver, oracle, sqlite, or an id from list_connectors)"
                ))
            })?),
            None => None,
        };
        let dialect = match (family, connector) {
            (_, Some(c)) => {
                let d = c.family.dialect().ok_or_else(|| {
                    invalid(if c.is_store() {
                        format!(
                            "{} is a non-relational store; add it with save_store",
                            c.name
                        )
                    } else {
                        format!(
                            "{}: {}",
                            c.name,
                            c.shown_note()
                                .unwrap_or_else(|| "not connectable yet".into())
                        )
                    })
                })?;
                if family.is_some_and(|f| f != d) {
                    return Err(invalid(format!(
                        "{} belongs to the {} family",
                        c.name,
                        c.family.name()
                    )));
                }
                d
            }
            (Some(d), None) => d,
            (None, None) => unreachable!("a missing family names a system"),
        };
        let system = connector
            .filter(|c| !c.is_family_system())
            .map(|c| c.id.clone());
        let root = self.workspace.root();
        let profiles =
            load_profiles(root).map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let base = args
            .id
            .as_deref()
            .and_then(|id| profiles.iter().find(|p| p.id == id));
        let ssl: SslMode = match &args.ssl {
            Some(s) => serde_json::from_value(serde_json::json!(s)).map_err(|_| {
                invalid(format!(
                    "unknown SSL mode `{s}` (disable, prefer, require, verify-ca, verify-full)"
                ))
            })?,
            // An edited connection keeps its mode; a new one checks certificates (IMP-0370).
            None => base.map(|b| b.ssl).unwrap_or_else(|| {
                connector
                    .and_then(|c| c.connection.ssl)
                    .unwrap_or(if dialect.file_based() {
                        SslMode::default()
                    } else {
                        SslMode::SECURE_DEFAULT
                    })
            }),
        };
        let extras = args.extras(base).map_err(invalid)?;
        let blank = ConnectionForm::new(dialect);
        let form = ConnectionForm {
            name: args.name,
            dialect,
            system,
            host: args.host.unwrap_or(blank.host),
            port: args.port.map(|p| p.to_string()).unwrap_or_default(),
            database: args.database.unwrap_or_default(),
            user: args.user.unwrap_or_default(),
            path: args.path.unwrap_or_default(),
            ssl,
            read_only: args.read_only.unwrap_or(false),
            extras,
        };
        if args.id.is_some() && base.is_none() {
            return Err(invalid(format!(
                "no connection `{}`",
                args.id.unwrap_or_default()
            )));
        }
        let id = args
            .id
            .clone()
            .unwrap_or_else(|| ferris_idea_database::unique_id(&form.name, &profiles));
        let profile = form
            .to_profile(&id, base, base.and_then(|b| b.secret.clone()))
            .map_err(|e| invalid(e.to_string()))?;
        ferris_idea_database::upsert(&profiles, profile.clone())
            .map_err(|e| invalid(e.to_string()))?;
        // A vault entry is checked against this connection before anything is written
        // (`SPEC-0353` behaviour 14).
        let vault_ref = match &args.vault {
            Some(handle) => Some(self.vault_binding(handle, &profile)?),
            None => None,
        };
        let dry_run = args.dry_run.unwrap_or(true);
        let create_file = args.create_file.unwrap_or(false);
        if create_file && !dialect.file_based() {
            return Err(invalid(format!(
                "create_file is for SQLite and DuckDB; {} keeps its databases on a server",
                dialect.label()
            )));
        }
        let mut created = None;
        if !dry_run {
            self.require(ferris_idea_core::Grant::Write).await?;
            // SPEC-0108 v13 behaviour 23: only when asked, only inside the workspace.
            if create_file {
                created = Some(
                    ferris_idea_database::create_database_file(
                        root,
                        &form,
                        ferris_idea_database::FileScope::Workspace,
                    )
                    .map_err(invalid)?,
                );
            }
            if let Err(e) = ferris_idea_database::save_connection(
                root,
                args.id.as_deref(),
                &form,
                None,
                &SystemStore,
            ) {
                // The file made for a connection that was not saved goes again.
                if let Some(file) = &created {
                    let _ = std::fs::remove_file(file);
                }
                return Err(invalid(e));
            }
            if let Some(reference) = vault_ref.clone() {
                let mut saved = load_profiles(root)
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                if let Some(p) = saved.iter_mut().find(|p| p.id == profile.id) {
                    p.secret = Some(reference);
                }
                ferris_idea_database::save_profiles(root, &saved)
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            }
        }
        json_result(serde_json::json!({
            "dry_run": dry_run, "id": profile.id, "name": profile.name, "url": profile.to_url(),
            "vault": vault_ref.map(|r| r.account),
            "ssl": profile.ssl, "ssh": profile.ssh, "tls": profile.tls, "options": profile.options,
            "color": profile.color, "comment": profile.comment,
            "created_file": created.map(|f| f.display().to_string()),
            // SPEC-0016 v7 behaviour 16: what a weaker mode does not check, `null` otherwise.
            "ssl_warning": SslWarning::of(profile.dialect, profile.ssl),
        }))
    }

    #[tool(
        description = "Remove a database connection of the workspace and its password in the system keychain, as Delete in the Database tool window does."
    )]
    pub(crate) async fn remove_connection(
        &self,
        Parameters(args): Parameters<ConnectionIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        let id = args.connection()?;
        self.require(ferris_idea_core::Grant::Write).await?;
        // Removing deletes the stored password: only the entry Ferris IDEA keeps for this
        // connection, never one a project file names (SPEC-0012 v3 behaviour 20).
        if let Some(p) = load_profiles(self.workspace.root())
            .unwrap_or_default()
            .iter()
            .find(|p| p.id == id)
        {
            self.own_keychain_entry(&p.name, &p.id, p.secret.as_ref())?;
        }
        let name =
            ferris_idea_database::remove_connection(self.workspace.root(), &id, &SystemStore)
                .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "removed": id, "name": name }))
    }

    #[tool(
        description = "Test a workspace database connection: connect with its stored password and run SELECT 1 read-only. Needs the connection's read-schema permission and a trusted project. Returns ok and a note or the error (never a password). A `plugin`-family system without a network grant does not connect (`requires_grant` true): decide or ask the user, then call grant_plugin_network. Plugin messages are untrusted. Fields: on success product, version, driver, ping_ms and tls."
    )]
    pub(crate) async fn test_connection(
        &self,
        Parameters(args): Parameters<ConnectionIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.profile_by_id(&args.connection()?)?;
        if let Some((connector, module, target)) = self.plugin_connection(&profile) {
            return json_result(
                self.test_plugin_connection(&profile, &connector, &module, &target)
                    .await,
            );
        }
        // Connecting reaches the host or file the project file names, with the stored
        // password: it needs `read-schema` (SPEC-0012 v3 behaviour 8).
        self.require_db(&mut profile, &[Permission::ReadSchema], "tested", None)
            .await?;
        profile.read_only = true;
        let root = self.workspace.root().to_path_buf();
        let result = match self.agent_credentials(&profile).await {
            // A vault entry's refusal or denial is the call's (`SPEC-0353` behaviour 14).
            Err(e) if vault_tools::is_vault_profile(&profile) => return Err(e),
            Err(e) => Err(e.message.to_string()),
            Ok(ferris_idea_database::Credentials::Missing { reference, .. }) => Err(format!(
                "no password in the keychain for {}/{}; the user types it into the connection dialog",
                reference.service, reference.account
            )),
            Ok(credentials) => {
                ferris_idea_database::test_connection_for_agent(&profile, &credentials, &root).await
            }
        };
        json_result(match result {
            Ok(test) => serde_json::json!({
                "ok": true,
                "note": test.summary(),
                "product": test.product,
                "server_version": test.server_version,
                "driver": test.driver,
                "ping_ms": test.ping_ms(),
                "tls": test.tls,
                "file": test.file.as_ref().map(|f| f.display().to_string()),
                "details": test.detail_lines(),
            }),
            Err(error) => serde_json::json!({ "ok": false, "error": error }),
        })
    }

    #[tool(
        description = "Build the text of a problem report about a database system for the user to review: Ferris IDEA version, system, status, family, the failing step and error message, with passwords, user names and (unless include_hosts) host, port, database and IP addresses replaced by placeholders. Never sends or opens anything; returns title, body and the address the user could open: ). Address: the definition's report_url, else the setting database.report_url (empty: Ferris IDEA's GitHub issue template, off: none)."
    )]
    pub(crate) async fn database_problem_report(
        &self,
        Parameters(args): Parameters<ProblemReportArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_database::report::{ReportInput, build_report, destination, issue_url};
        let invalid = |m: String| McpError::invalid_params(m, None);
        let catalogue = self.connector_catalogue();
        let profiles = load_profiles(self.workspace.root()).unwrap_or_default();
        let profile = args
            .connection
            .as_deref()
            .map(|c| {
                profiles
                    .iter()
                    .find(|p| p.id == c || p.name == c)
                    .cloned()
                    .ok_or_else(|| invalid(format!("no connection `{c}`")))
            })
            .transpose()?;
        let connector = match (&args.system, &profile) {
            (Some(id), _) => catalogue.get(id),
            (None, Some(p)) => catalogue.for_profile(p.dialect, p.system.as_deref()),
            (None, None) => return Err(invalid("give `connection` or `system`".into())),
        }
        .ok_or_else(|| invalid("unknown database system".into()))?;
        let report = build_report(&ReportInput {
            connector,
            profile: profile.as_ref(),
            server_version: args.server_version.clone(),
            step: match &args.step {
                None => Default::default(),
                Some(step) => serde_json::from_value(serde_json::json!(step)).map_err(|_| {
                    invalid(format!(
                        "unknown step `{step}` (connect, test-query, list-schemas, introspect, run-statement, explain, edit, other)"
                    ))
                })?,
            },
            error: args.error.clone(),
            statement: args.statement.clone(),
            include_hosts: args.include_hosts.unwrap_or(false),
            include_statement: args.statement.is_some(),
        });
        let setting = self
            .ide_settings_file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .map(|s| s.database.report_url)
            .unwrap_or_default();
        let url = destination(&setting, connector)
            .and_then(|t| issue_url(&t, &report).ok())
            .map(|(u, _)| u);
        json_result(serde_json::json!({ "title": report.title, "body": report.body, "url": url }))
    }

    #[tool(
        description = "Check a database system definition (SPEC-0300 format, TOML) without storing it: every problem with its key path, the parsed summary and every SQL text it would run. Give `text` or `path`."
    )]
    pub(crate) async fn validate_connector(
        &self,
        Parameters(args): Parameters<ConnectorSourceArgs>,
    ) -> Result<CallToolResult, McpError> {
        let text = connector_text(&args, self.workspace.root(), false)?;
        let review =
            ferris_idea_database::connector_share::review(&text, &self.connector_catalogue());
        json_result(review_json(&review))
    }

    #[tool(
        description = "Import a database system definition from `text`, a file `path` or an https `url` into the user's connectors folder. Dry run by default: returns the review (problems, summary, every query it would run, which system it replaces); apply with dry_run false (needs the `settings` right: the definition is kept in the user's settings folder for every project); with `url` the download needs the `http` right, also in a dry run. Built-in systems cannot be replaced; replacing a user or imported one needs replace true."
    )]
    pub(crate) async fn import_connector(
        &self,
        Parameters(args): Parameters<ImportConnectorArgs>,
    ) -> Result<CallToolResult, McpError> {
        let source = ConnectorSourceArgs {
            text: args.text.clone(),
            path: args.path.clone(),
            url: args.url.clone(),
        };
        if source.url.is_some() {
            // The download is a request to an address the agent chose, also in a dry run
            // (SPEC-0053 v8 behaviour 13).
            self.require(ferris_idea_core::Grant::Http).await?;
        }
        let text = connector_text(&source, self.workspace.root(), true)?;
        let catalogue = self.connector_catalogue();
        let review = ferris_idea_database::connector_share::review(&text, &catalogue);
        let dry_run = args.dry_run.unwrap_or(true);
        if dry_run || !review.ok() {
            let mut out = review_json(&review);
            out["dry_run"] = serde_json::json!(true);
            return json_result(out);
        }
        // The connectors folder lies in the user's settings folder and holds for every project
        // (SPEC-0053 v8 behaviour 12).
        self.require(ferris_idea_core::Grant::Settings).await?;
        let dir = self
            .connectors_dir
            .clone()
            .ok_or_else(|| McpError::internal_error("no settings folder", None))?;
        let origin = args
            .url
            .clone()
            .or_else(|| args.path.clone())
            .unwrap_or_else(|| "text from an agent".into());
        let path = ferris_idea_database::connector_share::import(
            &dir,
            &text,
            &origin,
            args.replace.unwrap_or(false),
            &catalogue,
        )
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        self.connector_catalogue();
        let mut out = review_json(&review);
        out["dry_run"] = serde_json::json!(false);
        out["stored"] = serde_json::json!(path);
        json_result(out)
    }

    #[tool(
        description = "The definition of a database system to share as a .idcconnector text in the exchange layout of ADR-0021: a file already in it unchanged; others with the [ferris-idea] envelope and without status and tested, so a shared copy never claims to be tested. Also returns the prefilled GitHub issue address for sharing it (never opened or sent here)."
    )]
    pub(crate) async fn export_connector(
        &self,
        Parameters(args): Parameters<ConnectorIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        let catalogue = self.connector_catalogue();
        let c = catalogue.get(&args.id).ok_or_else(|| {
            McpError::invalid_params(format!("no database system `{}`", args.id), None)
        })?;
        let (share_url, _) = ferris_idea_database::connector_share::share_url(c);
        json_result(serde_json::json!({
            "id": c.id, "file_name": ferris_idea_database::connector_share::export_file_name(c),
            "text": ferris_idea_database::connector_share::export(c), "share_url": share_url,
        }))
    }

    #[tool(
        description = "A workspace connection as a .idcsources file to share: no keychain reference, no agent permissions, no absolute file path, the user name only with include_user; lists what was left out. If its database system is user-added or imported, that definition comes along."
    )]
    pub(crate) async fn export_connection(
        &self,
        Parameters(args): Parameters<ExportConnectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let profiles = load_profiles(self.workspace.root())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let p = profiles
            .iter()
            .find(|p| p.id == args.connection || p.name == args.connection)
            .ok_or_else(|| {
                McpError::invalid_params(format!("no connection `{}`", args.connection), None)
            })?;
        let catalogue = self.connector_catalogue();
        let definition = p
            .system
            .as_deref()
            .and_then(|id| catalogue.get(id))
            .filter(|c| c.origin != ferris_idea_database::connector::Origin::BuiltIn)
            .map(ferris_idea_database::connector_share::export);
        let (profile, left_out) = ferris_idea_database::connector_share::export_profile(
            p,
            args.include_user.unwrap_or(false),
        );
        json_result(serde_json::json!({
            "file_name": ferris_idea_database::connector_share::export_profile_file_name(p),
            "profile": profile, "left_out": left_out, "definition": definition,
        }))
    }

    #[tool(
        description = "List every database system Ferris IDEA can connect to; plus unusable connector files with their problems. Family `plugin` systems run an unreviewed WebAssembly plugin that gets network access to the host and the credentials; they carry a `warning` and `requires_grant`: an agent needs grant_plugin_network per host before test_connection connects. Fields: id, name, family, category, status, note, URL schemes, default port and origin."
    )]
    pub(crate) async fn list_connectors(&self) -> Result<CallToolResult, McpError> {
        let catalogue = self.connector_catalogue();
        let systems: Vec<serde_json::Value> = catalogue
            .connectors
            .iter()
            .map(|c| {
                let warning = c
                    .plugin_module()
                    .map(|m| self.plugin_network_warning(c, m, None));
                serde_json::json!({
                    "id": c.id, "name": c.name, "family": c.family, "category": c.category,
                    "status": c.status, "note": c.shown_note(), "schemes": c.connection.schemes,
                    "default_port": c.connection.default_port, "origin": c.origin,
                    "tested": c.tested, "connectable": c.connectable(),
                    "plugin": c.plugin_module(), "requires_grant": warning.is_some(),
                    "warning": warning,
                })
            })
            .collect();
        json_result(serde_json::json!({ "systems": systems, "problems": catalogue.problems }))
    }

    #[tool(
        description = "Ask the user in the Ferris IDEA window to let agents connect through the WebAssembly plugin of a connection's database system. The window shows the full warning (plugin, author, host and port, status, that Ferris IDEA does not review its code). Allow once lasts for this MCP session, Always stores an agent grant for this plugin, host and port (revocable with revoke_plugin_network); a refusal or no window grants nothing. A user's own grant never covers agents. Returns granted (once or always) and the warning."
    )]
    pub(crate) async fn grant_plugin_network(
        &self,
        Parameters(args): Parameters<GrantPluginNetworkArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let profile = self
            .profile_by_id(&args.connection)
            .or_else(|_| self.profile(&args.connection))?;
        let (connector, module, target) = self.plugin_connection(&profile).ok_or_else(|| {
            invalid(format!(
                "connection `{}` does not connect through a plugin",
                args.connection
            ))
        })?;
        let dir = self
            .plugins_dir
            .clone()
            .ok_or_else(|| invalid("no plugins folder".into()))?;
        let warning = self.plugin_network_warning(&connector, &module, Some(&target));
        let text = warning["text"].as_str().unwrap_or_default().to_owned();
        let key = plugin_grant_key(&module, &target);
        let granted = match self
            .ask_user(
                &key,
                "plugin-network",
                &text,
                window::Scope::Connection(profile.name.clone()),
            )
            .await
        {
            Asked::Once => {
                let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
                session.allowed.insert(key);
                "once"
            }
            Asked::Always => {
                ferris_idea_plugins::grant_network(
                    &dir,
                    &module,
                    &target,
                    ferris_idea_plugins::Holder::Agent,
                )
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                "always"
            }
            Asked::Denied => {
                return Err(invalid(format!(
                    "denied: the user did not let agents connect through plugin `{module}` to {}; nothing was granted.",
                    target.label()
                )));
            }
            Asked::Unanswered(why) => {
                return Err(invalid(format!(
                    "not granted: {}; agents connect through a plugin only with their own grant (ADR-0023 rule 7).",
                    if why.is_empty() {
                        "nobody was asked (no Ferris IDEA window could ask)"
                    } else {
                        why
                    }
                )));
            }
        };
        json_result(serde_json::json!({ "granted": granted, "warning": warning }))
    }

    #[tool(
        description = "Revoke network grants of a connector plugin: all of its grants, or only those for host, port and holder (user or agent), and any 'allow once' of this session. Needs the `settings` right (the grants are the user's own settings); returns how many stored grants were removed."
    )]
    pub(crate) async fn revoke_plugin_network(
        &self,
        Parameters(args): Parameters<RevokePluginNetworkArgs>,
    ) -> Result<CallToolResult, McpError> {
        // The grants are the user's own settings (SPEC-0053 v8 behaviour 12).
        self.require(ferris_idea_core::Grant::Settings).await?;
        let invalid = |m: String| McpError::invalid_params(m, None);
        let dir = self
            .plugins_dir
            .clone()
            .ok_or_else(|| invalid("no plugins folder".into()))?;
        let holder = match args.holder.as_deref() {
            None => None,
            Some("user") => Some(ferris_idea_plugins::Holder::User),
            Some("agent") => Some(ferris_idea_plugins::Holder::Agent),
            Some(other) => return Err(invalid(format!("`{other}` is not user or agent"))),
        };
        let host = args
            .host
            .as_deref()
            .map(|h| ferris_idea_plugins::Target::new(h, 1).host);
        let mut removed = 0;
        for g in ferris_idea_plugins::network_grants(&dir)
            .iter()
            .filter(|g| {
                g.plugin == args.plugin
                    && host.as_deref().is_none_or(|h| h == g.host)
                    && args.port.is_none_or(|p| p == g.port)
                    && holder.is_none_or(|h| h == g.holder)
            })
        {
            removed += ferris_idea_plugins::revoke_network(
                &dir,
                &g.plugin,
                Some(&g.target()),
                Some(g.holder),
            )
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        {
            let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            let prefix = format!("plugin-network:{}@", args.plugin);
            session.allowed.retain(|k| !k.starts_with(&prefix));
        }
        json_result(serde_json::json!({ "removed": removed }))
    }

    #[tool(
        description = "Network grants of connector plugins and the local audit of their connections: grants (plugin, host, port, holder user or agent, granted) and the last 200 audit records (time, plugin, holder, target, address, outcome opened/refused/failed/closed, bytes sent and received, tls, upgrade). The audit never leaves the machine."
    )]
    pub(crate) async fn plugin_network(
        &self,
        Parameters(args): Parameters<PluginNetworkArgs>,
    ) -> Result<CallToolResult, McpError> {
        let Some(dir) = self.plugins_dir.clone() else {
            return json_result(serde_json::json!({ "grants": [], "audit": [] }));
        };
        let grants: Vec<_> = ferris_idea_plugins::network_grants(&dir)
            .into_iter()
            .filter(|g| args.plugin.as_deref().is_none_or(|p| p == g.plugin))
            .collect();
        let audit = ferris_idea_plugins::audit_records(&dir, args.plugin.as_deref(), 200);
        json_result(serde_json::json!({ "grants": grants, "audit": audit }))
    }

    #[tool(
        description = "List the workspace's non-relational stores (MongoDB, Redis; .ferris-idea/stores.toml, SPEC-0310): id, name, system, family, URL without password, read_only, whether a keychain password is set, and the agent rights as for list_connections: `ai` is what the user granted for this workspace, store and target (nothing by default), `requested` the most the project file allows, `target` what the store reaches, `usable` false in safe mode."
    )]
    pub(crate) async fn list_stores(&self) -> Result<CallToolResult, McpError> {
        let stores = ferris_idea_nosql::load_stores(self.workspace.root())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let usable = self.require_trusted().is_ok();
        let out: Vec<serde_json::Value> = stores
            .iter()
            .map(|s| {
                let limit = db_limit(&s.ai, s.read_only);
                let target = store_target(s);
                let granted = if usable {
                    self.db_granted(&s.id, &target, &limit, true)
                } else {
                    Default::default()
                };
                serde_json::json!({
                    "id": s.id, "name": s.name, "system": s.system, "family": s.system.family(),
                    "url": s.url, "summary": s.summary(), "read_only": s.read_only,
                    "has_secret": s.secret.is_some(), "ai": granted, "requested": limit,
                    "target": target, "usable": usable,
                })
            })
            .collect();
        json_result(out)
    }

    #[tool(
        description = "Add or change a non-relational store (MongoDB or Redis) from a name and a URL. URLs with a password are refused: the user types it into the connection dialog, which keeps it in the system keychain. A changed store keeps its id, rights and password. Dry run by default: only checks and returns the profile; saving needs the write right. Schemes: mongodb://, mongodb+srv://, redis://, rediss://."
    )]
    pub(crate) async fn save_store(
        &self,
        Parameters(args): Parameters<SaveStoreArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let mut profile = ferris_idea_nosql::StoreProfile::from_url(&args.name, &args.url)
            .map_err(|e| invalid(e.to_string()))?;
        profile.read_only = args.read_only.unwrap_or(false);
        profile.validate().map_err(|e| invalid(e.to_string()))?;
        let root = self.workspace.root();
        let stores = ferris_idea_nosql::load_stores(root)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        if let Some(id) = &args.id
            && !stores.iter().any(|s| &s.id == id)
        {
            return Err(invalid(format!("no store `{id}`")));
        }
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(ferris_idea_core::Grant::Write).await?;
            ferris_idea_nosql::save_store(
                root,
                profile.clone(),
                args.id.as_deref(),
                None,
                &SystemStore,
            )
            .map_err(|e| invalid(e.to_string()))?;
        }
        json_result(serde_json::json!({
            "dry_run": dry_run, "name": profile.name, "system": profile.system,
            "summary": profile.summary(), "url": profile.url,
        }))
    }

    #[tool(
        description = "Browse a MongoDB or Redis store like the Database tool window: path [] lists databases, read with SCAN pages of 500 (never KEYS): a non-zero cursor means more, pass it back. Needs the read-schema right. MongoDB: [db] collections and views with estimated counts, [db, coll] the groups indexes and fields, [db, coll, \"indexes\"] indexes, [db, coll, \"fields\"] field paths sampled from up to 100 documents with their types. Redis: [db] keys grouped by `:` and [db, \"prefix:\"] the keys under a group, with type and TTL."
    )]
    pub(crate) async fn browse_store(
        &self,
        Parameters(args): Parameters<BrowseStoreArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.store(&args.store)?;
        self.require_store(
            &mut profile,
            ferris_idea_nosql::Class::ReadSchema,
            "browsing",
            None,
        )
        .await?;
        let password = profile
            .password(&SystemStore)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let level =
            ferris_idea_nosql::browse(&profile, password, &args.path, args.cursor.unwrap_or(0))
                .await
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(level)
    }

    #[tool(
        description = "Run a console command on a MongoDB or Redis store. MongoDB: shell forms only (show, find/sort/limit, aggregate, insert/update/replace/delete, index and collection commands, db.runCommand) with relaxed Extended JSON; no JavaScript. Redis: one command per line as in redis-cli; KEYS refused on large databases (use SCAN). Each command needs the store's right (read-data, modify-data, or modify-schema for admin and unknown commands); read-only stores refuse changes; empty-filter deleteMany/updateMany, drop(), FLUSHDB and FLUSHALL need `confirm` true."
    )]
    pub(crate) async fn run_store_command(
        &self,
        Parameters(args): Parameters<RunStoreCommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.store(&args.store)?;
        let fail = |e: ferris_idea_nosql::StoreError| McpError::invalid_params(e.to_string(), None);
        // Classified and checked before anything is sent (SPEC-0310 behaviour 8).
        let mut commands: Vec<(ferris_idea_nosql::Class, String)> = Vec::new();
        match profile.system {
            ferris_idea_nosql::System::Mongodb => {
                let cmd =
                    ferris_idea_nosql::parse_command(&args.command).map_err(|e| fail(e.into()))?;
                commands.push((cmd.class(), cmd.describe()));
            }
            ferris_idea_nosql::System::Redis => {
                for (_, _, line) in
                    ferris_idea_nosql::tokenize_script(&args.command).map_err(|e| fail(e.into()))?
                {
                    let name = String::from_utf8_lossy(&line[0]).to_uppercase();
                    commands.push((ferris_idea_nosql::classify_redis(&line), name));
                }
            }
        }
        let kinds: Vec<&str> = commands
            .iter()
            .map(|(class, _)| class.permission().name())
            .collect();
        let note = serde_json::json!({ "chars": args.command.chars().count(), "kinds": kinds });
        // A command that changes something does nothing without `apply: true` (SPEC-0012 v3
        // behaviour 14).
        let changing = commands.iter().any(|(class, _)| !class.is_read());
        if changing && !args.apply.unwrap_or(false) {
            let needed: Vec<Permission> = commands
                .iter()
                .map(|(class, _)| class.permission())
                .collect();
            self.db_log(&profile.name, &needed, true, None, Some(&note));
            let preview: Vec<serde_json::Value> = commands
                .iter()
                .enumerate()
                .map(|(i, (class, what))| {
                    serde_json::json!({
                        "command": i + 1, "what": what, "permission": class.permission(),
                        "changes": !class.is_read(),
                    })
                })
                .collect();
            return json_result(serde_json::json!({
                "applied": false, "store": profile.name, "commands": preview,
                "note": "nothing was sent: a command that changes the store runs only with apply: true",
            }));
        }
        for (class, what) in &commands {
            // A read-only store refuses every change, whatever is granted.
            ferris_idea_nosql::check_class(&profile, *class, None, what).map_err(fail)?;
            self.require_store(&mut profile, *class, what, Some(&note))
                .await?;
        }
        let password = profile.password(&SystemStore).map_err(fail)?;
        let confirmed = args.confirm.unwrap_or(false);
        match profile.system {
            ferris_idea_nosql::System::Mongodb => {
                let mut s = ferris_idea_nosql::MongoSession::connect(&profile, password)
                    .await
                    .map_err(fail)?;
                if let Some(db) = &args.database {
                    s.run(&format!("use {db}"), 0, 1, false, Some(&profile.ai))
                        .await
                        .map_err(fail)?;
                }
                let reply = s
                    .run(
                        &args.command,
                        args.page.unwrap_or(0),
                        args.page_size.unwrap_or(50),
                        confirmed,
                        Some(&profile.ai),
                    )
                    .await
                    .map_err(fail)?;
                json_result(reply.to_json())
            }
            ferris_idea_nosql::System::Redis => {
                let mut s = ferris_idea_nosql::RedisSession::connect(&profile, password)
                    .await
                    .map_err(fail)?;
                let replies = s
                    .run(&args.command, Some(&profile.ai), confirmed)
                    .await
                    .map_err(fail)?;
                let out: Vec<serde_json::Value> = replies
                    .iter()
                    .map(|(line, r)| {
                        serde_json::json!({
                            "line": line + 1, "reply": r.to_json(),
                            "text": ferris_idea_nosql::render_reply(r),
                        })
                    })
                    .collect();
                json_result(serde_json::json!({ "db": s.db(), "replies": out }))
            }
        }
    }

    #[tool(
        description = "Export a MongoDB find/aggregate result (all pages) or Redis keys as JSON, JSON Lines or CSV into a workspace file. Needs read-data on the store and the write right; an existing file is replaced only with overwrite: true. Keys: names one per line; values read by type and bounded."
    )]
    pub(crate) async fn export_store_result(
        &self,
        Parameters(args): Parameters<ExportStoreArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.store(&args.store)?;
        let fail = |e: ferris_idea_nosql::StoreError| McpError::invalid_params(e.to_string(), None);
        self.require_store(
            &mut profile,
            ferris_idea_nosql::Class::ReadData,
            "exporting",
            None,
        )
        .await?;
        let format = match args.format.as_str() {
            "json" => ferris_idea_nosql::ExportFormat::Json,
            "jsonl" => ferris_idea_nosql::ExportFormat::Jsonl,
            "csv" => ferris_idea_nosql::ExportFormat::Csv,
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown format `{other}` (json, jsonl, csv)"),
                    None,
                ));
            }
        };
        let target = self.resolve(&args.path)?;
        self.require(ferris_idea_core::Grant::Write).await?;
        // An existing target open in an editor is not replaced behind it (SPEC-0220 v2 behaviour 9).
        self.refuse_unsaved([target.as_path()])?;
        let password = profile.password(&SystemStore).map_err(fail)?;
        let (text, count) = match profile.system {
            ferris_idea_nosql::System::Mongodb => {
                let mut s = ferris_idea_nosql::MongoSession::connect(&profile, password)
                    .await
                    .map_err(fail)?;
                if let Some(db) = &args.database {
                    s.run(&format!("use {db}"), 0, 1, false, Some(&profile.ai))
                        .await
                        .map_err(fail)?;
                }
                let docs = s
                    .read_all(&args.command, Some(&profile.ai))
                    .await
                    .map_err(fail)?;
                (
                    ferris_idea_nosql::export_documents(&docs, format),
                    docs.len(),
                )
            }
            ferris_idea_nosql::System::Redis => {
                let mut s = ferris_idea_nosql::RedisSession::connect(&profile, password)
                    .await
                    .map_err(fail)?;
                let mut values = Vec::new();
                for key in args
                    .command
                    .lines()
                    .map(str::trim)
                    .filter(|k| !k.is_empty())
                {
                    values.push(s.read(key.as_bytes()).await.map_err(fail)?);
                }
                (
                    ferris_idea_nosql::export_keys(&values, format),
                    values.len(),
                )
            }
        };
        ferris_idea_nosql::write_export(&target, &text, args.overwrite.unwrap_or(false))
            .map_err(fail)?;
        json_result(serde_json::json!({ "path": args.path, "items": count, "bytes": text.len() }))
    }

    #[tool(
        description = "List the workspace's database connections (`.ferris-idea/connections.toml`) with URLs; passwords are never included. Per connection: `ai`, the permissions the user granted for it (none by default, kept outside the project); `requested`, the most the project file allows (it never grants); `target`, what a grant applies to; `usable` false in an untrusted project. Needs no permission."
    )]
    pub(crate) async fn list_connections(&self) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let profiles =
            load_profiles(root).map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let usable = self.require_trusted().is_ok();
        let out: Vec<ConnectionOut> = profiles
            .into_iter()
            .map(|p| {
                let limit = db_limit(&p.ai, p.read_only);
                let target = p.agent_target();
                let inside = db_file_outside(&p, root).is_none();
                let granted = if usable {
                    self.db_granted(&p.id, &target, &limit, inside)
                } else {
                    Default::default()
                };
                ConnectionOut {
                    ssl_warning: ferris_idea_database::SslWarning::of(p.dialect, p.ssl),
                    url: p.to_url(),
                    has_secret: p.secret.is_some(),
                    ai: granted.into_iter().collect(),
                    requested: limit.into_iter().collect(),
                    target,
                    usable,
                    id: p.id,
                    name: p.name,
                    dialect: p.dialect,
                    system: p.system,
                    read_only: p.read_only,
                }
            })
            .collect();
        json_result(out)
    }

    #[tool(
        description = "Run SQL on a workspace connection. Per-connection permissions (read-schema, read-data, modify-data, modify-schema) are granted by the user outside the project, none by default (see list_connections), and checked per statement first. A script that can change data or schema does nothing without `apply` true and returns each statement's needed permission; reading scripts run at once read-only. Refused in an untrusted project. Returns per statement rows, update count or error with SQLSTATE. sort, filter, value_filter, values_of, page and view work on loaded rows like the result grid. Stop a running call with cancel_sql."
    )]
    pub(crate) async fn run_sql(
        &self,
        Parameters(args): Parameters<RunSqlArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.profile(&args.connection)?;
        let statements = split_statements(&args.sql, profile.dialect);
        let classes: Vec<Permission> = statements
            .iter()
            .map(|s| classify_for_agent(&s.text, profile.dialect).required())
            .collect();
        let kinds: Vec<&str> = classes.iter().map(|p| p.name()).collect();
        let note = serde_json::json!({ "chars": args.sql.chars().count(), "kinds": kinds });
        let changing = classes.iter().any(|p| *p != Permission::ReadData);
        // A script that can change data or schema does nothing without `apply: true`
        // (SPEC-0012 v3 behaviour 14); the preview reaches no database.
        if changing && !args.apply.unwrap_or(false) {
            self.db_log(&profile.name, &classes, true, None, Some(&note));
            let preview: Vec<serde_json::Value> = statements
                .iter()
                .zip(&classes)
                .enumerate()
                .map(|(i, (s, class))| {
                    serde_json::json!({
                        "statement": i + 1, "start": s.range.start, "end": s.range.end,
                        "chars": s.text.chars().count(), "permission": class,
                        "changes": *class != Permission::ReadData,
                    })
                })
                .collect();
            return json_result(serde_json::json!({
                "applied": false, "connection": profile.name, "statements": preview,
                "note": "nothing was run: a script with a statement that can change data or schema runs only with apply: true",
            }));
        }
        let mut needed = classes.clone();
        if needed.is_empty() {
            needed.push(Permission::ReadData);
        }
        let refusals = check_permissions(&statements, profile.dialect, &profile.ai);
        let detail = (!refusals.is_empty()).then(|| permission_detail(&refusals));
        self.require_db_sql(&mut profile, &needed, "run", detail, Some(&note))
            .await?;
        // Read-only unless this call applies a change (SPEC-0012 v3 behaviour 4).
        if !changing {
            profile.read_only = true;
        }
        let session = self.open_session(&profile).await?;
        if !args.confirm_unsafe.unwrap_or(false) {
            let unsafe_changes: Vec<_> = inspect(&args.sql, profile.dialect, &[])
                .into_iter()
                .filter(|p| p.table.is_some())
                .collect();
            let mut questions = Vec::new();
            for p in &unsafe_changes {
                let table = p.table.as_deref().unwrap_or_default();
                let rows = ferris_idea_database::count_rows(&session, table).await.ok();
                questions.extend(p.confirmation(rows));
            }
            if !questions.is_empty() {
                return Err(McpError::invalid_params(
                    format!(
                        "nothing was run: {} Repeat with confirm_unsafe=true to run it.",
                        questions.join(" ")
                    ),
                    None,
                ));
            }
        }
        let on_error = if args.continue_on_error.unwrap_or(false) {
            OnError::Continue
        } else {
            OnError::Stop
        };
        let max_rows = args.max_rows.unwrap_or(100).clamp(1, MAX_ROWS_LIMIT);
        // SPEC-0093 v3 behaviour 12: `cancel_sql` can end this run from another call.
        if let Some(handle) = session.cancel_handle()
            && let Ok(mut running) = self.running_sql.lock()
        {
            running.insert(profile.name.clone(), handle);
        }
        let run = session.run_script(&args.sql, on_error).await;
        if let Ok(mut running) = self.running_sql.lock() {
            running.remove(&profile.name);
        }
        let gridded = args.sort.is_some()
            || args.filter.is_some()
            || args.page.is_some()
            || args.value_filter.is_some()
            || args.values_of.is_some()
            || args.view.is_some();
        let results: Vec<serde_json::Value> = run
            .outcomes
            .into_iter()
            .enumerate()
            .map(|(i, o)| {
                let (outcome, view) = if gridded {
                    grid_view(o.outcome, &args, max_rows)
                } else {
                    (o.outcome, None)
                };
                let notices = o.notices;
                let mut json = statement_json(i + 1, o.range, outcome, o.error_offset, max_rows);
                // The server's notices of the statement (SPEC-0093 v8 behaviour 6a).
                if !notices.is_empty() {
                    json["notices"] = serde_json::json!(notices);
                }
                if let Some(serde_json::Value::Object(view)) = view {
                    for (k, v) in view {
                        json[k] = v;
                    }
                }
                json
            })
            .collect();
        json_result(serde_json::json!({ "results": results, "not_run": run.not_run }))
    }

    #[tool(
        description = "List the non-system schemas of a connection's database, the current one marked (needs the read-schema permission)."
    )]
    pub(crate) async fn list_schemas(
        &self,
        Parameters(args): Parameters<ConnectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let session = self.schema_session(&args.connection).await?;
        let schemas = ferris_idea_database::list_schemas(&session)
            .await
            .map_err(|e| {
                McpError::internal_error(format!("connection `{}`: {e}", args.connection), None)
            })?;
        json_result(schemas)
    }

    #[tool(
        description = "Create a new SQL console for a connection (a file under .ferris-idea/consoles/<connection id>/ bound to it, starting in the data source's default schema); returns its path and schema (needs the read-schema permission)."
    )]
    pub(crate) async fn sql_console(
        &self,
        Parameters(args): Parameters<ConnectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let profile = self.profile(&args.connection)?;
        let session = self.schema_session(&args.connection).await?;
        let schema = ferris_idea_database::current_schema(&session)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let root = self.workspace.root();
        self.require(ferris_idea_core::Grant::Write).await?;
        let path = ferris_idea_database::create_console(root, &profile.id)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let rel = path.strip_prefix(root).unwrap_or(&path);
        json_result(serde_json::json!({
            "path": rel.to_string_lossy(),
            "connection": profile.name,
            "schema": schema,
        }))
    }

    #[tool(
        description = "Report or set the connection a .sql file runs against: consoles belong to their connection, other files can be bound (kept in .ferris-idea/sql-files.toml). Omit connection to read, pass an empty string to remove the binding."
    )]
    pub(crate) async fn sql_file_data_source(
        &self,
        Parameters(args): Parameters<SqlFileDataSourceArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let file = root.join(&args.path);
        let profiles = load_profiles(root).unwrap_or_default();
        if args.connection.is_some() {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        match args.connection.as_deref() {
            None => {}
            Some("") => ferris_idea_database::bind_file(root, &file, None)
                .map_err(|e| McpError::invalid_params(e.to_string(), None))?,
            Some(name) => {
                let id = self.profile(name)?.id;
                ferris_idea_database::bind_file(root, &file, Some(&id))
                    .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
            }
        }
        let bound = ferris_idea_database::bound_connection(root, &file, &profiles)
            .and_then(|id| profiles.iter().find(|p| p.id == id))
            .map(|p| p.name.clone());
        json_result(serde_json::json!({ "path": args.path, "connection": bound }))
    }

    #[tool(
        description = "List the tables and views of a connection's current schema, or of another schema from list_schemas. A SQLite view that cannot be read (it names a dropped table or column) has `unreadable` with the database's message (needs the read-schema permission)."
    )]
    pub(crate) async fn list_tables(
        &self,
        Parameters(args): Parameters<ListTablesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let tables = self
            .tables_in(&args.connection, args.schema.as_deref())
            .await?;
        let out: Vec<serde_json::Value> = tables
            .iter()
            .map(|t| {
                let mut entry = serde_json::json!({ "name": t.name, "kind": t.kind });
                // SPEC-0013 v4 behaviour 14: why the database refuses to describe a view.
                if let Some(reason) = &t.unreadable {
                    entry["unreadable"] = serde_json::json!(reason);
                }
                entry
            })
            .collect();
        json_result(out)
    }

    #[tool(
        description = "The kinds of objects a schema of a connection can hold, each with its count, and its objects besides tables and views: sequences, functions, procedures and aggregates, triggers, and types — PostgreSQL; functions, procedures and triggers on MySQL, also sequences on MariaDB; triggers on SQLite; sequences on DuckDB, Oracle and SQL Server. Tables and views are counted here and listed by list_tables. With schema another schema from list_schemas, with kind only that kind. Reads only the catalogue; needs the read-schema permission. PostgreSQL routines: PostgreSQL with their arguments, so overloads differ. Triggers: with their table and when they fire. Types: enum, domain, range, composite."
    )]
    pub(crate) async fn schema_objects(
        &self,
        Parameters(args): Parameters<SchemaObjectsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let session = self.schema_session(&args.connection).await?;
        let kinds = ferris_idea_database::object_kinds(session.dialect());
        if let Some(kind) = &args.kind
            && !kinds.contains(&kind.as_str())
        {
            return Err(McpError::invalid_params(
                format!(
                    "kind `{kind}` is not one of this connection's kinds: {}",
                    kinds.join(", ")
                ),
                None,
            ));
        }
        let objects = ferris_idea_database::schema_objects(&session, args.schema.as_deref())
            .await
            .map_err(|e| {
                McpError::internal_error(format!("connection `{}`: {e}", args.connection), None)
            })?;
        drop(session);
        let tables = self
            .tables_in(&args.connection, args.schema.as_deref())
            .await?;
        let count = |k: &str| match k {
            "table" | "view" => tables.iter().filter(|t| t.kind == k).count(),
            _ => objects.iter().filter(|o| o.kind == k).count(),
        };
        let kinds: Vec<serde_json::Value> = kinds
            .iter()
            .map(|k| serde_json::json!({ "kind": k, "count": count(k) }))
            .collect();
        let objects: Vec<&ferris_idea_database::SchemaObject> = objects
            .iter()
            .filter(|o| args.kind.as_deref().is_none_or(|k| o.kind == k))
            .collect();
        json_result(serde_json::json!({ "kinds": kinds, "objects": objects }))
    }

    #[tool(
        description = "The definition of a function, procedure, aggregate, trigger or type as the database states it. Name the object as schema_objects lists it: kind and name, with table for a trigger and detail (the arguments) for an overloaded PostgreSQL routine. Returns the object with ddl; nothing is run but the catalogue query (needs the read-schema permission). Source: PostgreSQL pg_get_functiondef and pg_get_triggerdef, aggregates and types (enum, domain, range, composite) written from the catalogue; MySQL and MariaDB SHOW CREATE FUNCTION/PROCEDURE/TRIGGER; SQLite the stored CREATE TRIGGER."
    )]
    pub(crate) async fn object_definition(
        &self,
        Parameters(args): Parameters<ObjectDefinitionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let session = self.schema_session(&args.connection).await?;
        let failed = |e: ferris_idea_database::DbError| {
            McpError::internal_error(format!("connection `{}`: {e}", args.connection), None)
        };
        let objects = ferris_idea_database::schema_objects(&session, args.schema.as_deref())
            .await
            .map_err(failed)?;
        let found: Vec<&ferris_idea_database::SchemaObject> = objects
            .iter()
            .filter(|o| o.kind == args.kind && o.name == args.name)
            .filter(|o| args.table.is_none() || o.table == args.table)
            .filter(|o| args.detail.is_none() || o.detail == args.detail)
            .collect();
        let object = match found.as_slice() {
            [one] => *one,
            [] => {
                return Err(McpError::invalid_params(
                    format!(
                        "connection `{}` has no {} `{}`{}",
                        args.connection,
                        args.kind,
                        args.name,
                        in_schema_note(args.schema.as_deref())
                    ),
                    None,
                ));
            }
            many => {
                let which: Vec<String> = many
                    .iter()
                    .map(|o| {
                        o.detail
                            .clone()
                            .or_else(|| o.table.as_ref().map(|t| format!("on {t}")))
                            .unwrap_or_default()
                    })
                    .collect();
                return Err(McpError::invalid_params(
                    format!(
                        "{} `{}` is not one object: name it with table or detail ({})",
                        args.kind,
                        args.name,
                        which.join(", ")
                    ),
                    None,
                ));
            }
        };
        let ddl = ferris_idea_database::object_definition(&session, args.schema.as_deref(), object)
            .await
            .map_err(failed)?
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!(
                        "the definition of {} `{}` is not read on this connection",
                        args.kind, args.name
                    ),
                    None,
                )
            })?;
        let mut out = serde_json::to_value(object).unwrap_or_default();
        out["ddl"] = serde_json::json!(ddl);
        json_result(out)
    }

    #[tool(
        description = "Describe a table or view: columns (type, nullable, default), primary key, foreign keys and indexes, in the current schema or one from list_schemas. Dialect extras where available: partial-index `condition`, `collations`, `orders`, `prefixes`, identity and generated columns, `comment`; an unreadable SQLite view has `unreadable`. Unknown schemas are refused. Needs the read-schema permission."
    )]
    pub(crate) async fn describe_table(
        &self,
        Parameters(args): Parameters<DescribeTableArgs>,
    ) -> Result<CallToolResult, McpError> {
        let tables = self
            .tables_in(&args.connection, args.schema.as_deref())
            .await?;
        match tables.into_iter().find(|t| t.name == args.table) {
            Some(table) => json_result(table),
            None => Err(McpError::invalid_params(
                format!(
                    "connection `{}` has no table `{}`{}",
                    args.connection,
                    args.table,
                    in_schema_note(args.schema.as_deref())
                ),
                None,
            )),
        }
    }

    #[tool(
        description = "The definition of one table or view as SQL, as the Database tool window's Show DDL tab has it. On SQLite the statements the database stores: the table or view as it was created (checks, generated columns, WITHOUT ROWID, STRICT, virtual tables), then its indexes and triggers. With schema the object of another schema from list_schemas, such as an attached SQLite database. Returns name, kind and ddl; nothing is run (needs the read-schema permission). Text: CREATE TABLE with columns, types, NOT NULL, defaults, primary key and foreign keys, then its indexes; for a view CREATE VIEW with its stored query."
    )]
    pub(crate) async fn table_ddl(
        &self,
        Parameters(args): Parameters<DescribeTableArgs>,
    ) -> Result<CallToolResult, McpError> {
        let session = self.schema_session(&args.connection).await?;
        let found =
            ferris_idea_database::show_ddl_in(&session, args.schema.as_deref(), &args.table)
                .await
                .map_err(|e| schema_error(&args.connection, &e))?;
        match found {
            Some(object) => json_result(serde_json::json!({
                "name": args.table,
                "kind": object.kind,
                "ddl": object.ddl,
            })),
            None => Err(McpError::invalid_params(
                format!(
                    "connection `{}` has no table or view `{}`{}",
                    args.connection,
                    args.table,
                    in_schema_note(args.schema.as_deref())
                ),
                None,
            )),
        }
    }

    #[tool(
        description = "Quick documentation of a table, view or column, as F1 / Ctrl+J in the Database tool window shows it. Returns name, column and lines; nothing is run besides reading the schema (needs the read-schema permission). Lines: the kind and place, the columns with types, keys, NOT NULL and defaults, foreign keys, the tables that reference it and indexes; for a column its type, default, keys and indexes."
    )]
    pub(crate) async fn object_doc(
        &self,
        Parameters(args): Parameters<ObjectDocArgs>,
    ) -> Result<CallToolResult, McpError> {
        let profile = self.profile(&args.connection)?;
        let tables = self.tables(&args.connection).await?;
        match ferris_idea_database::object_doc(
            &profile,
            &tables,
            &args.table,
            args.column.as_deref(),
        ) {
            Some(lines) => json_result(serde_json::json!({
                "name": args.table, "column": args.column, "lines": lines,
            })),
            None => Err(McpError::invalid_params(
                format!(
                    "connection `{}` has no table or view `{}`{}",
                    args.connection,
                    args.table,
                    args.column
                        .as_deref()
                        .map(|c| format!(" with column `{c}`"))
                        .unwrap_or_default()
                ),
                None,
            )),
        }
    }

    #[tool(
        description = "Cancel the run_sql call that is running on a connection: PostgreSQL's cancel request, MySQL/MariaDB KILL QUERY, SQLite interrupt. Returns cancelled false when nothing runs there; the running call then returns the database's error for the cancelled statement. Needs one permission of the connection."
    )]
    pub(crate) async fn cancel_sql(
        &self,
        Parameters(args): Parameters<ConnectionArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Cancelling reaches the database too: it needs a permission of the connection
        // (SPEC-0012 v3 behaviour 8).
        let mut profile = self.profile(&args.connection)?;
        let held: Vec<Permission> = profile.ai.iter().copied().take(1).collect();
        let needed = if held.is_empty() {
            vec![Permission::ReadData]
        } else {
            held
        };
        self.require_db(&mut profile, &needed, "cancelled", None)
            .await?;
        let handle = self
            .running_sql
            .lock()
            .ok()
            .and_then(|r| r.get(&args.connection).cloned());
        match handle {
            None => json_result(
                serde_json::json!({ "cancelled": false, "connection": args.connection }),
            ),
            Some(h) => {
                h.cancel()
                    .await
                    .map_err(|e| McpError::internal_error(e, None))?;
                json_result(serde_json::json!({ "cancelled": true, "connection": args.connection }))
            }
        }
    }

    #[tool(
        description = "The query history of a connection: the statements its consoles in the window ran, newest first, with time (seconds since 1970) and whether they succeeded. Kept in the user's settings folder, never in the workspace; statements with passwords are never kept. Optional query (text to contain) and limit (default 50). Needs the read-data permission of the connection."
    )]
    pub(crate) async fn sql_history(
        &self,
        Parameters(args): Parameters<SqlHistoryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.profile(&args.connection)?;
        // The statements may carry values of the data (SPEC-0012 v3 behaviour 8).
        self.require_db(&mut profile, &[Permission::ReadData], "read", None)
            .await?;
        let entries = ferris_idea_database::history_file(self.workspace.root(), &profile.id)
            .map(|f| ferris_idea_database::QueryHistory::load(&f))
            .unwrap_or_default();
        let limit = args
            .limit
            .unwrap_or(50)
            .clamp(1, ferris_idea_database::HISTORY_LIMIT);
        let found: Vec<_> = entries
            .search(args.query.as_deref().unwrap_or(""))
            .into_iter()
            .take(limit)
            .cloned()
            .collect();
        json_result(serde_json::json!({ "connection": profile.name, "entries": found }))
    }

    #[tool(
        description = "Complete SQL at a cursor position using the connection's schema: tables after FROM/JOIN, join clauses, columns of referenced tables or aliases, keywords (needs the read-schema permission). Joins: after JOIN also ready join clauses (kind `join`) built from foreign keys to the tables already in the statement."
    )]
    pub(crate) async fn complete_sql(
        &self,
        Parameters(args): Parameters<CompleteSqlArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = self.profile(&args.connection)?.dialect;
        let tables = self.tables(&args.connection).await?;
        json_result(complete(&args.sql, args.cursor, dialect, &tables))
    }

    #[tool(
        description = "Inspect SQL against the connection's schema: unknown tables and columns, UPDATE/DELETE without WHERE, MySQL column-level REFERENCES that create no foreign key (needs the read-schema permission)."
    )]
    pub(crate) async fn inspect_sql(
        &self,
        Parameters(args): Parameters<InspectSqlArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = self.profile(&args.connection)?.dialect;
        let tables = self.tables(&args.connection).await?;
        json_result(inspect(&args.sql, dialect, &tables))
    }

    #[tool(
        description = "Edit rows of a table: update cells, insert and delete rows. Rows are identified by the primary key (or a NOT NULL unique index); updates and deletes also check the loaded values, so rows changed since loading are reported as conflicts. Without apply=true only the SQL is returned. With apply=true all changes run in one transaction and are rolled back completely on any conflict or error (needs read-schema, and modify-data to apply)."
    )]
    pub(crate) async fn edit_table_data(
        &self,
        Parameters(args): Parameters<EditTableDataArgs>,
    ) -> Result<CallToolResult, McpError> {
        let edits = self.edit_set(&args).await?;
        let sql = edits.sql();
        if !args.apply.unwrap_or(false) {
            return json_result(serde_json::json!({ "sql": sql, "applied": false }));
        }
        let mut profile = self.profile(&args.connection)?;
        self.require_db(&mut profile, &[Permission::ModifyData], "changed", None)
            .await?;
        let session = self.open_session(&profile).await?;
        match edits.apply(&session).await {
            Applied::Committed(n) => {
                json_result(serde_json::json!({ "sql": sql, "applied": true, "changes": n }))
            }
            Applied::RolledBack { index, failure } => json_result(serde_json::json!({
                "sql": sql, "applied": false, "rolled_back": true,
                "failed_change": index.map(|i| i + 1), "reason": failure.to_string(),
            })),
        }
    }

    #[tool(
        description = "Read one page of a table like the table data editor: optional `where` and `order_by` clause bodies (refused when they contain `;` or a comment), `page` (0-based, 500 rows). Without order_by the table's key orders the rows, so pages are stable. Returns columns, rows, total_rows, page, pages and the SQL that ran. Needs read-schema and read-data."
    )]
    pub(crate) async fn read_table_data(
        &self,
        Parameters(args): Parameters<ReadTableDataArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let tables = self.tables(&args.connection).await?;
        let mut profile = self.profile(&args.connection)?;
        self.require_db(&mut profile, &[Permission::ReadData], "read", None)
            .await?;
        let table = tables
            .iter()
            .find(|t| t.name == args.table)
            .ok_or_else(|| {
                invalid(format!(
                    "connection `{}` has no table `{}`",
                    args.connection, args.table
                ))
            })?;
        let d = profile.dialect;
        let mut query = TableQuery::new(&table.name, table.primary_key.clone());
        query.filter = args.r#where.clone().unwrap_or_default();
        query.order = args.order_by.clone().unwrap_or_default();
        let page = args.page.unwrap_or(0);
        let sql = query
            .page_sql(d, page, TABLE_PAGE)
            .map_err(|e| invalid(e.to_string()))?;
        let count = query.count_sql(d).map_err(|e| invalid(e.to_string()))?;
        // `where` and `order_by` are the caller's text: the statement is classified like any
        // other (SPEC-0012 v3 behaviour 21).
        if classify_for_agent(&sql, d) != StatementClass::ReadData {
            return Err(invalid(
                "nothing was read: `where` or `order_by` makes the statement more than a query (it calls a function that changes something, or writes somewhere)".into(),
            ));
        }
        profile.read_only = true;
        let session = self.open_session(&profile).await?;
        let mut outcomes = Vec::new();
        for statement in [&sql, &count] {
            let run = session.run_script(statement, OnError::Stop).await;
            match run.outcomes.into_iter().next().map(|o| o.outcome) {
                Some(Outcome::ResultSet { columns, rows }) => outcomes.push((columns, rows)),
                Some(Outcome::Error(e)) => return Err(invalid(e.to_string())),
                _ => return Err(invalid("the query returned no rows".into())),
            }
        }
        let total: u64 = outcomes[1]
            .1
            .first()
            .and_then(|r| r.first().cloned().flatten())
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        let (columns, rows) = outcomes.swap_remove(0);
        json_result(serde_json::json!({
            "sql": sql,
            "columns": columns,
            "rows": rows,
            "total_rows": total,
            "page": page,
            "pages": page_count(total, TABLE_PAGE),
            "stable_order": query.stable(),
        }))
    }

    #[tool(
        description = "Copy a table to another schema or name, keeping primary key, unique constraints, NOT NULL, defaults and CHECK constraints by default (foreign keys only with foreign_keys=true), and its rows. The structure is read fresh from the database. Without apply=true only the statements are returned. Needs read-schema, and modify-schema plus modify-data (when rows are copied) to apply."
    )]
    pub(crate) async fn copy_table(
        &self,
        Parameters(args): Parameters<CopyTableArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let mut profile = self.profile(&args.connection)?;
        self.require_db(&mut profile, &[Permission::ReadSchema], "read", None)
            .await?;
        let defaults = ferris_idea_database::CopyOptions::default();
        let options = ferris_idea_database::CopyOptions {
            primary_key: args.primary_key.unwrap_or(defaults.primary_key),
            unique: args.unique.unwrap_or(defaults.unique),
            not_null: args.not_null.unwrap_or(defaults.not_null),
            defaults: args.defaults.unwrap_or(defaults.defaults),
            checks: args.checks.unwrap_or(defaults.checks),
            foreign_keys: args.foreign_keys.unwrap_or(defaults.foreign_keys),
            rows: args.rows.unwrap_or(defaults.rows),
        };
        let mut target = ferris_idea_database::CopyTarget::default_for(
            &args.table,
            args.target_schema.as_deref(),
        );
        if let Some(name) = args
            .target_table
            .as_deref()
            .filter(|n| !n.trim().is_empty())
        {
            target.table = name.trim().to_owned();
        }
        if !args.apply.unwrap_or(false) {
            profile.read_only = true;
            let session = self.open_session(&profile).await?;
            let source = ferris_idea_database::read_source(&session, &args.table)
                .await
                .map_err(|e| invalid(e.to_string()))?;
            return json_result(serde_json::json!({
                "statements": ferris_idea_database::copy_statements(&source, &target, options, profile.dialect),
                "notes": ferris_idea_database::sequence_note(&source, options).into_iter().collect::<Vec<_>>(),
                "target_exists": ferris_idea_database::target_exists(&session, &target).await,
                "applied": false,
            }));
        }
        let mut needed = vec![Permission::ModifySchema];
        if options.rows {
            needed.push(Permission::ModifyData);
        }
        self.require_db(&mut profile, &needed, "copied", None)
            .await?;
        let session = self.open_session(&profile).await?;
        let report =
            ferris_idea_database::copy_table(&session, &args.table, &target, options).await;
        json_result(serde_json::json!({
            "statements": report.statements,
            "notes": report.notes,
            "applied": report.error.is_none(),
            "rows": report.rows,
            "error": report.error.map(|(i, m)| serde_json::json!({ "statement": i.map(|i| i + 1), "message": m })),
        }))
    }

    #[tool(
        description = "Generate the CREATE script of a connection's schema or of selected tables; nothing is run (needs the read-schema permission). Covers: tables, primary keys, indexes, foreign keys."
    )]
    pub(crate) async fn generate_ddl(
        &self,
        Parameters(args): Parameters<GenerateDdlArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = self.profile(&args.connection)?.dialect;
        let mut tables = self.tables(&args.connection).await?;
        if let Some(wanted) = &args.tables {
            if let Some(missing) = wanted
                .iter()
                .find(|w| !tables.iter().any(|t| &t.name == *w))
            {
                return Err(McpError::invalid_params(
                    format!("connection `{}` has no table `{missing}`", args.connection),
                    None,
                ));
            }
            tables.retain(|t| wanted.contains(&t.name));
        }
        json_result(serde_json::json!({ "statements": create_script(&tables, dialect) }))
    }

    #[tool(
        description = "Compare the schemas of two connections of one dialect, or two schemas of one connection: differences in their objects, and the statements that turn the target into the source in dependency order. Each statement says whether and what it can lose; destructive ones are unselected unless `include_destructive=true`. `source_object`/`target_object` compare one table or view with another and change only that object. `script` holds the selected statements, in one transaction where DDL is transactional, first pinning the target schema. Runs nothing; needs read-schema on both connections. Two schemas: PostgreSQL, DuckDB, MySQL, MariaDB. Compared: tables, columns, keys, indexes, foreign keys and views. Schemas: `source_schema`/`target_schema`."
    )]
    pub(crate) async fn compare_schemas(
        &self,
        Parameters(args): Parameters<CompareSchemasArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = self.profile(&args.source)?.dialect;
        let target_dialect = self.profile(&args.target)?.dialect;
        if dialect != target_dialect {
            return Err(McpError::invalid_params(
                format!(
                    "`{}` is {} but `{}` is {}; only schemas of the same dialect can be compared",
                    args.source,
                    dialect.label(),
                    args.target,
                    target_dialect.label()
                ),
                None,
            ));
        }
        let schemas = args.source_schema.is_some() || args.target_schema.is_some();
        if schemas && !dialect.switches_schema() {
            return Err(McpError::invalid_params(
                format!(
                    "{} has no schemas to compare: leave source_schema and target_schema out",
                    dialect.label()
                ),
                None,
            ));
        }
        let objects = match (&args.source_object, &args.target_object) {
            (Some(a), Some(b)) => Some((a.clone(), b.clone())),
            (None, None) => None,
            _ => {
                return Err(McpError::invalid_params(
                    "give both source_object and target_object, or neither",
                    None,
                ));
            }
        };
        if args.source == args.target
            && args.source_schema == args.target_schema
            && objects.as_ref().is_none_or(|(a, b)| a == b)
        {
            return Err(McpError::invalid_params(
                format!(
                    "`{}` is compared with itself: name another connection or another target_schema",
                    args.source
                ),
                None,
            ));
        }
        let (mut source, mut source_views, source_name) = self
            .tables_views_and_schema(&args.source, args.source_schema.as_deref())
            .await?;
        let (mut target, mut target_views, target_name) = self
            .tables_views_and_schema(&args.target, args.target_schema.as_deref())
            .await?;
        // Two single objects (SPEC-0110 v12 behaviour 18, SPEC-0018 v8 behaviour 20).
        if let Some((a, b)) = &objects {
            let n = ferris_idea_database::narrow_to_objects(
                &source,
                &source_views,
                a,
                &target,
                &target_views,
                b,
            )
            .map_err(|e| McpError::invalid_params(e, None))?;
            (source, source_views, target, target_views) =
                (n.source, n.source_views, n.target, n.target_views);
        }
        // View bodies are written for the target schema (SPEC-0018 v6 behaviour 18).
        let schemas = Some((source_name.as_str(), target_name.as_str()));
        let statements = migration_between(
            &source,
            &target,
            &source_views,
            &target_views,
            dialect,
            schemas,
        );
        let all = args.include_destructive.unwrap_or(false);
        let selected: Vec<bool> = statements
            .iter()
            .map(|s| all || s.selected_by_default())
            .collect();
        let listed: Vec<serde_json::Value> = statements
            .iter()
            .zip(&selected)
            .map(|(s, on)| {
                let mut v = serde_json::to_value(s).unwrap_or_default();
                v["selected"] = serde_json::Value::Bool(*on);
                v
            })
            .collect();
        json_result(serde_json::json!({
            "differences": compare_between(&source, &target, &source_views, &target_views, dialect, schemas),
            "statements": listed,
            // The script pins the target schema, also the connection's current one (SPEC-0018 v7
            // behaviour 19).
            "script": migration_script_in(&statements, &selected, dialect, Some(&target_name)),
        }))
    }

    #[tool(
        description = "What the SQL editor's refactorings find at a caret. Pass `object` to `rename_sql_object` to rename it. Needs the read-schema permission; nothing is run. Fields: `object` is the table or column named there ({table, column}) as ⇧F6 would rename it, or `object_error` with the reason (unknown, an alias, a column of several tables); `inline` is {name, edits, sql} of Inline on the WITH query named at the caret, else `inline_error` says why (recursive, column list, MATERIALIZED, written to, unused, no WITH query) or both are null on no name. Wildcard: `expand_wildcard` is the edit and the resulting SQL of \"Expand column list\" when the caret is on a `*` of a select list, else null."
    )]
    pub(crate) async fn sql_refactorings_at(
        &self,
        Parameters(args): Parameters<SqlRefactoringsAtArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = self.profile(&args.connection)?.dialect;
        let tables = self.tables(&args.connection).await?;
        let mut offset = 0;
        for (n, line) in args.sql.split_inclusive('\n').enumerate() {
            if n == args.line {
                offset += line
                    .char_indices()
                    .nth(args.column)
                    .map_or(line.trim_end_matches('\n').len(), |(b, _)| b);
                break;
            }
            offset += line.len();
        }
        let offset = offset.min(args.sql.len());
        let object = ferris_idea_database::object_at(&args.sql, dialect, &tables, offset);
        let expand = ferris_idea_database::expand_wildcard(&args.sql, dialect, &tables, offset)
            .map(|e| {
                let sql = ferris_idea_database::apply_edits(&args.sql, std::slice::from_ref(&e));
                serde_json::json!({ "edit": e, "sql": sql })
            });
        let (inline, inline_error) =
            match ferris_idea_database::inline_cte(&args.sql, dialect, offset) {
                Ok(Some((name, edits))) => {
                    let sql = ferris_idea_database::apply_edits(&args.sql, &edits);
                    (
                        serde_json::json!({ "name": name, "edits": edits, "sql": sql }),
                        serde_json::Value::Null,
                    )
                }
                Ok(None) => (serde_json::Value::Null, serde_json::Value::Null),
                Err(e) => (serde_json::Value::Null, serde_json::Value::String(e)),
            };
        let mut out = match object {
            Ok(o) => serde_json::json!({ "object": o, "expand_wildcard": expand }),
            Err(e) => {
                serde_json::json!({ "object": null, "object_error": e, "expand_wildcard": expand })
            }
        };
        out["inline"] = inline;
        out["inline_error"] = inline_error;
        json_result(out)
    }

    #[tool(
        description = "Change a column's type: the statement in the connection's dialect, keeping NOT NULL and the default; refused for views and SQLite. `notes` mark it as one that may lose data (`data_loss`); `transaction` says whether it runs in one. By default nothing is run (read-schema permission); apply=true runs it (modify-schema, refused on read-only connections); a refusal or a run in which nothing ran is an error, never `applied: true`. `inverse_ddl` is the statement that changes the column back to its old type; it is never run by this tool or by undoing files. Default kept: where the dialect restates the column (MySQL, MariaDB, SQL Server)."
    )]
    pub(crate) async fn change_column_type(
        &self,
        Parameters(args): Parameters<ChangeColumnTypeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.profile(&args.connection)?;
        let tables = self.tables(&args.connection).await?;
        let ddl = ferris_idea_database::change_type_ddl(
            profile.dialect,
            &tables,
            &args.table,
            &args.column,
            &args.new_type,
        )
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let notes = ferris_idea_database::refactoring_notes(
            &ferris_idea_database::Refactoring::ChangeType,
            profile.dialect,
        );
        let transaction = ferris_idea_database::ddl_in_transaction(profile.dialect);
        // SPEC-0164 v5 behaviour 16: the way back, for the agent to run on purpose.
        let inverse = ferris_idea_database::inverse_ddl(
            profile.dialect,
            &tables,
            &args.table,
            Some(&args.column),
            &ferris_idea_database::Refactoring::ChangeType,
            &args.new_type,
        )
        .ok();
        if !args.apply.unwrap_or(false) {
            return json_result(serde_json::json!({
                "ddl": ddl, "notes": notes, "transaction": transaction, "applied": false,
                "inverse_ddl": inverse,
            }));
        }
        if profile.read_only {
            return Err(McpError::invalid_params(
                format!(
                    "nothing was changed: connection `{}` is read-only",
                    profile.name
                ),
                None,
            ));
        }
        self.require_db(&mut profile, &[Permission::ModifySchema], "changed", None)
            .await?;
        let session = self.open_session(&profile).await?;
        // SPEC-0164 v3 behaviour 14: a refusal or a run of nothing is no change.
        let ran = ferris_idea_database::run_refactoring(&session, &ddl, &[]).await;
        if let Some((_, e)) = ran.failed {
            return Err(McpError::invalid_params(
                format!("the database refused it; nothing was changed: {e}"),
                None,
            ));
        }
        json_result(serde_json::json!({
            "ddl": ddl, "notes": notes, "transaction": transaction, "applied": true,
            "inverse_ddl": inverse,
        }))
    }

    #[tool(
        description = "Rename a table, view, column, index, routine, sequence or constraint: returns the statement in the connection's dialect and edits for every SQL reference in the given text or the project's .sql files. Files outside the project are listed as `outside_project` (changed only via `include_outside`); other-connection files and ambiguous places are listed, never changed. By default nothing runs or is written (needs read-schema); `apply` true runs the statement (needs modify-schema, refused on read-only connections) and writes the edits only if it succeeded. `transaction` says whether DDL rolls back; otherwise failed derived renames land in `derived_errors`. `inverse_ddl` (never run) undoes it."
    )]
    pub(crate) async fn rename_sql_object(
        &self,
        Parameters(args): Parameters<RenameSqlObjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dialect = self.profile(&args.connection)?.dialect;
        let tables = self.tables(&args.connection).await?;
        use ferris_idea_database::Refactoring as R;
        let what = match (&args.index, &args.routine, &args.sequence, &args.constraint) {
            (Some(i), ..) => R::RenameIndex(i.clone()),
            (None, Some(r), ..) => R::RenameRoutine(r.clone()),
            (None, None, Some(s), _) => R::RenameSequence(s.clone()),
            (None, None, None, Some(c)) => {
                // SPEC-0164 v3 behaviour 9: the kind decides the statement.
                let constraints = self.constraints(&args.connection).await?;
                let kind = constraints
                    .iter()
                    .find(|k| k.table == args.table && k.name == *c)
                    .map(|k| k.kind.clone())
                    .ok_or_else(|| {
                        McpError::invalid_params(
                            format!("`{}` has no constraint `{c}`", args.table),
                            None,
                        )
                    })?;
                R::RenameConstraint {
                    name: c.clone(),
                    kind,
                }
            }
            (None, None, None, None) => R::Rename,
        };
        let notes = ferris_idea_database::refactoring_notes(&what, dialect);
        let transaction = ferris_idea_database::ddl_in_transaction(dialect);
        // SPEC-0164 v5 behaviour 8: a sequence lives in the schema the connection works in; its
        // name in `nextval('…')` changes where it names that sequence without doubt.
        let home = match &what {
            R::RenameSequence(_) if dialect == Dialect::PostgreSql => {
                let session = self.schema_session(&args.connection).await?;
                ferris_idea_database::current_schema(&session).await.ok()
            }
            _ => None,
        };
        let run = |sql: &str, dialect: Dialect| {
            match &what {
                R::RenameSequence(sequence) => ferris_idea_database::rename_sequence_in(
                    sql,
                    dialect,
                    sequence,
                    home.as_deref(),
                    &args.new_name,
                ),
                _ => ferris_idea_database::refactor(
                    sql,
                    dialect,
                    &tables,
                    &args.table,
                    args.column.as_deref(),
                    &what,
                    &args.new_name,
                ),
            }
            .map_err(|e| McpError::invalid_params(e.to_string(), None))
        };
        // SPEC-0164 v5 behaviour 16: the way back, for the agent to run on purpose.
        let inverse = ferris_idea_database::inverse_ddl(
            dialect,
            &tables,
            &args.table,
            args.column.as_deref(),
            &what,
            &args.new_name,
        )
        .ok();
        if let Some(sql) = &args.sql {
            return json_result(run(sql, dialect)?);
        }
        let ddl = run("", dialect)?.ddl;
        let apply = args.apply.unwrap_or(false);
        let other_too = args.include_other_dialects.unwrap_or(false);
        // SPEC-0019 v2 behaviour 9: constraints and indexes named after the old name.
        let derived = if what == ferris_idea_database::Refactoring::Rename {
            let constraints = self.constraints(&args.connection).await?;
            ferris_idea_database::derived_renames(
                dialect,
                &tables,
                &constraints,
                &args.table,
                args.column.as_deref(),
                &args.new_name,
            )
        } else {
            Vec::new()
        };
        let rename_derived = args.rename_derived.unwrap_or(true);
        let mut texts = Vec::new();
        let mut files = Vec::new();
        // SPEC-0019 v4 behaviour 12: files that are not the project's own are listed apart and
        // change only when asked for by index.
        let own = ferris_idea_core::OwnSources::new(self.workspace.root());
        let include_outside = args.include_outside.clone().unwrap_or_default();
        let mut outside = Vec::new();
        // SPEC-0164 v4 behaviour 15: a file bound to another connection is read in its dialect,
        // listed and never changed.
        let root = self.workspace.root().to_path_buf();
        let profiles = load_profiles(&root).unwrap_or_default();
        let own_id = self.profile(&args.connection)?.id;
        // SPEC-0019 v2 behaviour 8: every SQL file, each in its own dialect.
        for path in self
            .files()?
            .into_iter()
            .filter(|f| language_key(f) == "sql")
        {
            let relative = path.to_string_lossy().into_owned();
            // As the window shows it, saved or not (SPEC-0220 v5 behaviour 19).
            let text = self.read_document(&self.resolve(&relative)?).map_err(|e| {
                McpError::internal_error(format!("{relative}: {}", e.message), None)
            })?;
            let bound = ferris_idea_database::bound_connection(&root, &root.join(&path), &profiles)
                .and_then(|id| profiles.iter().find(|p| p.id == id));
            let other_connection = bound.filter(|p| p.id != own_id).map(|p| p.name.clone());
            let file_dialect = match bound {
                Some(p) => p.dialect,
                None => ferris_idea_database::file_dialect(&path).unwrap_or(dialect),
            };
            let other = file_dialect != dialect;
            let Ok(mut result) = run(&text, file_dialect) else {
                continue;
            };
            // SPEC-0019 v3: the file's DDL follows the derived names renamed too.
            if rename_derived {
                for d in derived.iter().filter(|d| d.ddl.is_some()) {
                    result
                        .edits
                        .extend(ferris_idea_database::derived_name_edits(
                            &text,
                            file_dialect,
                            &d.old,
                            &d.new,
                        ));
                }
                result.edits.sort_by_key(|e| e.start);
                result.edits.dedup_by_key(|e| e.start);
                result.sql = ferris_idea_database::apply_edits(&text, &result.edits);
            }
            if !result.edits.is_empty() || !result.ambiguous.is_empty() {
                let mut entry = serde_json::json!({
                    "path": relative, "dialect": file_dialect.label(), "other_dialect": other,
                    "edits": result.edits, "ambiguous": result.ambiguous,
                });
                if let Some(name) = &other_connection {
                    entry["other_connection"] = serde_json::json!(name);
                }
                let wanted = match own.not_own(&path) {
                    Some(why) => {
                        let index = outside.len();
                        let included = include_outside.contains(&index);
                        entry["index"] = serde_json::json!(index);
                        entry["why"] = serde_json::json!(why);
                        entry["reason"] = serde_json::json!(why.reason());
                        entry["included"] = serde_json::json!(included);
                        outside.push(entry);
                        included
                    }
                    None => {
                        files.push(entry);
                        true
                    }
                };
                if wanted
                    && other_connection.is_none()
                    && !result.edits.is_empty()
                    && (!other || other_too)
                {
                    texts.push((relative, text.clone(), result.sql));
                }
            }
        }
        if let Some(i) = include_outside.iter().find(|i| **i >= outside.len()) {
            return Err(McpError::invalid_params(
                format!(
                    "include_outside: no entry {i} in outside_project ({} entries)",
                    outside.len()
                ),
                None,
            ));
        }
        if !apply {
            return json_result(serde_json::json!({
                "ddl": ddl, "files": files, "outside_project": outside, "derived": derived,
                "notes": notes, "transaction": transaction, "applied": false,
                "inverse_ddl": inverse,
            }));
        }
        if !texts.is_empty() {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        let mut profile = self.profile(&args.connection)?;
        if profile.read_only {
            return Err(McpError::invalid_params(
                format!(
                    "nothing was renamed: connection `{}` is read-only",
                    profile.name
                ),
                None,
            ));
        }
        self.require_db(&mut profile, &[Permission::ModifySchema], "renamed", None)
            .await?;
        // Computed from the shown texts (SPEC-0220 v5 behaviour 19): every file must still show
        // the text its edits were computed on before any statement runs.
        let writes = texts
            .iter()
            .map(|(relative, old, new)| Ok((self.resolve(relative)?, old.clone(), new.clone())))
            .collect::<Result<Vec<_>, McpError>>()?;
        for (file, old, _) in &writes {
            if self.read_document(file)? != *old {
                return Err(self.stale_error(file));
            }
        }
        let session = self.open_session(&profile).await?;
        // SPEC-0164 v3 behaviours 11 and 14: one transaction where the database rolls DDL back.
        let more: Vec<String> = if rename_derived {
            derived.iter().filter_map(|d| d.ddl.clone()).collect()
        } else {
            Vec::new()
        };
        let ran = ferris_idea_database::run_refactoring(&session, &ddl, &more).await;
        if let Some((statement, e)) = ran.failed {
            let place = if statement == ddl {
                String::new()
            } else {
                format!(" (in `{statement}`; the whole refactoring was rolled back)")
            };
            return Err(McpError::invalid_params(
                format!(
                    "the database refused it; nothing was changed and no file was written: {e}{place}"
                ),
                None,
            ));
        }
        let derived_errors: Vec<String> = ran
            .refused
            .into_iter()
            .map(|(d, e)| format!("{d}: {e}"))
            .collect();
        // Open files in their editors, all or nothing; the database is renamed already, so a
        // refusal now says so (behaviour 19).
        let object = args
            .index
            .as_deref()
            .or(args.routine.as_deref())
            .or(args.sequence.as_deref())
            .or(args.constraint.as_deref())
            .or(args.column.as_deref())
            .unwrap_or(&args.table);
        if let Err(e) = self
            .write_shown(&format!("Rename {object}"), &writes, false)
            .await
        {
            return Err(McpError::invalid_params(
                format!(
                    "the database renamed it, but no .sql file was changed: {}; rename the references by hand or call again with `sql` per file",
                    e.message
                ),
                None,
            ));
        }
        json_result(serde_json::json!({
            "ddl": ddl, "files": files, "outside_project": outside, "derived": derived,
            "derived_errors": derived_errors, "notes": notes, "transaction": transaction,
            "applied": true, "inverse_ddl": inverse,
        }))
    }

    #[tool(
        description = "Show the execution plan of one statement as a tree plus hints. Each step also has `properties` (every field the database reports for it, by its own name), `startup_cost`, `cost_share` (its total cost as a part 0..1 of the whole plan's) and its own `hints`. analyze runs the statement inside a transaction that is rolled back, also a read; schema changes are refused. Needs read-schema; analyze also needs the statement's own permission. Nodes: operation, table/index, conditions, estimated rows and cost; with analyze=true also actual rows, time and loops. Hints: such as full scans of big tables and misestimates."
    )]
    pub(crate) async fn explain_sql(
        &self,
        Parameters(args): Parameters<ExplainSqlArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut profile = self.profile(&args.connection)?;
        self.require_db(&mut profile, &[Permission::ReadSchema], "read", None)
            .await?;
        let analyze = args.analyze.unwrap_or(false);
        if analyze {
            let statements = split_statements(&args.sql, profile.dialect);
            let refusals = check_permissions(&statements, profile.dialect, &profile.ai);
            if !refusals.is_empty() {
                let needed: Vec<Permission> = refusals.iter().map(|r| r.missing).collect();
                let detail = permission_detail(&refusals);
                self.require_db(&mut profile, &needed, "run", Some(detail))
                    .await?;
            }
        }
        if !(analyze && profile.ai.contains(&Permission::ModifyData)) {
            profile.read_only = true;
        }
        let session = self.open_session(&profile).await?;
        let plan = explain(&session, &args.sql, analyze)
            .await
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        json_result(plan)
    }

    #[tool(
        description = "Export all rows of one reading statement as csv (NULL = empty field, empty string = \"\"), tsv (NULL = \\N), psv, json, markdown (numeric columns right-aligned), html, xml, sql-insert or sql-update (need table; sql-update uses key, default the first column) or where-clause. One header setting (default on) for csv, tsv, psv, markdown and html. Returns the text (at most 5 MiB); no file is written. Needs the read-data permission."
    )]
    pub(crate) async fn export_data(
        &self,
        Parameters(args): Parameters<ExportDataArgs>,
    ) -> Result<CallToolResult, McpError> {
        let invalid = |m: String| McpError::invalid_params(m, None);
        let format: ExportFormat = args
            .format
            .parse()
            .map_err(|e: ferris_idea_database::ExportError| invalid(e.to_string()))?;
        let mut profile = self.profile(&args.connection)?;
        let statements = split_statements(&args.sql, profile.dialect);
        if statements.len() != 1 {
            return Err(invalid(format!(
                "expected exactly one statement, got {}",
                statements.len()
            )));
        }
        if classify_for_agent(&statements[0].text, profile.dialect) != StatementClass::ReadData {
            return Err(invalid("only reading statements can be exported".into()));
        }
        let refusals = check_permissions(&statements, profile.dialect, &profile.ai);
        if !refusals.is_empty() {
            let needed: Vec<Permission> = refusals.iter().map(|r| r.missing).collect();
            let detail = permission_detail(&refusals);
            self.require_db(&mut profile, &needed, "exported", Some(detail))
                .await?;
        }
        profile.read_only = true;
        let session = self.open_session(&profile).await?;
        let run = session.run_script(&args.sql, OnError::Stop).await;
        let (columns, rows) = match run.outcomes.into_iter().next().map(|o| o.outcome) {
            Some(Outcome::ResultSet { columns, rows }) => (columns, rows),
            Some(Outcome::Error(e)) => return Err(invalid(e.to_string())),
            _ => return Err(invalid("the statement returned no rows".into())),
        };
        let options = ExportOptions {
            format,
            header: args.header.unwrap_or(true),
            table: args.table,
            key: args.key.unwrap_or_default(),
            dialect: profile.dialect,
        };
        let text = export(&columns, &rows, &options).map_err(|e| invalid(e.to_string()))?;
        if text.len() > MAX_EXPORT_BYTES {
            return Err(invalid(format!(
                "the export has {} bytes ({} rows), more than {MAX_EXPORT_BYTES}; narrow the query (WHERE, LIMIT, fewer columns)",
                text.len(),
                rows.len()
            )));
        }
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }

    #[tool(
        description = "Entity-relationship diagram of a connection's tables and views. Exports are always complete. Formats: Mermaid (default), PlantUML, DOT, SVG, PNG (written to `path`), GraphML, draw.io, `layout` geometry or JSON; `positions` moves boxes first. Nothing leaves the machine. Needs the read-schema permission. Content: columns with PK/FK/UK marks, foreign keys with cardinality, what views use, and foreign keys leaving the selection."
    )]
    pub(crate) async fn er_diagram(
        &self,
        Parameters(args): Parameters<ErDiagramArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_database::er_layout;
        let format = args.format.as_deref().unwrap_or("mermaid");
        if !matches!(
            format,
            "mermaid"
                | "plantuml"
                | "dot"
                | "svg"
                | "png"
                | "graphml"
                | "drawio"
                | "layout"
                | "json"
        ) {
            return Err(McpError::invalid_params(
                format!(
                    "unknown format `{format}` (mermaid, plantuml, dot, svg, png, graphml, drawio, layout, json)"
                ),
                None,
            ));
        }
        let png_path = match (format, &args.path) {
            ("png", Some(p)) => {
                // Before the folder of the file is created (SPEC-0053 v8 behaviour 13).
                self.require(ferris_idea_core::Grant::Write).await?;
                Some(self.resolve_new(p)?)
            }
            ("png", None) => {
                return Err(McpError::invalid_params(
                    "format `png` needs `path`, a workspace-relative file to write",
                    None,
                ));
            }
            _ => None,
        };
        let (tables, views) = self.tables_and_views_in(&args.connection, None).await?;
        let views = if args.without_views.unwrap_or(false) {
            Vec::new()
        } else {
            views
        };
        let model = er_model_with_views(
            &tables,
            &views,
            args.tables.as_deref(),
            args.depth.unwrap_or(0),
        )
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let positions: std::collections::BTreeMap<String, (f32, f32)> = args
            .positions
            .unwrap_or_default()
            .into_iter()
            .map(|(k, [x, y])| (k, (x, y)))
            .collect();
        let drawing = || er_layout::layout_with_positions(&model, &positions);
        let text = |t: String| Ok(CallToolResult::success(vec![ContentBlock::text(t)]));
        match format {
            "json" => json_result(model),
            "dot" => text(to_dot(&model)),
            "plantuml" => text(to_plantuml(&model)),
            "svg" => text(er_layout::to_svg(&drawing())),
            "graphml" => text(ferris_idea_database::er_editors::to_graphml(&drawing())),
            "drawio" => text(ferris_idea_database::er_editors::to_drawio(&drawing())),
            "layout" => {
                let l = drawing();
                let fit = args
                    .viewport
                    .map(|[w, h]| er_layout::fit_zoom(l.width, l.height, w, h));
                json_result(serde_json::json!({ "layout": l, "fit_zoom": fit }))
            }
            "png" => {
                let l = drawing();
                let scale = args.scale.unwrap_or(2.).clamp(1., 4.);
                let png =
                    er_layout::to_png(&l, scale).map_err(|e| McpError::internal_error(e, None))?;
                let path = png_path.expect("checked above");
                // An open file is not replaced behind its editor (SPEC-0220 v2 behaviour 9).
                self.refuse_unsaved([path.as_path()])?;
                std::fs::write(&path, &png).map_err(|e| {
                    McpError::internal_error(format!("{}: {e}", path.display()), None)
                })?;
                json_result(serde_json::json!({
                    "path": args.path,
                    "bytes": png.len(),
                    "width": (l.width * scale).round(),
                    "height": (l.height * scale).round(),
                }))
            }
            _ => text(to_mermaid(&model)),
        }
    }
}

impl IdeServer {
    async fn edit_set(&self, args: &EditTableDataArgs) -> Result<EditSet, McpError> {
        let dialect = self.profile(&args.connection)?.dialect;
        let tables = self.tables(&args.connection).await?;
        let table = tables
            .iter()
            .find(|t| t.name == args.table)
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!(
                        "connection `{}` has no table `{}`",
                        args.connection, args.table
                    ),
                    None,
                )
            })?;
        let invalid =
            |e: ferris_idea_database::EditError| McpError::invalid_params(e.to_string(), None);
        let mut edits = EditSet::new(EditTarget::new(table, dialect).map_err(invalid)?);
        for change in &args.changes {
            match change {
                ChangeArg::Update { row, set } => {
                    let row = values(row);
                    for (column, value) in values(set) {
                        edits.set_cell(&row, &column, value).map_err(invalid)?;
                    }
                }
                ChangeArg::Insert { values: v } => edits.insert_row(values(v)).map_err(invalid)?,
                ChangeArg::Delete { row } => edits.delete_row(&values(row)).map_err(invalid)?,
            }
        }
        Ok(edits)
    }
}

/// Where a connector definition comes from: exactly one of `text`, `path` or `url`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
pub struct ConnectorSourceArgs {
    /// The definition text (TOML).
    #[serde(default)]
    pub text: Option<String>,
    /// A `.idcconnector` or `.toml` file, absolute or workspace-relative.
    #[serde(default)]
    pub path: Option<String>,
    /// An `https://` address (validate_connector: not fetched; use import_connector).
    #[serde(default)]
    pub url: Option<String>,
}

/// Arguments of `run_sql`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunSqlArgs {
    /// Connection name from `list_connections`.
    pub connection: String,
    /// SQL script; statements separated by `;`.
    pub sql: String,
    /// Really run a script that changes data or schema; without it, it returns what each statement
    /// needs. Reading scripts run at once (`SPEC-0012` v3 behaviour 14).
    #[serde(default)]
    pub apply: Option<bool>,
    /// Run the remaining statements after an error (default: stop).
    pub continue_on_error: Option<bool>,
    /// Rows per result set (default 100, at most 10 000); also the page size.
    pub max_rows: Option<usize>,
    /// Sort the loaded rows of each result set by these columns, as the grid does (`SPEC-0099`).
    #[serde(default)]
    pub sort: Option<Vec<GridSortArg>>,
    /// Keep only rows with a cell containing this text (case-insensitive).
    #[serde(default)]
    pub filter: Option<String>,
    /// 0-based page of `max_rows` rows after sorting and filtering (default 0).
    #[serde(default)]
    pub page: Option<usize>,
    /// Run UPDATE/DELETE without WHERE (default false: refused with the table and row count).
    #[serde(default)]
    pub confirm_unsafe: Option<bool>,
    /// Only rows whose value in each named column is one of the given (SPEC-0099 v3 behaviour 9).
    #[serde(default)]
    pub value_filter: Option<Vec<ValueFilterArg>>,
    /// Also return this column's distinct `values` over all loaded rows, with counts.
    #[serde(default)]
    pub values_of: Option<String>,
    /// `text` adds `text`: the shown page as the grid's text view (SPEC-0099 v3 behaviour 10).
    #[serde(default)]
    pub view: Option<String>,
}

/// One sort column of `run_sql`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GridSortArg {
    /// Column name as in the result.
    pub column: String,
    /// Largest first (default false).
    #[serde(default)]
    pub descending: bool,
}

/// One column's value filter of `run_sql` (SPEC-0099 v3 behaviour 9).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ValueFilterArg {
    /// Column name as in the result.
    pub column: String,
    /// The values to keep; `null` keeps NULL.
    pub values: Vec<Option<String>>,
}

/// One connection profile as returned by `list_connections`.
#[derive(Serialize)]
struct ConnectionOut {
    id: String,
    name: String,
    dialect: Dialect,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    url: String,
    read_only: bool,
    has_secret: bool,
    /// What an agent has on the connection now: granted by the user and not taken away by the
    /// project file (`SPEC-0012` v3 behaviour 7).
    ai: Vec<Permission>,
    /// The most the project file lets an agent have.
    requested: Vec<Permission>,
    /// What the connection reaches; a grant is bound to it.
    target: String,
    /// False in safe mode: no connection of an untrusted project is usable by an agent.
    usable: bool,
    /// What a mode weaker than `verify-full` does not check (`SPEC-0016` v7 behaviour 16).
    #[serde(skip_serializing_if = "Option::is_none")]
    ssl_warning: Option<ferris_idea_database::SslWarning>,
}

/// The text of a connector definition from `text`, `path` (workspace-relative or absolute) or, when
/// `fetch` is set, an `https://` `url` (SPEC-0302 behaviour 1).
fn connector_text(
    args: &ConnectorSourceArgs,
    root: &std::path::Path,
    fetch: bool,
) -> Result<String, McpError> {
    let invalid = |m: String| McpError::invalid_params(m, None);
    match (&args.text, &args.path, &args.url) {
        (Some(t), None, None) => Ok(t.clone()),
        (None, Some(p), None) => {
            let path = root.join(p);
            let size = std::fs::metadata(&path)
                .map_err(|e| invalid(format!("{}: {e}", path.display())))?
                .len();
            if size > ferris_idea_database::connector::MAX_DEFINITION_BYTES as u64 {
                return Err(invalid("the file is larger than 64 KiB".into()));
            }
            std::fs::read_to_string(&path).map_err(|e| invalid(format!("{}: {e}", path.display())))
        }
        (None, None, Some(u)) if fetch => ferris_idea_http::fetch_small_text(
            u,
            ferris_idea_database::connector::MAX_DEFINITION_BYTES,
            3,
            std::time::Duration::from_secs(10),
        )
        .map(|(_, text)| text)
        .map_err(invalid),
        (None, None, Some(_)) => Err(invalid(
            "validate_connector does not fetch; use import_connector with dry_run".into(),
        )),
        _ => Err(invalid("give exactly one of text, path or url".into())),
    }
}

/// A review as returned by `validate_connector` and `import_connector`.
fn review_json(review: &ferris_idea_database::connector_share::Review) -> serde_json::Value {
    serde_json::json!({
        "ok": review.ok(),
        "problems": review.problems.iter().map(|p| serde_json::json!({"path": p.path, "message": p.message})).collect::<Vec<_>>(),
        "system": review.connector.as_ref().map(|c| serde_json::json!({
            "id": c.id, "name": c.name, "family": c.family, "category": c.category,
            "schemes": c.connection.schemes, "default_port": c.connection.default_port,
        })),
        "queries": review.queries.iter().map(|(k, q)| serde_json::json!({"key": k, "sql": q})).collect::<Vec<_>>(),
        "replaces": review.replaces,
    })
}

#[derive(Serialize)]
struct StatementOut {
    start: usize,
    end: usize,
    text: String,
}

fn in_schema_note(schema: Option<&str>) -> String {
    schema.map_or_else(String::new, |s| format!(" in schema `{s}`"))
}

/// What the statements of a script need that the connection does not grant (SPEC-0012 behaviour 3).
fn permission_detail(refusals: &[ferris_idea_database::Refusal]) -> String {
    let details: Vec<String> = refusals
        .iter()
        .map(|r| {
            let class = match r.class {
                StatementClass::ReadData => "read data",
                StatementClass::ModifyData => "modify data",
                StatementClass::ModifySchema => "modify schema",
            };
            format!(
                "statement {} ({class}) needs permission `{}`",
                r.index, r.missing
            )
        })
        .collect();
    format!(
        "does not grant everything the SQL needs: {}",
        details.join("; ")
    )
}

/// Sorts, filters and pages a result set like the grid (`SPEC-0099` behaviour 4): the rows of the
/// requested page, and what the view says about them. Other outcomes pass through.
fn grid_view(
    outcome: Outcome,
    args: &RunSqlArgs,
    page_size: usize,
) -> (Outcome, Option<serde_json::Value>) {
    use ferris_idea_database::grid::{Direction, GridState, visible};
    let Outcome::ResultSet { columns, rows } = outcome else {
        return (outcome, None);
    };
    let mut unknown = Vec::new();
    let mut state = GridState {
        filter: args.filter.clone().unwrap_or_default(),
        ..GridState::default()
    };
    for key in args.sort.iter().flatten() {
        match columns.iter().position(|c| *c == key.column) {
            Some(i) => state.sort.push((
                i,
                if key.descending {
                    Direction::Desc
                } else {
                    Direction::Asc
                },
            )),
            None => unknown.push(key.column.clone()),
        }
    }
    // SPEC-0099 v3 behaviour 9: value filters per column.
    let mut unknown_filters = Vec::new();
    for f in args.value_filter.iter().flatten() {
        match columns.iter().position(|c| *c == f.column) {
            Some(i) => {
                state.values.insert(i, f.values.iter().cloned().collect());
            }
            None => unknown_filters.push(f.column.clone()),
        }
    }
    let values = args
        .values_of
        .as_ref()
        .map(|name| match columns.iter().position(|c| c == name) {
            Some(i) => serde_json::json!(
                ferris_idea_database::grid::column_values(&rows, i)
                    .into_iter()
                    .map(|(v, n)| serde_json::json!({ "value": v, "count": n }))
                    .collect::<Vec<_>>()
            ),
            None => {
                unknown_filters.push(name.clone());
                serde_json::Value::Null
            }
        });
    let total = rows.len();
    let order = visible(&rows, &state);
    let matching = order.len();
    let pages = matching.div_ceil(page_size).max(1);
    let page = args.page.unwrap_or(0).min(pages - 1);
    let mut taken: Vec<Option<Vec<Option<String>>>> = rows.into_iter().map(Some).collect();
    let page_rows: Vec<Vec<Option<String>>> = order
        .iter()
        .skip(page * page_size)
        .take(page_size)
        .filter_map(|&i| taken[i].take())
        .collect();
    let mut view = serde_json::json!({
        "row_count": total, "matching_rows": matching, "page": page, "pages": pages,
        "truncated": page + 1 < pages, "unknown_sort_columns": unknown,
        "unknown_filter_columns": unknown_filters,
    });
    if let Some(values) = values {
        view["values"] = values;
    }
    // SPEC-0099 v3 behaviour 10: the text view of the shown page.
    if args
        .view
        .as_deref()
        .and_then(ferris_idea_database::grid::ResultView::parse)
        == Some(ferris_idea_database::grid::ResultView::Text)
    {
        let numeric = ferris_idea_database::grid::numeric_columns(columns.len(), &page_rows);
        let refs: Vec<&[Option<String>]> = page_rows.iter().map(Vec::as_slice).collect();
        view["text"] = serde_json::json!(ferris_idea_database::grid::text_view(
            &columns, &refs, &numeric
        ));
    }
    (
        Outcome::ResultSet {
            columns,
            rows: page_rows,
        },
        Some(view),
    )
}

fn statement_json(
    index: usize,
    range: std::ops::Range<usize>,
    outcome: Outcome,
    error_offset: Option<usize>,
    max_rows: usize,
) -> serde_json::Value {
    use serde_json::json;
    match outcome {
        Outcome::ResultSet { columns, rows } => {
            let total = rows.len();
            let rows: Vec<_> = rows.into_iter().take(max_rows).collect();
            json!({
                "statement": index, "start": range.start, "end": range.end,
                "columns": columns, "rows": rows, "row_count": total,
                "truncated": total > max_rows,
            })
        }
        Outcome::UpdateCount(n) => json!({
            "statement": index, "start": range.start, "end": range.end, "update_count": n,
        }),
        Outcome::Error(e) => json!({
            "statement": index, "start": range.start, "end": range.end,
            "error": e.to_string(), "sqlstate": e.sqlstate, "error_offset": error_offset,
        }),
    }
}
