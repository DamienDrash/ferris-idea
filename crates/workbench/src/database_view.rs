//! The Database tool window (`SPEC-0089`): the workspace's connections with their tables, views,
//! columns, keys and indexes, read in the background when a connection is expanded.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ferris_idea_database::{
    ConnectionProfile, KeyringPrompt, PROFILE_FILE, Session, SystemStore, Table, introspect,
    load_profiles, resolve_credentials,
};
use ferris_idea_i18n::{protected, t};
use gpui::{Context, EventEmitter, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use crate::db_tree_model::{Conn, Load, Node, Row};
use crate::icon_images::icon;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::tips::{Tipped, declared};
use crate::workbench_view::c;

/// What the tool window asks the workbench to do.
pub enum DatabaseEvent {
    /// Hide the tool window.
    Hide,
    /// Open the connection dialog for a new connection (`SPEC-0108` behaviour 1).
    NewConnection,
    /// Open the connection dialog for this connection.
    EditConnection(ConnectionProfile),
    /// Open the connection dialog for this store (`SPEC-0310` v5 behaviour 10).
    EditStore(ferris_idea_nosql::StoreProfile),
    /// Remove the connection with this id.
    RemoveConnection(String),
    /// Show the ER diagram of the selection (`SPEC-0111` behaviour 1).
    ShowDiagram,
    /// Rename the selected table or column (`SPEC-0128` behaviour 1).
    Rename(RenameTarget),
    /// Reading the schema of the connection with this id failed: drop what is cached about it
    /// (`SPEC-0089` v3 behaviour 9).
    SchemaFailed(String),
    /// Open the data editor of a table or view (`SPEC-0190` behaviour 2).
    OpenTable(ConnectionProfile, String),
    /// Copy a table to another schema or name (`SPEC-0191` behaviour 1).
    CopyTable(RenameTarget),
    /// A secondary click at this window position: show the tree's context menu (`SPEC-0275`
    /// behaviour 15).
    ContextMenu(gpui::Point<gpui::Pixels>),
    /// The schema of the connection with this id (every connection for `None`) was read again by
    /// Refresh: what the SQL editors cached about it is out of date (D31, `SPEC-0089` v4).
    Refreshed(Option<String>),
    /// Show the definition of this table or view as SQL in a read-only tab (`SPEC-0089` v5
    /// behaviour 11).
    ShowDdl(ConnectionProfile, String),
    /// Show DDL on a routine, trigger or type of the connection's current schema (`SPEC-0089` v13
    /// behaviour 18).
    ShowObjectDdl(ConnectionProfile, ferris_idea_database::SchemaObject),
    /// Open a new console of this connection (`SPEC-0089` v6 behaviour 14).
    NewConsole(ConnectionProfile),
    /// Show a collection, a view or a key of this store (`SPEC-0310` behaviour 15).
    OpenStoreItem(
        ferris_idea_nosql::StoreProfile,
        ferris_idea_nosql::BrowseItem,
    ),
    /// A console for this store (`SPEC-0310` behaviour 11).
    NewStoreConsole(ferris_idea_nosql::StoreProfile),
    /// Show this text in the status bar (`SPEC-0164` v3 behaviour 10).
    Note(String),
    /// Open the connection dialog filled from a data source of the project's `.idea` (`SPEC-0089`
    /// v16 behaviour 28); nothing is saved before the user saves there.
    AddIdeaSource(ferris_idea_database::ConnectionForm),
}

/// A table or column to rename, with what the rename needs to know.
#[derive(Clone)]
pub struct RenameTarget {
    /// The connection.
    pub profile: ConnectionProfile,
    /// Its tables as read (for the analysis of references).
    pub tables: Vec<Table>,
    /// The table.
    pub table: String,
    /// The column, when a column is renamed or its type changed.
    pub column: Option<String>,
    /// What is done (`SPEC-0164`); renaming the table or column by default.
    pub what: ferris_idea_database::Refactoring,
    /// Named constraints of the connection, for derived names (`SPEC-0019` v2); read when the
    /// dialog opens.
    pub constraints: Vec<ferris_idea_database::ConstraintName>,
    /// The schema the connection works in, where a renamed sequence lives (`SPEC-0164` v5
    /// behaviour 8); read when the dialog opens, `None` until then.
    pub home_schema: Option<String>,
}

impl RenameTarget {
    /// What the field starts with: the current name, or the column's current type.
    pub fn current(&self) -> String {
        use ferris_idea_database::Refactoring as R;
        match &self.what {
            R::RenameIndex(n) | R::RenameRoutine(n) | R::RenameSequence(n) => n.clone(),
            R::RenameConstraint { name, .. } => name.clone(),
            R::ChangeType => self
                .tables
                .iter()
                .find(|t| t.name == self.table)
                .and_then(|t| {
                    t.columns
                        .iter()
                        .find(|c| Some(&c.name) == self.column.as_ref())
                })
                .map(|c| c.data_type.clone())
                .unwrap_or_default(),
            R::Rename => self.column.clone().unwrap_or_else(|| self.table.clone()),
        }
    }

    /// The dialog's title, e.g. `Rename column stock.qty`.
    pub fn title(&self) -> String {
        use ferris_idea_database::Refactoring as R;
        let view = (self.tables.iter()).any(|t| t.name == self.table && t.kind == "view");
        let table = self.table.as_str();
        match (&self.what, &self.column) {
            (R::RenameIndex(n), _) => t!("database-rename-index", name = n, table = table),
            (R::RenameRoutine(n), _) => t!("database-rename-routine", name = n),
            (R::RenameSequence(n), _) => t!("database-rename-sequence", name = n),
            (R::RenameConstraint { name, kind }, _) if kind == "foreign key" => {
                t!("database-rename-foreign-key", name = name, table = table)
            }
            (R::RenameConstraint { name, kind }, _) => t!(
                "database-rename-constraint",
                kind = kind,
                name = name,
                table = table
            ),
            (R::ChangeType, Some(c)) => t!("database-change-type", table = table, column = c),
            (R::ChangeType, None) => t!("database-change-type-in", table = table),
            (R::Rename, Some(c)) => t!("database-rename-column", table = table, column = c),
            (R::Rename, None) if view => t!("database-rename-view", table = table),
            (R::Rename, None) => t!("database-rename-table", table = table),
        }
    }
}

/// The toolbar's buttons, in the order they are seen.
const TOOLS: [&str; 9] = [
    "database-new",
    "database-edit",
    "database-refresh",
    "database-ddl",
    "database-console",
    "database-table-data",
    "database-doc",
    "database-filter",
    "database-collapse",
];

/// The button of the empty window.
const ADD_BUTTON: &str = "database-add";

/// The selected row's node and the nodes of the rows it hangs under, nearest first: what the
/// selection follows while rows come and go (`SPEC-0089` v14 behaviour 26).
type Selected = (Node, Vec<Node>);

/// Connections and the state of the tree.
pub struct DatabaseView {
    root: PathBuf,
    conns: Vec<Conn>,
    /// Non-relational stores of `.ferris-idea/stores.toml` (`SPEC-0310`).
    stores: Vec<crate::db_tree_model::StoreConn>,
    /// Why `connections.toml` could not be read, if so.
    problem: Option<String>,
    expanded: HashSet<Node>,
    /// Modification time and length of `connections.toml` and `stores.toml` when last read: a
    /// change by another writer (an agent's `save_connection`) is read within a second
    /// (`SPEC-0089` v18 behaviour 30).
    read_stamp: Vec<Option<(std::time::SystemTime, u64)>>,
    /// The node to select again once its row is back (after [`Self::reload_keeping`] or while its
    /// connection is read again), with the nodes it hangs under, nearest first (`SPEC-0089` v14
    /// behaviour 26).
    keep_selection: Option<Selected>,
    /// The row the user selected (a click, the keys, an action that selects a node); none until
    /// then, so an untouched tree names no connection (`SPEC-0192` v7 behaviour 3b, OBS-0070 G1).
    selected: Option<usize>,
    focus: FocusHandle,
    /// The focus of each button (`SPEC-0089` v20 behaviour 31).
    stops: std::collections::HashMap<&'static str, FocusHandle>,
    /// Delete was pressed once on this connection; a second press removes it.
    removing: Option<String>,
    /// The speed search's text while it is open (`SPEC-0089` v5 behaviour 10).
    search: Option<String>,
    /// Whether connections show only the schemas of their schema filter (v6 behaviour 16).
    filter_schemas: bool,
    /// The quick documentation shown for the selection (v6 behaviour 13).
    doc: Option<Vec<String>>,
    /// The data sources of `.idea/dataSources.xml` not added yet (v16 behaviour 28).
    idea_sources: Vec<ferris_idea_core::IdeaDataSource>,
    /// The permission the connection opened last had for the keyring's prompt (tests).
    asked: KeyringPrompt,
}

impl EventEmitter<DatabaseEvent> for DatabaseView {}

/// What reading a schema gives.
struct ReadSchema {
    /// The tables and views.
    tables: Vec<Table>,
    /// The names of the other schemas.
    others: Vec<String>,
    /// The sequences.
    sequences: Vec<String>,
    /// The routines, triggers and types (`SPEC-0089` v13 behaviour 25).
    objects: Vec<ferris_idea_database::SchemaObject>,
    /// Whether the session was encrypted (`SPEC-0089` v12 behaviour 24); `None` when the server
    /// does not say.
    tls: Option<bool>,
}

/// Reads the tables and views of `profile`'s current schema, the names of its other schemas and
/// its sequences (behaviours 3, 8 and v5 behaviour 12; a failed listing leaves the names out), or
/// the tables and views of schema `other` alone.
/// `keyring` is the permission of the press that asked for it, if one did.
/// Runs on a background thread: it reads the keychain (OBS-0026 L26).
fn read_schema(
    profile: &ConnectionProfile,
    other: Option<&str>,
    keyring: KeyringPrompt,
) -> Result<ReadSchema, String> {
    let credentials =
        resolve_credentials(profile, &SystemStore::asking(keyring)).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let session = Session::connect(profile, &credentials)
            .await
            .map_err(|e| e.to_string())?;
        if other.is_some() {
            let tables = ferris_idea_database::introspect_schema(&session, other)
                .await
                .map_err(|e| e.to_string())?;
            return Ok(ReadSchema {
                tables,
                others: Vec::new(),
                sequences: Vec::new(),
                objects: Vec::new(),
                tls: None,
            });
        }
        let tables = introspect(&session).await.map_err(|e| e.to_string())?;
        let others = ferris_idea_database::list_schemas(&session)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|s| !s.current)
            .map(|s| s.name)
            .collect();
        let sequences = ferris_idea_database::sequences(&session, None)
            .await
            .unwrap_or_default();
        // SPEC-0089 v13 behaviour 25: routines, triggers and types; sequences have their folder.
        let objects = ferris_idea_database::schema_objects(&session, None)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|o| o.kind != "sequence")
            .collect();
        Ok(ReadSchema {
            tables,
            others,
            sequences,
            objects,
            tls: session.encrypted().await,
        })
    })
}

