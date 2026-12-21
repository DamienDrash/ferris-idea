//! The knowledge graph tools `knowledge_get`, `knowledge_neighbours`, `knowledge_path`,
//! `knowledge_holding`, `knowledge_write`, `knowledge_retract` and `knowledge_import`
//! (`SPEC-0372` behaviours 19–26f and 29, ROADMAP M14.1 and M14.2) over `ferris_idea_core::knowledge`. The graph lives beside the grant
//! file; agents write `inferred` or `untrusted` with required provenance, never `confirmed`, and
//! never purge. Their own tool router and rows of the shared tables: `build.rs` finds them
//! (ADR-0035).

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::Grant;
use ferris_idea_core::knowledge::model::MAX_ACTOR;
use ferris_idea_core::knowledge::query::known_version;
use ferris_idea_core::knowledge::{
    self as knowledge, Actor, ActorKind, Direction, EdgeKind, Fact, KnowledgeStore, Level,
    NodeKind, PathOptions, State, View, Writer, knowledge_file,
};

use crate::effects::{Change, Dry, ToolEffect, WRITE, tool};
use crate::memory::has_secret;
use crate::{CALL, IdeServer, json_result, unix_time};

/// The rows of the knowledge tools in the effects table (`SPEC-0053` v8 behaviour 13). The
/// writing tools change only the private graph file in the user's settings folder, never a file
/// of the workspace, so they have no entry in the open-files lists.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("knowledge_get", &[], Dry::None, &[], &[]),
    tool("knowledge_holding", &[], Dry::None, &[], &[]),
    tool("knowledge_import", &[Change::Settings], Dry::DryRun(true), &[], &[WRITE]),
    tool("knowledge_neighbours", &[], Dry::None, &[], &[]),
    tool("knowledge_path", &[], Dry::None, &[], &[]),
    tool("knowledge_retract", &[Change::Settings], Dry::DryRun(true), &[], &[WRITE]),
    tool("knowledge_write", &[Change::Settings], Dry::DryRun(true), &[], &[WRITE]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("knowledge_get", crate::groups::Group::Ide),
    ("knowledge_holding", crate::groups::Group::Ide),
    ("knowledge_import", crate::groups::Group::Ide),
    ("knowledge_neighbours", crate::groups::Group::Ide),
    ("knowledge_path", crate::groups::Group::Ide),
    ("knowledge_retract", crate::groups::Group::Ide),
    ("knowledge_write", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("knowledge_get", &[crate::untrusted::Source::Records]),
    ("knowledge_holding", &[crate::untrusted::Source::Records]),
    ("knowledge_import", &[crate::untrusted::Source::Files]),
    ("knowledge_neighbours", &[crate::untrusted::Source::Records]),
    ("knowledge_path", &[crate::untrusted::Source::Records]),
    ("knowledge_retract", &[]),
    ("knowledge_write", &[]),
];

/// Arguments of `knowledge_get`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeGetArgs {
    /// `n<k>` or `e<k>`.
    pub id: Option<String>,
    /// Node kind.
    pub kind: Option<String>,
    /// Node key.
    pub key: Option<String>,
    /// As known at this time (Unix seconds).
    pub known_at: Option<u64>,
    /// Add the previous versions.
    pub history: Option<bool>,
}

/// Arguments of `knowledge_neighbours`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeNeighboursArgs {
    /// The node `n<k>`.
    pub id: String,
    /// out, in or both (default).
    pub direction: Option<String>,
    /// Only these edge kinds.
    pub edge_kinds: Option<Vec<String>>,
    /// 1 to 1000 (default 100).
    pub limit: Option<usize>,
    /// Records holding at this time (Unix seconds, default now).
    pub at: Option<u64>,
    /// As known at this time.
    pub known_at: Option<u64>,
    /// untrusted (default), inferred, checked or confirmed.
    pub min_trust: Option<String>,
}