/// The quick documentation of a connection (`SPEC-0089` v6 behaviour 13): system and address,
/// tunnel, SSL mode, options and comment — never a password.
pub fn connection_doc(p: &ConnectionProfile) -> Vec<String> {
    let mut lines = vec![
        t!("database-doc-connection", name = &p.name),
        format!("{} · {}", p.dialect.label(), p.to_url()),
    ];
    if let Some(ssh) = &p.ssh {
        lines.push(t!("database-doc-tunnel", host = ssh.host.to_string()));
    }
    if !p.dialect.file_based() {
        lines.push(t!("conn-ssl", mode = p.ssl.name()));
        // SPEC-0016 v7 behaviour 16: the marker stays while the mode is weaker.
        if let Some(w) = ferris_idea_database::SslWarning::of(p.dialect, p.ssl) {
            lines.push(crate::connection_words::not_checked(&w).into());
        }
    }
    if p.read_only {
        lines.push("Read-only".into());
    }
    if !p.options.auto_commit {
        lines.push(t!("database-doc-manual"));
    }
    if let Some(s) = p.options.query_timeout_secs {
        lines.push(t!("database-doc-timeout", seconds = s.to_string()));
    }
    if p.options.startup_script.is_some() {
        lines.push(if p.options.startup_allowed {
            t!("database-doc-startup")
        } else {
            String::from(protected!("conn-asks-startup-untrusted"))
        });
    }
    if !p.options.schemas.is_empty() {
        lines.push(t!(
            "database-doc-schemas",
            schemas = p.options.schemas.join(", ").to_string()
        ));
    }
    if let Some(c) = &p.comment {
        lines.push(c.clone());
    }
    lines
}