/// Arguments of `knowledge_path`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgePathArgs {
    /// The start node.
    pub from: String,
    /// The end node.
    pub to: String,
    /// Follow edges only forwards.
    pub directed: Option<bool>,
    /// Only these edge kinds.
    pub edge_kinds: Option<Vec<String>>,
    /// 1 to 8 (default 4).
    pub max_hops: Option<usize>,
    /// Records holding at this time (Unix seconds, default now).
    pub at: Option<u64>,
    /// As known at this time.
    pub known_at: Option<u64>,
    /// untrusted (default), inferred, checked or confirmed.
    pub min_trust: Option<String>,
}

/// Arguments of `knowledge_holding`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeHoldingArgs {
    /// Only these node kinds; edges always come.
    pub node_kinds: Option<Vec<String>>,
    /// 1 to 5000 (default 200).
    pub limit: Option<usize>,
    /// Records to skip.
    pub offset: Option<usize>,
    /// Records holding at this time (Unix seconds, default now).
    pub at: Option<u64>,
    /// As known at this time.
    pub known_at: Option<u64>,
    /// untrusted (default), inferred, checked or confirmed.
    pub min_trust: Option<String>,
}

/// Arguments of `knowledge_import`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeImportArgs {
    /// The analysis: project_model, git_history, symbols, tests or schemas.
    pub analysis: String,
    /// git_history: newest commits to read, 1 to 1000 (default 200).
    pub limit: Option<usize>,
    /// schemas: the connection's name.
    pub connection: Option<String>,
    /// schemas: the schema (default the connection's current one).
    pub schema: Option<String>,
    /// Only preview (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `knowledge_write`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeWriteArgs {
    /// The record to change; label, text, properties and validity are kept when left out.
    pub id: Option<String>,
    /// Kind of a new node.
    pub kind: Option<String>,
    /// Its key (at most 300 characters).
    pub key: Option<String>,
    /// Kind of a new edge.
    pub edge_kind: Option<String>,
    /// Start node of a new edge.
    pub from: Option<String>,
    /// End node of a new edge.
    pub to: Option<String>,
    /// Node label (at most 200 characters).
    pub label: Option<String>,
    /// Node text (at most 2000 characters).
    pub text: Option<String>,
    /// At most 20; replace all earlier ones.
    pub properties: Option<BTreeMap<String, String>>,
    /// What the fact came from: a path, commit, URL or record id.
    pub source: String,
    /// Commit or schema version it was taken from.
    pub revision: Option<String>,
    /// Holds from (Unix seconds, default now).
    pub valid_from: Option<u64>,
    /// Holds until.
    pub valid_until: Option<u64>,
    /// Remove `valid_until`.
    pub no_until: Option<bool>,
    /// inferred (default) or untrusted.
    pub trust: Option<String>,
    /// Why this trust holds, in words.
    pub basis: String,
    /// At most 20 paths with lines, commits, tests, record ids or URLs.
    #[serde(default)]
    pub evidence: Vec<String>,
    /// Only preview (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `knowledge_retract`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeRetractArgs {
    /// `n<k>` or `e<k>`.
    pub id: String,
    /// Why (at most 300 characters).
    pub reason: String,
    /// Only preview (default true).
    pub dry_run: Option<bool>,
}

fn invalid(m: impl Into<String>) -> McpError {
    McpError::invalid_params(m.into(), None)
}

fn level(name: &str) -> Result<Level, McpError> {
    [
        Level::Untrusted,
        Level::Inferred,
        Level::Checked,
        Level::Confirmed,
    ]
    .into_iter()
    .find(|l| l.name() == name)
    .ok_or_else(|| invalid(format!("unknown trust level {name:?}")))
}

fn edge_kinds(names: Option<&Vec<String>>) -> Result<Vec<EdgeKind>, McpError> {
    names
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|n| EdgeKind::parse(n).ok_or_else(|| invalid(format!("unknown edge kind {n:?}"))))
        .collect()
}

fn node_kind(name: &str) -> Result<NodeKind, McpError> {
    NodeKind::parse(name).ok_or_else(|| invalid(format!("unknown node kind {name:?}")))
}

fn view(at: Option<u64>, known_at: Option<u64>, min_trust: Option<&str>) -> Result<View, McpError> {
    Ok(View {
        at: at.unwrap_or_else(unix_time),
        known_at,
        min_trust: min_trust
            .map(level)
            .transpose()?
            .unwrap_or(Level::Untrusted),
    })
}

/// A record as answered (behaviour 19): `state` is the version seen.
fn record(store: &KnowledgeStore, id: &str, state: &State) -> Value {
    let mut v = json!({"id": id});
    if let Some(n) = store.node(id) {
        v["kind"] = json!(n.kind.name());
        v["key"] = json!(n.key);
    } else if let Some(e) = store.edge(id) {
        v["kind"] = json!(e.kind.name());
        v["from"] = json!(e.from);
        v["to"] = json!(e.to);
    }
    if let Value::Object(fields) = serde_json::to_value(state).unwrap_or_default() {
        for (k, f) in fields {
            v[k] = f;
        }
    }
    v["stale_evidence"] = json!(store.stale_evidence(state));
    if state.trust.level == Level::Untrusted {
        v["untrusted"] = json!(true);
    }
    v
}

/// The version of `id` the view sees, answered.
fn seen(store: &KnowledgeStore, id: &str, v: &View) -> Value {
    let state = match (store.node(id), store.edge(id)) {
        (Some(n), _) => store.node_seen(n, v),
        (_, Some(e)) => store.edge_seen(e, v),
        _ => None,
    };
    state.map_or(Value::Null, |s| record(store, id, s))
}

/// A file read for an import: relative path, absolute path, text.
type Source = (String, PathBuf, String);

fn answer(store: &KnowledgeStore, mut body: Value) -> Result<CallToolResult, McpError> {
    body["note"] = json!(knowledge::NOTE);
    body["problems"] = json!(store.problems());
    json_result(body)
}

impl IdeServer {
    /// This workspace's graph; refused without a settings folder.
    fn knowledge(&self) -> Result<KnowledgeStore, McpError> {
        let grant_file = self.permissions.file.as_ref().ok_or_else(|| {
            invalid("no settings folder is known, so there is no knowledge graph")
        })?;
        let root = self.workspace.root();
        Ok(KnowledgeStore::open(
            &knowledge_file(grant_file, root),
            root,
            &has_secret,
        ))
    }

    /// The newest `limit` commits of HEAD that change a file of the workspace, read in process
    /// (behaviour 26h).
    fn git_history_batch(&self, limit: usize) -> Result<knowledge::Batch, McpError> {
        let root = self.workspace.root();
        let repo = ferris_idea_vcs::Repo::discover(root)
            .map_err(|_| invalid("the workspace is not inside a Git repository"))?;
        let canon = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
        let prefix = repo
            .workdir()
            .and_then(|w| {
                canon(root)
                    .strip_prefix(canon(w))
                    .ok()
                    .map(|p| p.to_path_buf())
            })
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let fail = |e: ferris_idea_vcs::GitError| invalid(e.to_string());
        // With a workspace below the repository's root, older commits are read until `limit`
        // of them change a file inside it.
        let walk = if prefix.is_empty() {
            limit
        } else {
            (limit * 10).min(10_000)
        };
        let log = repo.log(walk).map_err(fail)?;
        let head = log
            .first()
            .map(|c| c.id.clone())
            .ok_or_else(|| invalid("HEAD has no commits"))?;
        let inside = |p: &str| prefix.is_empty() || p.starts_with(&format!("{prefix}/"));
        let mut commits = Vec::new();
        for info in log {
            if commits.len() == limit {
                break;
            }
            let details = repo.commit_details(&info.id).map_err(fail)?;
            if !details.changes.iter().any(|c| inside(&c.path)) {
                continue;
            }
            let files = details
                .changes
                .iter()
                .map(|c| {
                    let kind = serde_json::to_value(c.kind).ok();
                    let kind = kind.as_ref().and_then(Value::as_str).unwrap_or("modified");
                    (c.path.clone(), kind.to_owned())
                })
                .collect();
            commits.push(knowledge::HistoryCommit {
                id: info.id,
                short_id: info.short_id,
                summary: info.summary,
                author: info.author,
                time: info.time,
                files,
            });
        }
        Ok(knowledge::git_history_batch(&head, &prefix, &commits))
    }