impl DatabaseView {
    /// The tool window for the workspace at `root`.
    pub fn new(root: &Path, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            root: root.to_path_buf(),
            conns: Vec::new(),
            stores: Vec::new(),
            problem: None,
            expanded: HashSet::new(),
            read_stamp: Vec::new(),
            keep_selection: None,
            selected: None,
            focus: cx.focus_handle(),
            stops: TOOLS
                .into_iter()
                .chain([ADD_BUTTON])
                .map(|id| (id, cx.focus_handle()))
                .collect(),
            removing: None,
            search: None,
            filter_schemas: true,
            doc: None,
            idea_sources: Vec::new(),
            asked: KeyringPrompt::default(),
        };
        view.reload();
        view
    }

    /// The quick documentation of the selected table, view or column (`SPEC-0089` v6 behaviour
    /// 13), from what the tree already read: nothing is asked of the database and nothing waits
    /// for a language engine (IMP-0367). For a connection: system, address, comment, options.
    pub fn quick_doc(&self) -> Option<Vec<String>> {
        let rows = self.rows();
        let node = rows.get(self.selected?)?.node.clone()?;
        let conn = self.conns.get(node.conn())?;
        let tables = |load: &Load| match load {
            Load::Loaded(t) => Some(t.clone()),
            _ => None,
        };
        match &node {
            Node::Conn(_) => Some(connection_doc(&conn.profile)),
            Node::Table(_, t) => {
                ferris_idea_database::object_doc(&conn.profile, &tables(&conn.load)?, t, None)
            }
            Node::Column(_, t, c) => {
                ferris_idea_database::object_doc(&conn.profile, &tables(&conn.load)?, t, Some(c))
            }
            Node::SchemaTable(_, s, t) => {
                let load = &conn.schemas.iter().find(|(n, _)| n == s)?.1;
                ferris_idea_database::object_doc(&conn.profile, &tables(load)?, t, None)
            }
            _ => None,
        }
    }

    /// F1 / ⌃J: shows or hides the quick documentation of the selection (v6 behaviour 13).
    pub fn toggle_doc(&mut self, cx: &mut Context<Self>) {
        self.doc = match self.doc.take() {
            Some(_) => None,
            None => Some(
                self.quick_doc()
                    .unwrap_or_else(|| vec![t!("database-doc-none")]),
            ),
        };
        cx.notify();
    }

    /// The shown quick documentation (tests).
    pub fn doc_lines(&self) -> Option<&[String]> {
        self.doc.as_deref()
    }

    /// Collapses every row (v6 behaviour 14).
    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows();
        let conn = self
            .selected
            .and_then(|i| rows.get(i))
            .and_then(|r| r.node.as_ref())
            .map(|n| n.conn());
        self.expanded.clear();
        let shown = self.rows();
        self.selected = conn.and_then(|c| {
            shown
                .iter()
                .position(|r| matches!(r.node, Some(Node::Conn(i)) if i == c))
        });
        self.keep_selection = None;
        self.doc = None;
        cx.notify();
    }

    /// Whether connections show only the schemas of their filter (v6 behaviour 16).
    pub fn filters_schemas(&self) -> bool {
        self.filter_schemas
    }

    /// Switches between the connections' schema filters and all schemas, and reads the schema
    /// lists again (v6 behaviour 16).
    pub fn toggle_schema_filter(&mut self, cx: &mut Context<Self>) {
        self.filter_schemas = !self.filter_schemas;
        self.reload();
        cx.emit(DatabaseEvent::Refreshed(None));
        cx.notify();
    }

    /// The stamps of the files the connections and stores are read from.
    fn files_stamp(&self) -> Vec<Option<(std::time::SystemTime, u64)>> {
        [PROFILE_FILE, ferris_idea_nosql::STORE_FILE]
            .iter()
            .map(|file| {
                std::fs::metadata(self.root.join(file))
                    .ok()
                    .and_then(|m| Some((m.modified().ok()?, m.len())))
            })
            .collect()
    }

    /// Reads the connections again, keeping the open nodes, when `connections.toml` or
    /// `stores.toml` changed since they were read (`SPEC-0089` v18 behaviour 30); `true` then.
    pub fn reload_if_changed(&mut self, cx: &mut Context<Self>) -> bool {
        if self.files_stamp() == self.read_stamp {
            return false;
        }
        self.reload_keeping(cx);
        cx.notify();
        true
    }

    /// Reads `.ferris-idea/connections.toml` again and forgets every loaded schema (behaviour 5).
    pub fn reload(&mut self) {
        self.read_stamp = self.files_stamp();
        match load_profiles(&self.root) {
            Ok(profiles) => {
                self.problem = None;
                self.conns = profiles
                    .into_iter()
                    .map(|profile| Conn {
                        profile,
                        load: Load::NotLoaded,
                        schemas: Vec::new(),
                        sequences: Vec::new(),
                        tls: None,
                        objects: Vec::new(),
                    })
                    .collect();
            }
            Err(e) => {
                self.problem = Some(format!("{PROFILE_FILE}: {e}"));
                self.conns.clear();
            }
        }
        match ferris_idea_nosql::load_stores(&self.root) {
            Ok(stores) => {
                self.stores = stores
                    .into_iter()
                    .map(crate::db_tree_model::StoreConn::new)
                    .collect();
            }
            Err(e) => {
                let text = e.to_string();
                self.problem = Some(match self.problem.take() {
                    Some(p) => format!("{p}; {text}"),
                    None => text,
                });
                self.stores.clear();
            }
        }
        self.read_idea_sources();
        self.expanded.clear();
        self.selected = None;
        self.keep_selection = None;
        self.search = None;
    }

    /// The data sources of the project's `.idea/dataSources.xml` that no connection has yet
    /// (`SPEC-0089` v16 behaviour 28): offered ones and, with their reason, the others. Reading
    /// connects to nothing and never opens the personal `dataSources.local.xml`.
    fn read_idea_sources(&mut self) {
        let profiles: Vec<ConnectionProfile> =
            self.conns.iter().map(|c| c.profile.clone()).collect();
        let root = self.root.clone();
        self.idea_sources = ferris_idea_core::read_idea_data_sources(&root)
            .into_iter()
            .filter(|s| {
                ferris_idea_database::idea_source_form(s).map_or(true, |f| {
                    !ferris_idea_database::is_added(&f, &root, &profiles)
                })
            })
            .collect();
    }

    /// The listed data sources of `.idea` (v16 behaviour 28).
    pub fn idea_sources(&self) -> &[ferris_idea_core::IdeaDataSource] {
        &self.idea_sources
    }

    /// Add… on the data source `name`: asks the workbench to open the connection dialog filled from
    /// it (v16 behaviour 28). A data source that is not offered does nothing.
    pub fn add_idea_source(&mut self, name: &str, cx: &mut Context<Self>) {
        let form = self
            .idea_sources
            .iter()
            .find(|s| s.name == name)
            .and_then(|s| ferris_idea_database::idea_source_form(s).ok());
        if let Some(form) = form {
            cx.emit(DatabaseEvent::AddIdeaSource(form));
        }
    }

    /// [`Self::reload`], keeping the open nodes and the selection (`SPEC-0089` v10 behaviour 22):
    /// Refresh and saving a connection read the file again without collapsing the tree. An open
    /// connection or schema is read again; nodes of a connection that is gone are dropped.
    pub fn reload_keeping(&mut self, cx: &mut Context<Self>) {
        let old_conns: Vec<String> = self.conns.iter().map(|c| c.profile.id.clone()).collect();
        let old_stores: Vec<String> = self.stores.iter().map(|s| s.profile.id.clone()).collect();
        let open: Vec<Node> = self.expanded.iter().cloned().collect();
        let selected = self.selection_path();
        let search = self.search.take();
        self.reload();
        self.search = search;
        let new_conns: Vec<String> = self.conns.iter().map(|c| c.profile.id.clone()).collect();
        let new_stores: Vec<String> = self.stores.iter().map(|s| s.profile.id.clone()).collect();
        let carry = |n: &Node| {
            crate::db_tree_model::carried_over(n, &old_conns, &new_conns, &old_stores, &new_stores)
        };
        let mut open: Vec<Node> = open.iter().filter_map(carry).collect();
        // Connections and schemas first: they are read again, the nodes below show once loaded.
        open.sort_by_key(|n| !matches!(n, Node::Conn(_) | Node::Schema(..)));
        for node in open {
            match node {
                Node::Conn(_) | Node::Schema(..) | Node::Store(..) => self.expand(node, cx),
                other => {
                    self.expanded.insert(other);
                }
            }
        }
        // A parent of a connection that is gone is dropped with it; the connection row stays.
        let selected = selected.and_then(|(node, parents)| {
            Some((carry(&node)?, parents.iter().filter_map(carry).collect()))
        });
        self.reselect(selected, true);
        // Every refresh of the tree tells the SQL editors (SPEC-0089 v11 behaviour 23): until v11
        // the toolbar button refreshed the tree alone and the editors kept the old schema.
        cx.emit(DatabaseEvent::Refreshed(None));
        cx.notify();
    }

    /// What the toolbar's Refresh button runs (`SPEC-0089` v10 behaviour 22, v11 behaviour 23): the
    /// whole tree is read again, keeping it open, and the SQL editors drop their schemas.
    pub fn refresh_from_toolbar(&mut self, cx: &mut Context<Self>) {
        self.reload_keeping(cx);
    }

    /// Selects the node kept by [`Self::reload_keeping`] once its row is there again.
    fn select_kept(&mut self) {
        let kept = self.keep_selection.take();
        self.reselect(kept, true);
    }

    /// The selected row's node with the nodes of the rows it hangs under, nearest first; `None`
    /// without a selection or on a message row.
    fn selection_path(&self) -> Option<Selected> {
        let rows = self.rows();
        let at = self.selected?;
        let row = rows.get(at)?;
        let node = row.node.clone()?;
        let mut depth = row.depth;
        let mut parents = Vec::new();
        for r in rows[..at].iter().rev() {
            if r.depth < depth {
                depth = r.depth;
                parents.extend(r.node.clone());
            }
        }
        Some((node, parents))
    }

    /// Selects `path`'s node again after the rows changed (`SPEC-0089` v14 behaviour 26): the
    /// selection is the node, not the row number it had. While the node has no row, its nearest
    /// parent that has one is selected; with `keep` the node is selected again once its row is back
    /// (a connection being read again), unless the user selects another row first.
    fn reselect(&mut self, path: Option<Selected>, keep: bool) {
        let Some((node, parents)) = path else {
            return;
        };
        let rows = self.rows();
        let at = |n: &Node| rows.iter().position(|r| r.node.as_ref() == Some(n));
        if let Some(i) = at(&node) {
            self.selected = Some(i);
            self.keep_selection = None;
            return;
        }
        self.selected = parents.iter().find_map(at);
        self.keep_selection = keep.then_some((node, parents));
    }

    /// Runs `change`, which adds or removes rows, keeping the selection on its node.
    fn keeping_selection<R>(&mut self, keep: bool, change: impl FnOnce(&mut Self) -> R) -> R {
        let path = self.selection_path();
        let out = change(self);
        if self.keep_selection.is_some() {
            self.select_kept();
        } else {
            self.reselect(path, keep);
        }
        out
    }

    /// The node of the selected row, if the user selected one.
    fn selected_node(&self) -> Option<Node> {
        self.rows().get(self.selected?)?.node.clone()
    }

    /// The profile of the connection the selected row belongs to (the SQL console's connection,
    /// SPEC-0093 behaviour 2).
    pub fn selected_profile(&self) -> Option<ConnectionProfile> {
        let rows = self.rows();
        let conn = rows.get(self.selected?)?.node.as_ref()?.conn();
        self.conns.get(conn).map(|c| c.profile.clone())
    }

    /// The table selected in the tree, if a table row is selected.
    pub fn selected_table(&self) -> Option<String> {
        match self.rows().get(self.selected?)?.node.as_ref()? {
            Node::Table(_, name) => Some(name.clone()),
            _ => None,
        }
    }

    /// The table or column selected in the tree with its connection's schema, if loaded.
    pub fn selected_object(&self) -> Option<RenameTarget> {
        use ferris_idea_database::Refactoring as R;
        // SPEC-0164 v3 behaviour 10: also index, sequence and named foreign key rows.
        let (conn, table, column, what) = match self.selected_node()? {
            Node::Table(i, t) => (i, t, None, R::Rename),
            Node::Column(i, t, c) => (i, t, Some(c), R::Rename),
            Node::Index(i, t, n) => (i, t, None, R::RenameIndex(n)),
            Node::Key(i, t, n) => (
                i,
                t,
                None,
                R::RenameConstraint {
                    name: n,
                    // not-shown: the kind as crates/database names it
                    kind: "foreign key".into(),
                },
            ),
            Node::Sequence(i, n) => (i, String::new(), None, R::RenameSequence(n)),
            _ => return None,
        };
        let c = self.conns.get(conn)?;
        let Load::Loaded(tables) = &c.load else {
            return None;
        };
        Some(RenameTarget {
            profile: c.profile.clone(),
            tables: tables.clone(),
            table,
            column,
            what,
            constraints: Vec::new(),
            home_schema: None,
        })
    }

    /// The selected column as a type change (⌘F6, `SPEC-0164` v3 behaviour 10).
    pub fn selected_type_change(&self) -> Option<RenameTarget> {
        let mut target = self.selected_object()?;
        if target.column.is_none() || target.what != ferris_idea_database::Refactoring::Rename {
            return None;
        }
        target.what = ferris_idea_database::Refactoring::ChangeType;
        Some(target)
    }

    /// ⌘F6 / "Change Column Type…" on a column row; elsewhere the status bar says what it needs.
    pub fn change_type_selected(&mut self, cx: &mut Context<Self>) {
        match self.selected_type_change() {
            Some(target) => cx.emit(DatabaseEvent::Rename(target)),
            None => cx.emit(DatabaseEvent::Note(t!("database-change-type-first"))),
        }
    }

    /// Reads the schema of the connection with `id` again, keeping the tree open (after a rename).
    /// The selection stays on its node: on the connection while it is read, back on the node once
    /// its row is there again, on its nearest parent if it is gone (`SPEC-0089` v14 behaviour 26).
    pub fn refresh_connection(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(i) = self.conns.iter().position(|c| c.profile.id == id) {
            self.keeping_selection(true, |this| {
                this.conns[i].load = Load::NotLoaded;
                this.expand_rows(Node::Conn(i), KeyringPrompt::default(), cx);
            });
        }
    }

    /// After a run whose statements may have changed the schema of connection `id`
    /// (`SPEC-0089` v17 behaviour 29, OBS-0120 X2): a connection the tree has read is read again,
    /// tables, views, sequences, routines and triggers alike, keeping the tree open and the
    /// selection on its node; a connection not read yet stays as it is. Whether it was read again.
    pub fn schema_changed(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let read = self
            .conns
            .iter()
            .any(|c| c.profile.id == id && matches!(c.load, Load::Loaded(_)));
        if read {
            self.refresh_connection(id, cx);
        }
        read
    }

    /// Selects the first visible row named `label` (tests).
    pub fn select_label(&mut self, label: &str, cx: &mut Context<Self>) -> bool {
        match self.rows().iter().position(|r| r.label == label) {
            Some(i) => {
                self.select(i, cx);
                true
            }
            None => false,
        }
    }

    /// Selects the connection or store `name`; false when it is not shown (`SPEC-0108` v16
    /// behaviour 27).
    pub fn select_connection(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        let row = self.rows().iter().position(|r| {
            r.label == name
                && match &r.node {
                    Some(Node::Conn(_)) => true,
                    Some(Node::Store(_, path)) => path.is_empty(),
                    _ => false,
                }
        });
        if let Some(row) = row {
            self.select(row, cx);
        }
        row.is_some()
    }

    /// Whether the connection opened last may have the keyring service ask (tests).
    pub fn may_ask_keyring(&self) -> bool {
        self.asked.is_allowed()
    }

    /// Focus handle of the tree.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Visible rows: depth, name and grey detail — the same rows the window paints, stores
    /// included (`SPEC-0310` behaviour 5).
    pub fn visible(&self) -> Vec<(usize, String, String)> {
        crate::db_tree_model::visible(&self.rows())
    }

    fn rows(&self) -> Vec<Row> {
        crate::db_tree_model::all_rows(&self.conns, &self.stores, &self.expanded)
    }

    /// Reads one level of a store in the background (`SPEC-0310` behaviour 5).
    fn expand_store(
        &mut self,
        i: usize,
        path: Vec<String>,
        keyring: KeyringPrompt,
        cx: &mut Context<Self>,
    ) {
        use crate::db_tree_model::StoreLoad;
        let Some(store) = self.stores.get_mut(i) else {
            return;
        };
        let state = store.levels.entry(path.clone()).or_default();
        if matches!(state, StoreLoad::NotLoaded | StoreLoad::Failed(_)) {
            *state = StoreLoad::Loading;
            let profile = store.profile.clone();
            let read = Self::read_level(profile.clone(), path.clone(), 0, keyring, cx);
            cx.spawn(async move |this, cx| {
                let read = read.await;
                let _ = this.update(cx, |this, cx| {
                    this.keeping_selection(true, |this| {
                        // The list may have been read again meanwhile: only the same store.
                        if let Some(store) = this.stores.iter_mut().find(|s| s.profile == profile) {
                            match read {
                                Ok(level) => store.show(path, level),
                                Err(e) => {
                                    store.levels.insert(path, StoreLoad::Failed(e));
                                }
                            }
                        }
                    });
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Reads a page of a store's level off the UI thread.
    fn read_level(
        profile: ferris_idea_nosql::StoreProfile,
        path: Vec<String>,
        cursor: u64,
        keyring: KeyringPrompt,
        cx: &mut Context<Self>,
    ) -> gpui::Task<Result<ferris_idea_nosql::BrowseLevel, String>> {
        cx.background_spawn(async move {
            let password = profile
                .password(&SystemStore::asking(keyring))
                .map_err(|e| e.to_string())?;
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(ferris_idea_nosql::browse(&profile, password, &path, cursor))
                .map_err(|e| e.to_string())
        })
    }

    /// Reads the next page of a store's level and joins it with the keys shown (`SPEC-0310` v5
    /// behaviour 9); nothing while a page is being read.
    fn load_more(
        &mut self,
        i: usize,
        path: Vec<String>,
        keyring: KeyringPrompt,
        cx: &mut Context<Self>,
    ) {
        use crate::db_tree_model::MoreLoad;
        let Some(store) = self.stores.get_mut(i) else {
            return;
        };
        let profile = store.profile.clone();
        let Some((level, state)) = store.pages.get_mut(&path) else {
            return;
        };
        if *state == MoreLoad::Loading {
            return;
        }
        *state = MoreLoad::Loading;
        let cursor = level.cursor;
        let read = Self::read_level(profile.clone(), path.clone(), cursor, keyring, cx);
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                this.page_read(&profile, path, cursor, read);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Joins the page read from `cursor`. "more…" stays selected while keys are left; after the
    /// last page the last row of the level is selected in its place.
    fn page_read(
        &mut self,
        profile: &ferris_idea_nosql::StoreProfile,
        path: Vec<String>,
        cursor: u64,
        read: Result<ferris_idea_nosql::BrowseLevel, String>,
    ) {
        use crate::db_tree_model::MoreLoad;
        let Some(i) = self.stores.iter().position(|s| s.profile == *profile) else {
            return;
        };
        let on_more = self.selected_node() == Some(Node::StoreMore(i, path.clone()));
        self.keeping_selection(true, |this| {
            let store = &mut this.stores[i];
            // A level read again from its start meanwhile keeps what it shows.
            match store.pages.remove(&path) {
                Some((level, MoreLoad::Loading)) if level.cursor == cursor => match read {
                    Ok(next) => {
                        let joined = level.followed_by(&path, next);
                        store.show(path.clone(), joined);
                    }
                    Err(e) => {
                        store
                            .pages
                            .insert(path.clone(), (level, MoreLoad::Failed(e)));
                    }
                },
                Some(other) => {
                    store.pages.insert(path.clone(), other);
                }
                None => {}
            }
        });
        if on_more && !self.stores[i].pages.contains_key(&path) {
            let last = match self.stores[i].levels.get(&path) {
                Some(crate::db_tree_model::StoreLoad::Loaded(items)) => items.last(),
                _ => None,
            };
            if let Some(node) = last.map(|item| Node::Store(i, item.path.clone())) {
                self.keep_selection = None;
                self.selected = self
                    .rows()
                    .iter()
                    .position(|r| r.node.as_ref() == Some(&node))
                    .or(self.selected);
            }
        }
    }

    /// The store the selected row belongs to.
    pub fn selected_store(&self) -> Option<ferris_idea_nosql::StoreProfile> {
        match self.selected_node()? {
            Node::Store(i, _) | Node::StoreMore(i, _) => {
                self.stores.get(i).map(|s| s.profile.clone())
            }
            _ => None,
        }
    }

    /// Expands `node`; a connection or another schema is read in the background the first time
    /// (behaviours 3 and 8); a retry row reads it again (v3 behaviour 9). The selection stays on
    /// its node (v14 behaviour 26).
    pub fn expand(&mut self, node: Node, cx: &mut Context<Self>) {
        self.expand_asking(node, KeyringPrompt::default(), cx);
    }

    /// [`Self::expand`] after a press: `keyring` is its permission for the keyring service's own
    /// prompt (`SPEC-0008` v11 behaviour 21).
    fn expand_asking(&mut self, node: Node, keyring: KeyringPrompt, cx: &mut Context<Self>) {
        self.keeping_selection(true, |this| this.expand_rows(node, keyring, cx));
    }

    /// [`Self::expand_asking`] without keeping the selection.
    fn expand_rows(&mut self, node: Node, keyring: KeyringPrompt, cx: &mut Context<Self>) {
        self.asked = keyring.clone();
        if let Node::Store(i, path) = &node {
            self.expand_store(*i, path.clone(), keyring, cx);
            self.expanded.insert(node);
            cx.notify();
            return;
        }
        match node {
            Node::StoreMore(i, path) => return self.load_more(i, path, keyring, cx),
            Node::Retry(i) => {
                if let Some(conn) = self.conns.get_mut(i) {
                    conn.load = Load::NotLoaded;
                }
                return self.expand_rows(Node::Conn(i), keyring, cx);
            }
            Node::SchemaRetry(i, name) => {
                if let Some(entry) = self
                    .conns
                    .get_mut(i)
                    .and_then(|c| c.schemas.iter_mut().find(|(n, _)| *n == name))
                {
                    entry.1 = Load::NotLoaded;
                }
                return self.expand_rows(Node::Schema(i, name), keyring, cx);
            }
            _ => {}
        }
        let read = match &node {
            Node::Conn(i) => self
                .conns
                .get_mut(*i)
                .filter(|c| matches!(c.load, Load::NotLoaded | Load::Failed(_)))
                .map(|c| {
                    c.load = Load::Loading;
                    (c.profile.clone(), None)
                }),
            Node::Schema(i, name) => self.conns.get_mut(*i).and_then(|c| {
                let profile = c.profile.clone();
                let entry = c.schemas.iter_mut().find(|(n, _)| n == name)?;
                matches!(entry.1, Load::NotLoaded | Load::Failed(_)).then(|| {
                    entry.1 = Load::Loading;
                    (profile, Some(name.clone()))
                })
            }),
            _ => None,
        };
        if let Some((profile, other)) = read {
            let i = node.conn();
            cx.spawn(async move |this, cx| {
                let schema = other.clone();
                let read = cx
                    .background_spawn(
                        async move { read_schema(&profile, schema.as_deref(), keyring) },
                    )
                    .await;
                let _ = this.update(cx, |this, cx| {
                    // The rows the read adds come before the rows of later connections: the
                    // selected node stays selected, not the row that takes its place (v14
                    // behaviour 26).
                    let chosen = this.selection_path();
                    let Some(conn) = this.conns.get_mut(i) else {
                        return;
                    };
                    let id = conn.profile.id.clone();
                    let failed = read.is_err();
                    match other {
                        None => match read {
                            Ok(ReadSchema {
                                tables,
                                others,
                                sequences,
                                objects,
                                tls,
                            }) => {
                                conn.load = Load::Loaded(tables);
                                conn.sequences = sequences;
                                conn.objects = objects;
                                conn.tls = tls;
                                // SPEC-0089 v6 behaviour 16: the connection's schema filter.
                                let filter = this.filter_schemas;
                                let options = conn.profile.options.clone();
                                conn.schemas = others
                                    .into_iter()
                                    .filter(|n| !filter || options.shows_schema(n))
                                    .map(|n| (n, Load::NotLoaded))
                                    .collect();
                            }
                            Err(e) => conn.load = Load::Failed(e),
                        },
                        Some(name) => {
                            if let Some(entry) = conn.schemas.iter_mut().find(|(n, _)| *n == name) {
                                entry.1 = match read {
                                    Ok(ReadSchema { tables, .. }) => Load::Loaded(tables),
                                    Err(e) => Load::Failed(e),
                                };
                            }
                        }
                    }
                    if failed {
                        cx.emit(DatabaseEvent::SchemaFailed(id));
                    }
                    if this.keep_selection.is_some() {
                        this.select_kept();
                    } else {
                        this.reselect(chosen, true);
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        self.expanded.insert(node);
        cx.notify();
    }

    /// Expands the whole first level of every loaded connection (groups and tables), for checks.
    pub fn expand_all_tables(&mut self, cx: &mut Context<Self>) {
        let mut nodes = Vec::new();
        for (i, conn) in self.conns.iter().enumerate() {
            if let Load::Loaded(tables) = &conn.load {
                nodes.push(Node::Group(i, false));
                nodes.push(Node::Group(i, true));
                for t in tables {
                    nodes.push(Node::Table(i, t.name.clone()));
                    for s in [
                        crate::db_tree_model::Section::Columns,
                        crate::db_tree_model::Section::Keys,
                        crate::db_tree_model::Section::Indexes,
                    ] {
                        nodes.push(Node::Section(i, t.name.clone(), s));
                    }
                }
            }
        }
        self.keeping_selection(true, |this| this.expanded.extend(nodes));
        cx.notify();
    }

    /// The rows as the shared tree behaviour sees them; a retry row expands (reads again).
    fn nav_rows(rows: &[Row]) -> Vec<crate::tree_nav::NavRow> {
        rows.iter()
            .map(|r| {
                let retry = matches!(
                    r.node,
                    Some(Node::Retry(_) | Node::SchemaRetry(..) | Node::StoreMore(..))
                ) || (r.message && matches!(r.node, Some(Node::Store(..))));
                crate::tree_nav::NavRow::new(r.depth, r.has_children || retry, r.expanded)
            })
            .collect()
    }

    /// Carries out a command of the shared tree behaviour (`SPEC-0275` behaviours 8–11).
    /// `keyring` is the permission of the press it came from.
    fn apply(
        &mut self,
        command: crate::tree_nav::TreeCommand,
        keyring: &KeyringPrompt,
        cx: &mut Context<Self>,
    ) {
        use crate::tree_nav::TreeCommand as C;
        let rows = self.rows();
        let node = |i: usize| rows.get(i).and_then(|r| r.node.clone());
        match command {
            C::None => {}
            C::Select(i) => {
                if Some(i) != self.selected {
                    self.removing = None;
                }
                self.selected = Some(i.min(rows.len().saturating_sub(1)));
                self.keep_selection = None;
            }
            C::Expand(i) => {
                if let Some(n) = node(i) {
                    self.expand_asking(n, keyring.clone(), cx);
                }
            }
            // Everything below the row that is read already; what a node reads when it opens
            // comes with the next use (SPEC-0275 v13 behaviour 32).
            C::ExpandFully(i) => {
                crate::tree_nav::fully_expand(
                    self,
                    i,
                    |t| Self::nav_rows(&t.rows()),
                    |t, row| {
                        match t.rows().get(row).and_then(|r| r.node.clone()) {
                            // Further pages only on request (SPEC-0310 v5 behaviour 9).
                            None | Some(Node::StoreMore(..)) => {}
                            Some(n) => t.expand_asking(n, keyring.clone(), cx),
                        }
                    },
                );
            }
            // A selected row inside the collapsed node gives the selection to its nearest
            // shown parent (v14 behaviour 26).
            C::Collapse(i) => {
                if let Some(n) = node(i) {
                    self.keeping_selection(false, |this| this.expanded.remove(&n));
                }
            }
            C::Open(i) => {
                self.selected = Some(i);
                self.keep_selection = None;
                // Enter on a field of a store is not a request to edit the connection.
                if !matches!(node(i), Some(Node::Store(..))) || self.store_item().is_some() {
                    self.properties(cx);
                }
            }
        }
        cx.notify();
    }

    /// What the selected row is, for the context menu.
    pub fn target(&self) -> crate::context_menu::DbTarget {
        use crate::context_menu::DbTarget as T;
        match self.selected_node() {
            None | Some(Node::Retry(_) | Node::SchemaRetry(..)) => T::Nothing,
            Some(Node::Store(_, path)) if path.is_empty() => T::Store,
            Some(Node::Store(..)) if self.store_item().is_some() => T::StoreData,
            Some(Node::Store(..) | Node::StoreMore(..)) => T::StorePart,
            Some(Node::Conn(_)) => T::Connection,
            Some(
                Node::Group(..)
                | Node::Sequences(_)
                | Node::Objects(..)
                | Node::Section(..)
                | Node::Schema(..),
            ) => T::Folder,
            Some(Node::Object(..)) => T::Definition,
            Some(Node::Table(..) | Node::SchemaTable(..)) => T::Table,
            Some(Node::Column(..)) => T::Column,
            Some(Node::Index(..) | Node::Key(..) | Node::Sequence(..)) => T::Object,
        }
    }

    /// The name of the selected row (Copy).
    pub fn selected_label(&self) -> Option<String> {
        self.rows()
            .get(self.selected?)
            .filter(|r| r.node.is_some())
            .map(|r| r.label.clone())
    }

    /// Whether the row labelled `label` is expanded (tests).
    pub fn is_expanded(&self, label: &str) -> bool {
        self.rows().iter().any(|r| r.label == label && r.expanded)
    }

    /// The label of the selected row (tests).
    pub fn selected_row_label(&self) -> Option<String> {
        self.rows().get(self.selected?).map(|r| r.label.clone())
    }

    /// The selected collection, view or key of a store (`SPEC-0310` behaviour 15).
    fn store_item(
        &self,
    ) -> Option<(
        ferris_idea_nosql::StoreProfile,
        ferris_idea_nosql::BrowseItem,
    )> {
        let row = self.rows().into_iter().nth(self.selected?)?;
        let Some(Node::Store(i, path)) = row.node else {
            return None;
        };
        let store = self.stores.get(i)?;
        let item = store
            .levels
            .values()
            .filter_map(|level| match level {
                crate::db_tree_model::StoreLoad::Loaded(items) => Some(items),
                _ => None,
            })
            .flatten()
            // A key may have the name of a group, `a:`.
            .find(|item| item.path == path && item.expandable == row.has_children)
            .filter(|item| matches!(item.kind, "collection" | "view" | "key"))?;
        Some((store.profile.clone(), item.clone()))
    }

    /// Opens the selected collection, view or key; false for any other row.
    fn open_store_item(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((store, item)) = self.store_item() else {
            return false;
        };
        cx.emit(DatabaseEvent::OpenStoreItem(store, item));
        true
    }

    /// F4: a table's data (`SPEC-0190`) or what a store's row holds, else the connection's
    /// properties.
    pub fn properties(&mut self, cx: &mut Context<Self>) {
        if self.open_store_item(cx) {
            return;
        }
        if let (Some(p), Some(t)) = (self.selected_profile(), self.selected_table()) {
            cx.emit(DatabaseEvent::OpenTable(p, t));
        } else {
            self.edit_selected(cx);
        }
    }

    /// The dialog for the connection or store the selected row belongs to.
    pub fn edit_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.selected_profile() {
            cx.emit(DatabaseEvent::EditConnection(p));
        } else if let Some(store) = self.selected_store() {
            cx.emit(DatabaseEvent::EditStore(store));
        }
    }

    /// Show DDL on the selected table or view of a connection's current schema (v5 behaviour 11).
    pub fn show_ddl(&mut self, cx: &mut Context<Self>) {
        if let (Some(p), Some(t)) = (self.selected_profile(), self.selected_table()) {
            cx.emit(DatabaseEvent::ShowDdl(p, t));
        } else if let (Some(p), Some(Node::Object(_, object))) =
            (self.selected_profile(), self.selected_node())
        {
            // SPEC-0089 v13 behaviour 25: a routine's, trigger's or type's definition.
            cx.emit(DatabaseEvent::ShowObjectDdl(p, object));
        }
    }

    /// The speed search's text while it is open (v5 behaviour 10).
    pub fn search_text(&self) -> Option<&str> {
        self.search.as_deref()
    }

    /// Opens, changes or closes (`None`) the speed search; with text the first visible match at or
    /// after the selection is selected (v5 behaviour 10).
    fn set_search(&mut self, query: Option<String>, cx: &mut Context<Self>) {
        if let Some(q) = &query {
            let rows = self.rows();
            let labels = crate::db_tree_model::search_labels(&rows);
            let from = self.selected.unwrap_or(0);
            if let Some(i) = crate::speed_search::first_match(&labels, q, from) {
                self.selected = Some(i);
                self.keep_selection = None;
                self.removing = None;
            }
        }
        self.search = query;
        cx.notify();
    }

    /// Keys while the speed search is open: Escape closes, Backspace edits, ↑/↓ go to the
    /// previous or next match, letters extend it; other keys close it and act as usual. A typed
    /// letter opens it. Whether the key was used.
    fn search_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let k = &event.keystroke;
        let plain = !k.modifiers.control && !k.modifiers.alt && !k.modifiers.platform;
        let current = self.search.clone().unwrap_or_default();
        let typed = k
            .key_char
            .clone()
            .filter(|_| plain)
            .filter(|_| !matches!(k.key.as_str(), "enter" | "tab" | "escape" | "backspace"))
            .filter(|ch| crate::speed_search::types_into(&current, ch));
        let Some(query) = self.search.clone() else {
            return false;
        };
        match k.key.as_str() {
            "escape" if plain => self.set_search(None, cx),
            "backspace" if plain => {
                let mut q = query;
                q.pop();
                self.set_search((!q.is_empty()).then_some(q), cx);
            }
            "up" | "down" if plain && !k.modifiers.shift => {
                let rows = self.rows();
                let labels = crate::db_tree_model::search_labels(&rows);
                let forward = k.key == "down";
                let from = self.selected.unwrap_or(0);
                if let Some(i) = crate::speed_search::step(&labels, &query, from, forward) {
                    self.selected = Some(i);
                    self.keep_selection = None;
                }
                cx.notify();
            }
            // The text itself arrives through the platform's text input (`take_committed`).
            _ if typed.is_some() => return false,
            _ => {
                self.search = None;
                cx.notify();
                return false;
            }
        }
        true
    }

    /// Whether a key types text the speed search takes from the platform's text input
    /// (`SPEC-0004` v7 behaviour 17a): printable, without ⌘/⌃/⌥, none of the search's own keys.
    fn types_text(event: &KeyDownEvent) -> bool {
        let k = &event.keystroke;
        let m = &k.modifiers;
        !matches!(k.key.as_str(), "enter" | "tab" | "escape" | "backspace")
            && crate::committed_text::leave_to_text_input(
                k.key_char.as_deref(),
                m.control || m.alt || m.platform,
            )
    }

    /// Takes text the platform's text input committed: it opens the speed search or extends it
    /// (`SPEC-0004` v7 behaviour 17a, SPEC-0089 v5 behaviour 10).
    pub fn take_committed(&mut self, committed: &str, cx: &mut Context<Self>) {
        let current = self.search.clone().unwrap_or_default();
        if crate::speed_search::types_into(&current, committed) {
            self.set_search(Some(format!("{current}{committed}")), cx);
        }
    }

    /// The typed text of the speed search, if open.
    pub fn speed_search(&self) -> Option<&str> {
        self.search.as_deref()
    }

    /// ⇧F6 on a table or column.
    pub fn rename_selected(&mut self, cx: &mut Context<Self>) {
        match self.selected_object() {
            Some(target) => cx.emit(DatabaseEvent::Rename(target)),
            None => cx.emit(DatabaseEvent::Note(t!("database-rename-first"))),
        }
    }

    /// Reads the selected connection again, or every connection when none is selected.
    pub fn refresh_selected(&mut self, cx: &mut Context<Self>) {
        match self.selected_profile() {
            Some(p) => {
                let id = p.id.clone();
                self.refresh_connection(&id, cx);
                cx.emit(DatabaseEvent::Refreshed(Some(id)));
            }
            // reload_keeping tells the SQL editors (v11 behaviour 23).
            None => self.reload_keeping(cx),
        }
        cx.notify();
    }

    /// Selects visible row `row`.
    pub fn select(&mut self, row: usize, cx: &mut Context<Self>) {
        self.selected = Some(row.min(self.rows().len().saturating_sub(1)));
        self.keep_selection = None;
        self.removing = None;
        cx.notify();
    }

    /// Whether Delete was pressed once on the selected connection.
    pub fn removing(&self) -> Option<&str> {
        self.removing.as_deref()
    }

    /// Delete on a connection asks first; a second Delete removes it (`SPEC-0108` behaviour 5).
    pub fn remove_selected(&mut self, cx: &mut Context<Self>) {
        // Of a store only its own row: below it Delete would look like deleting a key or a
        // collection (SPEC-0310 behaviour 10).
        let store = match self.selected_node() {
            Some(Node::Store(i, path)) if path.is_empty() => self.stores.get(i),
            _ => None,
        };
        let profile = self.selected_profile().map(|p| p.id);
        let Some(id) = profile.or_else(|| store.map(|s| s.profile.id.clone())) else {
            return;
        };
        if self.removing.as_deref() == Some(id.as_str()) {
            self.removing = None;
            cx.emit(DatabaseEvent::RemoveConnection(id));
        } else {
            self.removing = Some(id);
        }
        cx.notify();
    }

    /// ↑/↓ select, →/Enter expand, ← collapse, Escape hides (behaviour 2); ⌘N (Ctrl+N) adds a
    /// connection, F4 edits the selected one (or opens a selected table's data, `SPEC-0190`), F5
    /// copies a table (`SPEC-0191`), Delete removes a connection (`SPEC-0108` behaviour 1).
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let cmd = if cfg!(target_os = "macos") {
            k.modifiers.platform
        } else {
            k.modifiers.control
        };
        // Speed search (SPEC-0089 v5 behaviour 10).
        if self.search_key(event, cx) {
            cx.stop_propagation();
            return;
        }
        let m = &k.modifiers;
        if k.key == "tab" && !(m.control || m.alt || m.platform) {
            self.tab(None, m.shift, window, cx);
            cx.stop_propagation();
            return;
        }
        // Typed text goes to the text input, which hands it to the speed search.
        if Self::types_text(event) {
            return;
        }
        // With more keys held it is another chord, of the keymap (v21 behaviour 33).
        let only_cmd = cmd && !m.shift && !m.alt && !(m.control && m.platform);
        if only_cmd && k.key == "n" {
            cx.emit(DatabaseEvent::NewConnection);
            cx.stop_propagation();
            return;
        }
        // ⌥⇧⌘U (Ctrl+Alt+Shift+U) draws the selection as an ER diagram (SPEC-0111 behaviour 1).
        if cmd && k.modifiers.alt && k.modifiers.shift && k.key.eq_ignore_ascii_case("u") {
            cx.emit(DatabaseEvent::ShowDiagram);
            cx.stop_propagation();
            return;
        }
        // ⇧F6 renames the selected table or column (SPEC-0128 behaviour 1).
        if k.modifiers.shift && !cmd && !k.modifiers.alt && k.key == "f6" {
            self.rename_selected(cx);
            cx.stop_propagation();
            return;
        }
        // ⌘F6 (Ctrl+F6) changes the selected column's type (SPEC-0164 v3 behaviour 10).
        if only_cmd && k.key == "f6" {
            self.change_type_selected(cx);
            cx.stop_propagation();
            return;
        }
        // F1 or ⌃J shows the quick documentation of the selection (SPEC-0089 v6 behaviour 13).
        let plain_f1 = k.key == "f1"
            && !k.modifiers.control
            && !k.modifiers.alt
            && !k.modifiers.shift
            && !k.modifiers.platform;
        let ctrl_j = k.key == "j"
            && k.modifiers.control
            && !k.modifiers.alt
            && !k.modifiers.shift
            && !k.modifiers.platform;
        if plain_f1 || ctrl_j {
            self.toggle_doc(cx);
            cx.stop_propagation();
            return;
        }
        if k.key == "escape" && self.doc.is_some() {
            self.doc = None;
            cx.notify();
            cx.stop_propagation();
            return;
        }
        // ⌘↓ (Ctrl+↓) opens like F4 (SPEC-0275 behaviour 10).
        if only_cmd && k.key == "down" {
            self.properties(cx);
            cx.stop_propagation();
            return;
        }
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform || k.modifiers.shift {
            return;
        }
        if k.key != "delete" && k.key != "backspace" {
            self.removing = None;
        }
        match k.key.as_str() {
            // F4 opens a table's data (SPEC-0190 behaviour 2), else edits the connection.
            "f4" => {
                self.properties(cx);
                cx.stop_propagation();
                return;
            }
            // F5 copies the selected table (SPEC-0191 behaviour 1).
            "f5" => {
                if let Some(target) = self.selected_object().filter(|t| t.column.is_none()) {
                    cx.emit(DatabaseEvent::CopyTable(target));
                }
                cx.stop_propagation();
                return;
            }
            "delete" | "backspace" => {
                self.remove_selected(cx);
                cx.stop_propagation();
                return;
            }
            _ => {}
        }
        if k.key == "escape" {
            cx.emit(DatabaseEvent::Hide);
            cx.stop_propagation();
            return;
        }
        // The shared tree keys (SPEC-0275 behaviour 10).
        // Expanding and collapsing are the keymap's actions (SPEC-0275 v13 behaviour 32).
        let Some(key) = crate::keymaps::tree_action_key(k)
            .or_else(|| crate::tree_nav::tree_key(&k.key, false, false))
        else {
            return;
        };
        let rows = self.rows();
        // Without a selected row the key starts at the first row (SPEC-0192 v7 behaviour 3b).
        let keyring = crate::keyring_press::of_key(event);
        for command in crate::tree_nav::on_key_from(&Self::nav_rows(&rows), self.selected, key) {
            self.apply(command, &keyring, cx);
        }
        cx.stop_propagation();
    }
}

impl DatabaseView {
    /// New, Edit, Refresh and the others before Options in the shared header (SPEC-0061 v5
    /// behaviour 18, SPEC-0089 v5 behaviour 11, v6 behaviour 14); each is reached with Tab and the
    /// arrows too (v20 behaviour 31).
    pub fn header_toolbar(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let link = c(Palette::current().link);
        let filters = self.filter_schemas;
        let faces: [(
            &'static ferris_idea_ui::tooltip::Control,
            Semantics,
            gpui::Div,
        ); 9] = [
            (
                declared!(DATABASE_TOOLBAR, "database-new"),
                quiet_button(t!("database-new")),
                div().child("+"),
            ),
            (
                declared!(DATABASE_TOOLBAR, "database-edit"),
                // It only opens the dialog; saving there is the person's.
                quiet_button(t!("database-edit")),
                div().child("✎"),
            ),
            (
                declared!(DATABASE_TOOLBAR, "database-refresh"),
                reserved_button(t!("database-refresh")),
                div().child(icon("general/refresh")),
            ),
            (
                declared!(DATABASE_TOOLBAR, "database-ddl"),
                reserved_button(t!("database-show-ddl")),
                div().text_xs().child("DDL"),
            ),
            (
                // A console runs SQL on the connection: the person's (SPEC-0319 v10 behaviour 56b).
                declared!(DATABASE_TOOLBAR, "database-console"),
                reserved_button(t!("database-console")),
                div().text_xs().child("SQL"),
            ),
            (
                // The table's rows are the database's content (SPEC-0319 v10 behaviour 56b).
                declared!(DATABASE_TOOLBAR, "database-table-data"),
                reserved_button(t!("database-table-data")),
                div().child(icon("nodes/dataTables")),
            ),
            (
                declared!(DATABASE_TOOLBAR, "database-doc"),
                quiet_button(t!("database-doc")),
                div().text_xs().child("?"),
            ),
            (
                declared!(DATABASE_TOOLBAR, "database-filter"),
                quiet_button(t!("database-filter")),
                div()
                    .text_xs()
                    .when(filters, |d| d.text_color(link))
                    .child("▽"),
            ),
            (
                declared!(DATABASE_TOOLBAR, "database-collapse"),
                quiet_button(t!("database-collapse-all")),
                div().child(icon("general/collapseAll")),
            ),
        ];
        faces
            .into_iter()
            .map(|(control, semantics, face)| {
                let button = crate::metrics::header_button(control.name)
                    .tip(control)
                    .child(face);
                self.stop(button, control.name, semantics, window, cx)
                    .into_any_element()
            })
            .collect()
    }

    /// Makes `el` the button `id`: named, framed while it has the focus, pressed by a click, Enter
    /// or Space. A click leaves the focus where it is.
    fn stop(
        &self,
        el: gpui::Stateful<gpui::Div>,
        id: &'static str,
        semantics: Semantics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let focus = &self.stops[id];
        let focused = focus.is_focused(window);
        el.relative()
            .track_focus(focus)
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                window.prevent_default()
            })
            .semantics(
                semantics
                    .test_id(id)
                    .focused(focused)
                    .action(AxAction::Click),
            )
            .when(focused, |d| {
                d.border_2().border_color(c(Palette::current().accent))
            })
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                this.on_stop_key(id, e, window, cx)
            }))
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| this.press(id, cx)))
    }

    /// Does what the button `id` is for, pressed by mouse or key.
    fn press(&mut self, id: &str, cx: &mut Context<Self>) {
        match id {
            "database-new" | ADD_BUTTON => cx.emit(DatabaseEvent::NewConnection),
            "database-edit" => self.edit_selected(cx),
            "database-refresh" => self.refresh_from_toolbar(cx),
            "database-ddl" => self.show_ddl(cx),
            "database-console" => {
                if let Some(p) = self.selected_profile() {
                    cx.emit(DatabaseEvent::NewConsole(p));
                } else if let Some(s) = self.selected_store() {
                    cx.emit(DatabaseEvent::NewStoreConsole(s));
                }
            }
            "database-table-data" => {
                if let (Some(p), Some(t)) = (self.selected_profile(), self.selected_table()) {
                    cx.emit(DatabaseEvent::OpenTable(p, t));
                } else {
                    self.open_store_item(cx);
                }
            }
            "database-doc" => self.toggle_doc(cx),
            "database-filter" => self.toggle_schema_filter(cx),
            "database-collapse" => self.collapse_all(cx),
            _ => {}
        }
    }

    /// Whether there is no connection, no store and nothing to say about their files.
    fn is_empty(&self) -> bool {
        self.problem.is_none() && self.conns.is_empty() && self.stores.is_empty()
    }

    /// What gets the focus when the window is opened or activated: the tree, in an empty window its
    /// "New Data Source…" button (`SPEC-0089` v20 behaviour 31).
    pub fn entry_focus(&self) -> FocusHandle {
        if self.is_empty() {
            self.stops[ADD_BUTTON].clone()
        } else {
            self.focus.clone()
        }
    }

    /// The button that has the focus.
    pub fn focused_button(&self, window: &Window) -> Option<&'static str> {
        let mut ids = TOOLS.into_iter().chain([ADD_BUTTON]);
        ids.find(|id| self.stops[id].is_focused(window))
    }

    /// Tab and Shift+Tab go round the toolbar's buttons and the tree or the button of the empty
    /// window; from the tree `from` is `None`.
    fn tab(&self, from: Option<&str>, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.is_empty().then_some(ADD_BUTTON);
        let stops: Vec<Option<&str>> = TOOLS.into_iter().map(Some).chain([last]).collect();
        let n = stops.len();
        let at = stops.iter().position(|s| *s == from).unwrap_or(n - 1);
        let next = stops[(at + if back { n - 1 } else { 1 }) % n];
        window.focus(next.map_or(&self.focus, |id| &self.stops[id]), cx);
        cx.notify();
    }

    fn on_stop_key(
        &mut self,
        id: &'static str,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &event.keystroke;
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return;
        }
        match k.key.as_str() {
            "tab" => self.tab(Some(id), k.modifiers.shift, window, cx),
            "right" if id != ADD_BUTTON => self.tab(Some(id), false, window, cx),
            "left" if id != ADD_BUTTON => self.tab(Some(id), true, window, cx),
            // A held key presses once.
            "enter" | "space" if !event.is_held => self.press(id, cx),
            "enter" | "space" => {}
            "down" | "escape" if id != ADD_BUTTON => window.focus(&self.entry_focus(), cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

crate::committed_text::committed_text_input!(DatabaseView, take_committed);

/// A button that reaches the database's content, reserved for the person (`SPEC-0319` v10
/// behaviour 56b).
fn reserved_button(name: String) -> Semantics {
    Semantics::new(Role::Button)
        .name(name)
        .reserved(Reserved::Database)
}

/// A button that changes nothing outside the window.
fn quiet_button(name: String) -> Semantics {
    Semantics::new(Role::Button)
        .name(name)
        .effects(&[Effect::None])
}

/// A row of the Database tree for the UI driver (`SPEC-0319` v10 behaviour 56b): a click selects
/// it (no effect outside the window); opening it — a double click — connects, reads the database
/// or opens a table's data, which is the person's, except for the Tables and Views folders of a
/// connection that is open already.
fn row_semantics(row: &Row, selected: bool) -> Semantics {
    let s = Semantics::new(Role::TreeItem)
        .name(row.label.clone())
        .test_id(format!("db-row-{}", row.test_name()))
        .selected(selected)
        // The panel has the focus; ↑ and ↓ move between its rows.
        .announced(selected)
        .action(AxAction::Click)
        .effects(&[Effect::None]);
    let s = if row.has_children {
        s.expanded(row.expanded)
    } else {
        s
    };
    if matches!(row.node, Some(Node::Group(..))) {
        s
    } else if matches!(row.node, Some(Node::StoreMore(..))) {
        // One click reads the next page.
        s.reserved(Reserved::Database)
    } else {
        s.opens_reserved(Reserved::Database)
    }
}

/// The expand arrow of a row: collapsing changes nothing outside the window; expanding a node
/// other than a connection's Tables or Views folder connects or reads the database, the person's
/// (`SPEC-0319` v10 behaviour 56b).
fn arrow_semantics(row: &Row) -> Semantics {
    let s = Semantics::new(Role::Button)
        .name(if row.expanded {
            t!("database-collapse")
        } else {
            t!("database-expand")
        })
        .test_id(format!("db-arrow-{}", row.test_name()))
        .action(AxAction::Click)
        .effects(&[Effect::None]);
    if row.expanded || matches!(row.node, Some(Node::Group(..))) {
        s
    } else {
        s.reserved(Reserved::Database)
    }
}

impl Render for DatabaseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let focused = self.focus.contains_focused(window, cx);
        // The quick documentation follows the selection while it is open (v6 behaviour 13).
        if self.doc.is_some() {
            self.doc = Some(
                self.quick_doc()
                    .unwrap_or_else(|| vec![t!("database-doc-none")]),
            );
        }
        let doc = self.doc.clone();
        let colors: Vec<Option<u32>> = self
            .conns
            .iter()
            .map(|c| c.profile.color.map(|c| c.rgb()))
            .collect();
        let rows = self.rows();
        let nav = std::rc::Rc::new(Self::nav_rows(&rows));
        let selected = self.selected;
        // Speed search (v5 behaviour 10): the typed text, in the error colour without a match.
        let search = self.search.clone();
        let found = search.as_ref().is_some_and(|q| {
            crate::speed_search::first_match(&crate::db_tree_model::search_labels(&rows), q, 0)
                .is_some()
        });
        let hit_bg = gpui::rgb(
            p.scheme_background("TEXT_SEARCH_RESULT_ATTRIBUTES")
                .unwrap_or(p.selection),
        );
        let empty = if let Some(id) = &self.removing {
            Some(String::from(protected!(
                "conn-asks-remove-again",
                connection = id.to_string()
            )))
        } else {
            self.problem.clone()
        };
        // The button of the empty window goes with the first connection; its focus goes to the tree.
        if !self.is_empty() && self.stops[ADD_BUTTON].is_focused(window) {
            let tree = self.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&tree, cx));
        }
        let add = self.is_empty().then(|| {
            let words = t!("empty-database-new");
            let button = div()
                .id(ADD_BUTTON)
                .px_3()
                .py_1()
                .rounded(px(4.))
                .border_1()
                .border_color(c(p.popup_border))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(words.clone());
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(t!("empty-database"))
                .child(self.stop(button, ADD_BUTTON, quiet_button(words.clone()), window, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .whitespace_normal()
                        .child(t!("empty-database-file", file = PROFILE_FILE)),
                )
        });
        // Without a selected row nothing else shows that the tree has the keys.
        let frame = self.focus.is_focused(window) && self.selected.is_none();
        div()
            .id("database-panel")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::on_key))
            .when(frame, |d| d.border_1().border_color(c(p.focus)))
            // Typed text from the text input (`SPEC-0004` v7 behaviour 17a).
            .relative()
            // Every key in the panel may reach the database: Enter, F4 and ⌘↓ open a table's data
            // or connect, F5, ⇧F6, ⌘F6 and Delete copy, rename, change or drop, letters search
            // rows that a later key opens. Keys here are the person's (SPEC-0319 v10 behaviour
            // 56b); a click on a row selects it.
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("database-panel"))
                    .test_id("database-panel")
                    .focused(focused)
                    .effects(&[Effect::None])
                    .reserved(Reserved::Database),
            )
            .child(crate::committed_text::input_area(&self.focus, cx.entity()))
            // Title and toolbar are in the shared header (SPEC-0061 v5 behaviour 18).
            .children(search.clone().map(|text| {
                div()
                    .id("database-speed-search")
                    .tip(declared!(DATABASE_TOOLBAR, "database-speed-search"))
                    .mx_2()
                    .my_1()
                    .px_2()
                    .py_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(p.focus))
                    .child(icon("general/search"))
                    .child(
                        div()
                            .when(!found, |d| d.text_color(c(p.error_text)))
                            .child(text),
                    )
            }))
            .children(empty.map(|text| {
                div()
                    .px_3()
                    .py_2()
                    .text_color(c(p.ui_muted))
                    .whitespace_normal()
                    .child(text)
            }))
            .children(add)
            // SPEC-0089 v6 behaviour 13: quick documentation of the selection.
            .children(doc.map(|lines| {
                div()
                    .id("database-doc-panel")
                    .mx_2()
                    .my_1()
                    .p_2()
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(p.popup_border))
                    .bg(c(p.popup))
                    .text_xs()
                    .flex()
                    .flex_col()
                    .children(lines.into_iter().enumerate().map(|(i, l)| {
                        div()
                            .when(i == 0, |d| d.font_weight(gpui::FontWeight::SEMIBOLD))
                            .whitespace_normal()
                            .child(l)
                    }))
            }))
            .child(
                crate::mouse::on_secondary_click(
                    div().id("database-tree"),
                    cx.listener(|this, e: &gpui::MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.emit(DatabaseEvent::ContextMenu(e.position));
                    }),
                )
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_1()
                .children(rows.into_iter().enumerate().map(|(i, row)| {
                    let (nav, arrow_nav) = (nav.clone(), nav.clone());
                    let chevron = if !row.has_children {
                        None
                    } else if row.expanded {
                        Some("general/chevronDown")
                    } else {
                        Some("general/chevronRight")
                    };
                    let node = row.node.clone();
                    let on = Some(i) == selected;
                    // The matched part of the name on the search-hit background (v5 behaviour 10).
                    let mark = search
                        .as_deref()
                        .filter(|_| !row.message)
                        .and_then(|q| crate::speed_search::match_range(&row.label, q));
                    let name =
                        gpui::StyledText::new(row.label.clone()).with_highlights(mark.map(|r| {
                            (
                                r,
                                gpui::HighlightStyle {
                                    color: Some(c(p.link)),
                                    background_color: Some(hit_bg.into()),
                                    ..Default::default()
                                },
                            )
                        }));
                    div()
                        .id(("database-row", i))
                        .when(!row.message, |d| d.h(px(24.)).whitespace_nowrap())
                        .when(row.message, |d| d.min_h(px(24.)).py_1().whitespace_normal())
                        .flex()
                        .items_center()
                        .gap_1()
                        .pl(px(crate::metrics::tree_indent(row.depth)))
                        .pr_2()
                        .rounded(px(4.))
                        .overflow_hidden()
                        .when(on, |d| d.bg(c(p.tree_selection)))
                        .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                        .relative()
                        .children(crate::hit_targets::mark(format!(
                            "db-row-{}",
                            row.test_name()
                        )))
                        .semantics(row_semantics(&row, on))
                        .child(match chevron {
                            // One click on the arrow toggles (SPEC-0275 behaviour 8).
                            Some(key) => div()
                                .id(("database-arrow", i))
                                .flex_none()
                                .relative()
                                .children(crate::hit_targets::mark(format!(
                                    "db-arrow-{}",
                                    row.test_name()
                                )))
                                .semantics(arrow_semantics(&row))
                                .child(icon(key))
                                .on_click(cx.listener(
                                    move |this, e: &gpui::ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        window.focus(&this.focus, cx);
                                        let keyring = crate::keyring_press::of_click(e);
                                        for c in crate::tree_nav::on_click(&arrow_nav, i, true, 1) {
                                            this.apply(c, &keyring, cx);
                                        }
                                    },
                                ))
                                .into_any_element(),
                            None => div().w(px(16.)).flex_none().into_any_element(),
                        })
                        .when(!row.icon.is_empty(), |d| {
                            d.child(div().flex_none().child(icon(row.icon)))
                        })
                        // SPEC-0108 v4 behaviour 9: the connection's colour.
                        .when_some(
                            match &row.node {
                                Some(Node::Conn(ci)) => colors.get(*ci).copied().flatten(),
                                _ => None,
                            },
                            |d, rgb| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .size(px(8.))
                                        .rounded(px(4.))
                                        .bg(gpui::rgb(rgb)),
                                )
                            },
                        )
                        // Names keep their room; long names and details end in "…"
                        // (SPEC-0089 v2).
                        .child(
                            div()
                                .flex_shrink_1()
                                .min_w_0()
                                .when(!row.message, |d| d.text_ellipsis())
                                .when(row.message, |d| d.text_color(c(p.ui_muted)))
                                .child(name),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_ellipsis()
                                .text_color(c(if on { p.ui_muted } else { p.ui_dim }))
                                .child(row.detail.clone()),
                        )
                        .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                            window.focus(&this.focus, cx);
                            let clicks = e.click_count().min(2);
                            let keyring = crate::keyring_press::of_click(e);
                            for c in crate::tree_nav::on_click(&nav, i, false, clicks) {
                                // A double click on a table opens its data (SPEC-0190), on a
                                // collection its documents (SPEC-0310 behaviour 15).
                                let c = match (c, &node) {
                                    (
                                        crate::tree_nav::TreeCommand::Expand(_)
                                        | crate::tree_nav::TreeCommand::Collapse(_),
                                        Some(Node::Table(..)),
                                    ) => crate::tree_nav::TreeCommand::Open(i),
                                    (
                                        crate::tree_nav::TreeCommand::Expand(_)
                                        | crate::tree_nav::TreeCommand::Collapse(_),
                                        Some(Node::Store(..)),
                                    ) if this.selected == Some(i)
                                        && this.store_item().is_some() =>
                                    {
                                        crate::tree_nav::TreeCommand::Open(i)
                                    }
                                    (c, _) => c,
                                };
                                this.apply(c, &keyring, cx);
                            }
                            // One click on "more…" reads the next page (SPEC-0310 v5 behaviour 9).
                            if let (1, Some(more @ Node::StoreMore(..))) = (clicks, &node) {
                                this.expand_asking(more.clone(), keyring, cx);
                            }
                        }))
                        .map(|d| {
                            crate::mouse::on_row_menu(
                                d,
                                on,
                                &self.focus,
                                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                                    window.focus(&this.focus, cx);
                                    // On the selected row a pending Delete stays, so its second
                                    // "Delete…" can come from the menu too.
                                    if this.selected != Some(i) {
                                        this.select(i, cx);
                                    }
                                    cx.emit(DatabaseEvent::ContextMenu(e.position));
                                }),
                            )
                        })
                })),
            )
            // SPEC-0089 v16 behaviour 28: data sources of the project's `.idea`, not added yet.
            .when(!self.idea_sources.is_empty(), |d| {
                d.child(
                    div()
                        .id("database-idea-sources")
                        .flex_none()
                        .max_h(px(200.))
                        .overflow_y_scroll()
                        .border_t_1()
                        .border_color(c(p.popup_border))
                        .px_2()
                        .py_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .child(t!("database-from-idea")),
                        )
                        .children(self.idea_sources.iter().enumerate().map(|(i, s)| {
                            let kind = s.kind.clone().unwrap_or_default();
                            let detail = if let Some(reason) = &s.reason {
                                reason.clone()
                            } else if let Some(file) = &s.file {
                                format!("{kind} · {file}")
                            } else {
                                let port = s.port.map(|p| format!(":{p}")).unwrap_or_default();
                                let db = s
                                    .database
                                    .as_ref()
                                    .map(|d| format!("/{d}"))
                                    .unwrap_or_default();
                                format!("{kind} · {}{port}{db}", s.host.clone().unwrap_or_default())
                            };
                            let name = s.name.clone();
                            div()
                                .id(("database-idea-source", i))
                                .h(px(24.))
                                .flex()
                                .items_center()
                                .gap_2()
                                .overflow_hidden()
                                .child(div().flex_none().child(s.name.clone()))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_color(c(if s.offered() {
                                            p.ui_dim
                                        } else {
                                            p.ui_muted
                                        }))
                                        .child(detail),
                                )
                                .when(s.offered(), |d| {
                                    d.child(
                                        div()
                                            .id(("database-idea-source-add", i))
                                            .flex_none()
                                            .px_2()
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(c(p.popup_border))
                                            .hover(|s| s.bg(c(p.tree_hover)))
                                            .child(t!("database-add"))
                                            .on_click(cx.listener(
                                                move |this, _: &gpui::ClickEvent, _, cx| {
                                                    this.add_idea_source(&name, cx)
                                                },
                                            )),
                                    )
                                })
                        })),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0016 v7 AK-20: the details keep the marker while the mode is weaker.
    #[test]
    fn the_details_name_what_a_weaker_mode_does_not_check() {
        let weak =
            ConnectionProfile::from_url("p", "postgresql://u@db.example/shop?sslmode=require")
                .unwrap();
        let lines = connection_doc(&weak);
        assert!(lines.contains(&"SSL: require".to_owned()), "{lines:?}");
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Not checked: the server's certificate is not verified")),
            "{lines:?}"
        );
        let strong =
            ConnectionProfile::from_url("p", "postgresql://u@db.example/shop?sslmode=verify-full")
                .unwrap();
        assert!(
            !connection_doc(&strong)
                .iter()
                .any(|l| l.starts_with("Not checked")),
        );
    }
}