    /// The agent calling now, as the writer (behaviours 5 and 7).
    fn knowledge_writer(&self) -> Writer<'static> {
        let client = CALL
            .try_with(|c| c.client.clone())
            .unwrap_or_else(|_| "an unnamed client".into());
        Writer {
            actor: Actor {
                kind: ActorKind::Agent,
                name: Some(client.chars().take(MAX_ACTOR).collect()),
                version: None,
            },
            workspace_trusted: self.trust_settings().status(self.workspace.root()).trusted,
            now: unix_time(),
            has_secret: &has_secret,
        }
    }
}

/// At most this many ids or notes of each kind in an import's answer.
const SHOWN: usize = 50;

fn some(list: &[String]) -> Value {
    json!(list.iter().take(SHOWN).collect::<Vec<_>>())
}

#[tool_router(router = knowledge_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Read one knowledge graph record: `id` (n<k> node, e<k> edge), or a node's `kind` and `key`. Each has provenance, version, validity, retraction and trust (level, basis, evidence, `stale_evidence`). Needs no right."
    )]
    async fn knowledge_get(
        &self,
        Parameters(args): Parameters<KnowledgeGetArgs>,
    ) -> Result<CallToolResult, McpError> {
        let store = self.knowledge()?;
        let id = match (&args.id, &args.kind, &args.key) {
            (Some(id), None, None) => id.clone(),
            (None, Some(kind), Some(key)) => store
                .find(node_kind(kind)?, key)
                .map(|n| n.id.clone())
                .ok_or_else(|| invalid(format!("no {kind} node with this key")))?,
            _ => return Err(invalid("give either `id` or `kind` and `key`")),
        };
        let (current, history) = match (store.node(&id), store.edge(&id)) {
            (Some(n), _) => (&n.current, &n.history),
            (_, Some(e)) => (&e.current, &e.history),
            _ => return Err(invalid(format!("there is no record {id}"))),
        };
        let state = match args.known_at {
            Some(k) => known_version(current, history, k)
                .ok_or_else(|| invalid(format!("{id} was not known at {k}")))?,
            None => current,
        };
        let mut body = json!({"record": record(&store, &id, state)});
        if args.history == Some(true) {
            body["history"] = json!(
                history
                    .iter()
                    .map(|s| record(&store, &id, s))
                    .collect::<Vec<_>>()
            );
        }
        answer(&store, body)
    }

    #[tool(
        description = "Edges at a knowledge graph node with the node at their other end, ordered by edge kind, then that node's kind and key; `left_out` counts the rest. Needs no right."
    )]
    async fn knowledge_neighbours(
        &self,
        Parameters(args): Parameters<KnowledgeNeighboursArgs>,
    ) -> Result<CallToolResult, McpError> {
        let v = view(args.at, args.known_at, args.min_trust.as_deref())?;
        let direction = match args.direction.as_deref() {
            None | Some("both") => Direction::Both,
            Some("out") => Direction::Out,
            Some("in") => Direction::In,
            Some(d) => return Err(invalid(format!("direction {d:?}: out, in or both"))),
        };
        let kinds = edge_kinds(args.edge_kinds.as_ref())?;
        let store = self.knowledge()?;
        let found = store
            .neighbours(&args.id, direction, &kinds, &v, args.limit.unwrap_or(100))
            .map_err(invalid)?;
        let items: Vec<Value> = found
            .items
            .iter()
            .map(|(e, o)| json!({"edge": seen(&store, e, &v), "node": seen(&store, o, &v)}))
            .collect();
        answer(
            &store,
            json!({"node": seen(&store, &args.id, &v), "neighbours": items, "left_out": found.left_out}),
        )
    }

    #[tool(
        description = "A shortest chain of edges between two knowledge graph nodes with its `weakest_link` (the least trusted record), or `path: null` and `why`. Needs no right."
    )]
    async fn knowledge_path(
        &self,
        Parameters(args): Parameters<KnowledgePathArgs>,
    ) -> Result<CallToolResult, McpError> {
        let v = view(args.at, args.known_at, args.min_trust.as_deref())?;
        let options = PathOptions {
            directed: args.directed.unwrap_or(false),
            kinds: edge_kinds(args.edge_kinds.as_ref())?,
            max_hops: args.max_hops,
        };
        let store = self.knowledge()?;
        match store.path(&args.from, &args.to, &v, &options) {
            Ok(p) => {
                let nodes: Vec<Value> = p.nodes.iter().map(|n| seen(&store, n, &v)).collect();
                let edges: Vec<Value> = p.edges.iter().map(|e| seen(&store, e, &v)).collect();
                answer(
                    &store,
                    json!({"path": {"nodes": nodes, "edges": edges,
                        "weakest_link": {"level": p.weakest.0.name(), "id": p.weakest.1}}}),
                )
            }
            Err(why) if why.starts_with("no path within") => {
                answer(&store, json!({"path": null, "why": why}))
            }
            Err(why) => Err(invalid(why)),
        }
    }

    #[tool(
        description = "Knowledge graph records that hold at a time: nodes, then edges, by id, with `total`. Needs no right."
    )]
    async fn knowledge_holding(
        &self,
        Parameters(args): Parameters<KnowledgeHoldingArgs>,
    ) -> Result<CallToolResult, McpError> {
        let v = view(args.at, args.known_at, args.min_trust.as_deref())?;
        let kinds = args
            .node_kinds
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|k| node_kind(k))
            .collect::<Result<Vec<_>, _>>()?;
        let store = self.knowledge()?;
        let page = store.holding(
            &v,
            &kinds,
            args.limit.unwrap_or(200),
            args.offset.unwrap_or(0),
        );
        let shown = |ids: &[String]| {
            ids.iter()
                .map(|id| seen(&store, id, &v))
                .collect::<Vec<_>>()
        };
        answer(
            &store,
            json!({"nodes": shown(&page.nodes), "edges": shown(&page.edges), "total": page.total}),
        )
    }

    #[tool(
        description = "Add a knowledge graph node (`kind`, `key`, `label`) or edge (`edge_kind`, `from`, `to`), or the next version of `id`, recorded as written by you. Content from web pages, issues or other agents must be `untrusted`; a URL source or untrusted workspace forces it. A checked or confirmed record you change drops to your level. Secrets are refused. Dry run by default; dry_run=false needs the `write` right."
    )]
    async fn knowledge_write(
        &self,
        Parameters(args): Parameters<KnowledgeWriteArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        let level = match args.trust.as_deref() {
            None | Some("inferred") => Level::Inferred,
            Some("untrusted") => Level::Untrusted,
            Some(t) => {
                return Err(invalid(format!(
                    "trust {t:?}: an agent writes inferred or untrusted"
                )));
            }
        };
        if !dry_run {
            self.require(Grant::Write).await?;
        }
        let writer = self.knowledge_writer();
        let mut store = self.knowledge()?;
        let mut fact = Fact {
            label: args.label,
            text: args.text,
            properties: args.properties.clone().unwrap_or_default(),
            source: args.source,
            revision: args.revision,
            valid_from: args.valid_from,
            valid_until: args.valid_until,
            level: Some(level),
            basis: args.basis,
            evidence: args.evidence,
        };
        let new_node = (&args.kind, &args.key);
        let new_edge = (&args.edge_kind, &args.from, &args.to);
        let outcome = match (&args.id, new_node, new_edge) {
            (Some(id), (None, None), (None, None, None)) => {
                let current = match (store.node(id), store.edge(id)) {
                    (Some(n), _) => n.current.clone(),
                    (_, Some(e)) => e.current.clone(),
                    _ => return Err(invalid(format!("there is no record {id}"))),
                };
                fact.label = fact.label.or(current.label);
                fact.text = fact.text.or(current.text);
                if args.properties.is_none() {
                    fact.properties = current.properties;
                }
                if args.no_until == Some(true) {
                    if fact.valid_until.is_some() {
                        return Err(invalid("valid_until and no_until together"));
                    }
                } else {
                    fact.valid_until = fact.valid_until.or(current.validity.until);
                }
                store.change(id, fact, &writer)
            }
            (None, (Some(kind), Some(key)), (None, None, None)) => {
                store.add_node(node_kind(kind)?, key, fact, &writer)
            }
            (None, (None, None), (Some(kind), Some(from), Some(to))) => {
                let kind = EdgeKind::parse(kind)
                    .ok_or_else(|| invalid(format!("unknown edge kind {kind:?}")))?;
                store.add_edge(kind, from, to, fact, &writer)
            }
            _ => {
                return Err(invalid(
                    "give `id` to change a record, `kind` and `key` for a new node, or `edge_kind`, `from` and `to` for a new edge",
                ));
            }
        }
        .map_err(invalid)?;
        if !dry_run && !outcome.unchanged {
            store.save(&has_secret).map_err(invalid)?;
        }
        let shown = match (store.node(&outcome.id), store.edge(&outcome.id)) {
            (Some(n), _) => record(&store, &outcome.id, &n.current),
            (_, Some(e)) => record(&store, &outcome.id, &e.current),
            _ => Value::Null,
        };
        answer(
            &store,
            json!({"dry_run": dry_run, "unchanged": outcome.unchanged, "notes": outcome.notes, "record": shown}),
        )
    }

    /// The workspace's files that `wanted` takes by their relative path, with their text; files
    /// whose name commonly holds secrets are always left out, even with the `secret-read` right,
    /// since the graph is shared and kept; those too large or not text too; all are counted in
    /// the notes (behaviours 26i, 26k).
    fn read_sources(
        &self,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<(Vec<Source>, Vec<String>), McpError> {
        let root = self.workspace.root();
        let paths = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let (mut files, mut withheld, mut unread) = (Vec::new(), 0, 0);
        for path in paths {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !wanted(&rel) {
                continue;
            }
            let path = root.join(&path);
            if self.secret_family(&rel).is_some() {
                withheld += 1;
                continue;
            }
            let text = std::fs::metadata(&path)
                .ok()
                .filter(|m| m.is_file() && m.len() <= crate::MAX_READ_BYTES)
                .and_then(|_| std::fs::read_to_string(&path).ok());
            match text {
                Some(text) => files.push((rel, path, text)),
                None => unread += 1,
            }
        }
        let mut notes = Vec::new();
        if withheld > 0 {
            notes.push(format!(
                "{withheld} file(s) left out: their names commonly hold secrets, so they never enter the graph"
            ));
        }
        if unread > 0 {
            notes.push(format!(
                "{unread} file(s) left out: larger than {} bytes or not text",
                crate::MAX_READ_BYTES
            ));
        }
        Ok((files, notes))
    }

    /// Every declaration of the workspace's files in a language with a syntax tree (behaviour
    /// 26i).
    fn symbols_batch(&self) -> Result<(knowledge::Batch, Vec<String>), McpError> {
        let known = |rel: &str| ferris_idea_languages::LanguageId::detect(Path::new(rel)).is_some();
        let (sources, notes) = self.read_sources(&known)?;
        let files: Vec<knowledge::SymbolFile> = sources
            .into_iter()
            .map(|(rel, path, text)| knowledge::SymbolFile {
                declarations: ferris_idea_languages::syntax::declaration_spans_of(
                    &path,
                    &text,
                    knowledge::MAX_NODES,
                )
                .into_iter()
                .map(|d| knowledge::Declaration {
                    name: d.name,
                    kind: d.kind,
                    start_line: d.start_line,
                    end_line: d.end_line,
                })
                .collect(),
                path: rel,
            })
            .collect();
        Ok((knowledge::symbols_batch(&files), notes))
    }

    /// Every test the run markers find: JUnit, Vitest and Jest, pytest, Go and Rust; a test file
    /// tests the files its name pairs it with (behaviour 26k).
    fn tests_batch(&self) -> Result<(knowledge::Batch, Vec<String>), McpError> {
        use ferris_idea_languages::jvm::{Jvm, MarkerKind};
        use ferris_idea_languages::test_markers::{TestFile, test_file};
        let runner = |rel: &str| -> Option<&'static str> {
            if Jvm::of(rel).is_some() {
                return Some("junit");
            }
            if ferris_idea_core::is_js_test_file(rel) {
                return Some("js");
            }
            test_file(rel).map(|t| match t {
                TestFile::Pytest => "pytest",
                TestFile::Go => "go",
                TestFile::Rust => "rust",
            })
        };
        let (sources, notes) = self.read_sources(&|rel| runner(rel).is_some())?;
        let all: Vec<PathBuf> = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .into_iter()
            .map(|p| {
                p.strip_prefix(self.workspace.root())
                    .unwrap_or(&p)
                    .to_path_buf()
            })
            .collect();
        let mut files = Vec::new();
        for (rel, _, text) in sources {
            let Some(run) = runner(&rel) else { continue };
            let markers = match Jvm::of(&rel) {
                Some(lang) => ferris_idea_languages::jvm::run_markers(lang, &text),
                None if run == "js" => ferris_idea_languages::js_tests::markers(&rel, &text),
                None => ferris_idea_languages::test_markers::markers(&rel, &text),
            };
            let cases: Vec<knowledge::TestCase> = markers
                .into_iter()
                .filter(|m| m.kind == MarkerKind::TestMethod)
                .map(|m| match m.method {
                    Some(name) => knowledge::TestCase {
                        group: m.class,
                        name,
                        runner: run.into(),
                    },
                    None => knowledge::TestCase {
                        group: String::new(),
                        name: m.class,
                        runner: run.into(),
                    },
                })
                .collect();
            if cases.is_empty() {
                continue;
            }
            let subjects = ferris_idea_languages::related::counterparts(Path::new(&rel), &all)
                .unwrap_or_default()
                .into_iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .filter(|p| self.secret_family(p).is_none())
                .collect();
            files.push(knowledge::TestSourceFile {
                path: rel,
                cases,
                subjects,
            });
        }
        Ok((knowledge::tests_batch(&files), notes))
    }

    /// The tables and views of `schema` of `connection` (its current one without), read from
    /// the catalogue with the read-schema permission (behaviour 26j).
    async fn schema_batch(
        &self,
        connection: Option<&str>,
        schema: Option<&str>,
    ) -> Result<knowledge::Batch, McpError> {
        let connection =
            connection.ok_or_else(|| invalid("the analysis schemas needs a connection"))?;
        let name = self.profile(connection)?.name;
        let (tables, _, schema) = self.tables_views_and_schema(connection, schema).await?;
        let tables: Vec<knowledge::SchemaTable> = tables
            .into_iter()
            .map(|t| knowledge::SchemaTable {
                references: t
                    .foreign_keys
                    .into_iter()
                    .map(|f| (f.referenced_table, f.columns))
                    .collect(),
                columns: t.columns.len(),
                kind: t.kind,
                name: t.name,
            })
            .collect();
        Ok(knowledge::schema_batch(&name, &schema, &tables))
    }

    #[tool(
        description = "Import an analysis into the knowledge graph as that tool, `checked` with its evidence: `project_model` (modules, dependencies, members), `git_history` (the newest `limit` commits and the files they change; ends nothing) `symbols` (files, their classes, functions and methods, and nesting), `tests` (the tests of the run markers and the files they test) or `schemas` (a `connection`'s `schema`: tables, views, foreign keys; needs read-schema). A batch over the node bound is refused whole; secret-named files never enter. Changes or ends only what this analysis wrote earlier; the person's and agents' records are kept. Dry run by default; dry_run=false needs the `write` right."
    )]
    async fn knowledge_import(
        &self,
        Parameters(args): Parameters<KnowledgeImportArgs>,
    ) -> Result<CallToolResult, McpError> {
        if !matches!(
            args.analysis.as_str(),
            "project_model" | "git_history" | "symbols" | "tests" | "schemas"
        ) {
            return Err(invalid(format!(
                "analysis {:?}: the analyses imported are project_model, git_history, symbols, tests and schemas",
                args.analysis
            )));
        }
        let limit = args.limit.unwrap_or(200);
        if !(1..=1000).contains(&limit) {
            return Err(invalid("limit must be 1 to 1000"));
        }
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::Write).await?;
        }
        let mut left_out = Vec::new();
        let batch = if args.analysis == "git_history" {
            self.git_history_batch(limit)?
        } else if args.analysis == "symbols" || args.analysis == "tests" {
            let (batch, notes) = if args.analysis == "symbols" {
                self.symbols_batch()?
            } else {
                self.tests_batch()?
            };
            left_out = notes;
            batch
        } else if args.analysis == "schemas" {
            self.schema_batch(args.connection.as_deref(), args.schema.as_deref())
                .await?
        } else {
            let files = self
                .workspace
                .files()
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            knowledge::project_model_batch(&ferris_idea_core::read_project(
                self.workspace.root(),
                &files,
            ))
        };
        let writer = Writer {
            actor: Actor {
                kind: ActorKind::Tool,
                name: Some(args.analysis.clone()),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            },
            ..self.knowledge_writer()
        };
        let mut store = self.knowledge()?;
        let mut r = store.import(&batch, &writer).map_err(invalid)?;
        r.notes.extend(left_out);
        let wrote = !(r.added.is_empty() && r.changed.is_empty() && r.ended.is_empty());
        if !dry_run && wrote {
            store.save(&has_secret).map_err(invalid)?;
        }
        answer(
            &store,
            json!({"dry_run": dry_run, "analysis": args.analysis, "source": batch.source,
                "revision": batch.revision, "added": r.added.len(), "changed": r.changed.len(),
                "unchanged": r.unchanged, "ended": r.ended.len(), "kept": r.kept.len(),
                "ids": {"added": some(&r.added), "changed": some(&r.changed),
                    "ended": some(&r.ended), "kept": some(&r.kept)},
                "notes": some(&r.notes)}),
        )
    }

    #[tool(
        description = "Mark a knowledge graph record as wrong, which is never undone: it stays with its history, and a node's edges are retracted too. Returns the ids. Dry run by default; dry_run=false needs the `write` right."
    )]
    async fn knowledge_retract(
        &self,
        Parameters(args): Parameters<KnowledgeRetractArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        if !dry_run {
            self.require(Grant::Write).await?;
        }
        let writer = self.knowledge_writer();
        let mut store = self.knowledge()?;
        let ids = store
            .retract(&args.id, &args.reason, &writer)
            .map_err(invalid)?;
        if !dry_run {
            store.save(&has_secret).map_err(invalid)?;
        }
        answer(&store, json!({"dry_run": dry_run, "retracted": ids}))
    }
}
