//! The bookmark, notification and TODO tools of the MCP server: what the Bookmarks, Notifications
//! and TODO tool windows list, and setting and removing bookmarks. Their own tool router and their
//! own rows of the effects table, the groups, the sources of untrusted text and the open-files
//! list: `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("bookmarks", &[], Dry::None, &[], &[]),
    tool("notifications", &[], Dry::None, &[], &[]),
    tool("remove_bookmark", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("set_bookmark", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("todo_items", &[], Dry::None, &[], &[]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    ("remove_bookmark", ".ferris-idea bookmarks"),
    ("set_bookmark", ".ferris-idea bookmarks"),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("bookmarks", Group::Files),
    ("notifications", Group::Ide),
    ("remove_bookmark", Group::Files),
    ("set_bookmark", Group::Files),
    ("todo_items", Group::Files),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("bookmarks", &[S::Files]),
    ("notifications", &[S::Files, S::Process]),
    ("remove_bookmark", &[]),
    ("set_bookmark", &[]),
    ("todo_items", &[S::Files]),
];

/// Arguments of `set_bookmark`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetBookmarkArgs {
    /// Workspace-relative file.
    pub path: String,
    /// 1-based line; it must exist in the file.
    pub line: usize,
    /// One of 1-9, 0, A-Z (letters in either case); unique in the project. Omitted: kept as it
    /// is; empty: removed.
    pub mnemonic: Option<String>,
    /// One line, at most 200 characters. Omitted: kept as it is; empty: removed.
    pub description: Option<String>,
    /// Only return what would be saved (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `remove_bookmark`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoveBookmarkArgs {
    /// Workspace-relative file of the bookmark; with `line`.
    pub path: Option<String>,
    /// 1-based line of the bookmark; with `path`.
    pub line: Option<usize>,
    /// The bookmark's mnemonic, instead of `path` and `line`.
    pub mnemonic: Option<String>,
    /// Only return what would be removed (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `notifications` (`SPEC-0061` v17 behaviour 64).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct NotificationsArgs {
    /// Most notifications returned, newest first, 1 to 100 (default 100).
    pub limit: Option<usize>,
}

/// Arguments of `todo_items`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TodoItemsArgs {
    /// `project` (default): the project's own files; `file`: the file named by `path`.
    pub scope: Option<String>,
    /// With `scope: "file"`: the file, relative to the workspace.
    pub path: Option<String>,
    /// Only the items of this pattern: `todo` or `fixme` (default: both).
    pub pattern: Option<String>,
    /// Most items returned, 1 to 5000 (default 1000).
    pub limit: Option<usize>,
}

/// A bookmark as the bookmark tools return it.
fn bookmark_json(listed: &ferris_idea_core::bookmarks::Listed) -> serde_json::Value {
    let b = &listed.bookmark;
    let mut v = serde_json::json!({
        "path": b.file,
        "line": b.line + 1,
        "mnemonic": b.mnemonic.map(String::from),
        "description": b.description,
        "text": listed.text,
    });
    if listed.missing {
        v["missing"] = serde_json::json!(true);
    }
    v
}

/// The mnemonic a bookmark tool was given: one of the 36 characters.
fn bookmark_mnemonic(text: &str) -> Result<char, McpError> {
    let mut chars = text.trim().chars();
    chars
        .next()
        .filter(|_| chars.next().is_none())
        .and_then(ferris_idea_core::bookmarks::mnemonic)
        .ok_or_else(|| {
            McpError::invalid_params(format!("mnemonic `{text}`: one of 1-9, 0, A-Z"), None)
        })
}

#[tool_router(router = bookmark_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The line bookmarks of this workspace, newest first, as the editor's gutter, the Bookmarks popup and the Bookmarks tool window show them: `path` (workspace-relative), 1-based `line`, `mnemonic` (one of 1-9, 0, A-Z; unique in the project), `description`, `text` (the line's text on disk without the white space at its ends; null when the line is past the end of the file) and `missing: true` when the file is not there. They are kept in `.ferris-idea/bookmarks.toml`; an editor with unsaved changes may show a bookmark on another line until the file is saved."
    )]
    async fn bookmarks(&self) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::bookmarks::{listed, load};
        let root = self.workspace.root();
        let list: Vec<serde_json::Value> = listed(root, &load(root), &|_| None)
            .iter()
            .map(bookmark_json)
            .collect();
        json_result(serde_json::json!({ "bookmarks": list }))
    }

    #[tool(
        description = "The notifications of the running Ferris IDEA window of this workspace, as its Notifications tool window lists them: the notes its status bar showed (outcomes, hints and failures of actions), newest first, at most 100 kept while the window is open. Each has `text`, `kind` (`error` or `info`), `count` (how often it was shown in a row) and `time` (seconds since the Unix epoch of its last showing). `limit` (1-100, default 100) bounds the answer. Empty when no window serves this workspace. Reads and changes nothing."
    )]
    async fn notifications(
        &self,
        Parameters(args): Parameters<NotificationsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::notifications::{LIMIT, NotificationRegistry};
        let limit = args.limit.unwrap_or(LIMIT);
        if !(1..=LIMIT).contains(&limit) {
            return Err(McpError::invalid_params(
                format!("limit: {limit} is not in 1..={LIMIT}"),
                None,
            ));
        }
        let list: Vec<serde_json::Value> = NotificationRegistry::global()
            .list(self.workspace.root())
            .into_iter()
            .take(limit)
            .map(|n| {
                serde_json::json!({
                    "text": n.text,
                    "kind": n.kind.name(),
                    "count": n.count,
                    "time": n.unix_time(),
                })
            })
            .collect();
        json_result(serde_json::json!({ "notifications": list }))
    }

    #[tool(
        description = "TODO items of this workspace as the TODO tool window lists them: `todo` or `fixme` as a word, any case, inside a comment. `scope` `project` (own files only: no installed packages, build output or ignored files) or `file` with `path`. Returns `items` ordered by path and position (1-based line, column in characters) with `pattern` and `text` (to the line end, continued comment lines joined, cut after 300 characters), `truncated`, `files_not_read` and `files_not_checked` (file types whose comments cannot be told from code). Reads saved files; changes nothing."
    )]
    async fn todo_items(
        &self,
        Parameters(args): Parameters<TodoItemsArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::todo::{
            Cache, FileItems, MAX_ITEMS, Pattern, scan_project, scan_text, shown_path,
        };
        let invalid = |message: String| McpError::invalid_params(message, None);
        let pattern = args
            .pattern
            .as_deref()
            .map(|name| {
                Pattern::from_name(name)
                    .ok_or_else(|| invalid(format!("pattern: {name} is neither todo nor fixme")))
            })
            .transpose()?;
        let limit = args.limit.unwrap_or(1000);
        if !(1..=MAX_ITEMS).contains(&limit) {
            return Err(invalid(format!("limit: {limit} is not in 1..={MAX_ITEMS}")));
        }
        let (files, mut truncated, not_read, not_checked) =
            match args.scope.as_deref().unwrap_or("project") {
                "project" => {
                    if args.path.is_some() {
                        return Err(invalid("path: only with scope \"file\"".into()));
                    }
                    let workspace = self.workspace.clone();
                    let scan = tokio::task::spawn_blocking(move || {
                        scan_project(
                            &workspace,
                            &BTreeMap::new(),
                            &mut Cache::default(),
                            &std::sync::atomic::AtomicBool::new(false),
                        )
                    })
                    .await
                    .map_err(|e| McpError::internal_error(e.to_string(), None))?
                    .unwrap_or_default();
                    (scan.files, scan.truncated, scan.not_read, scan.not_checked)
                }
                "file" => {
                    let Some(path) = args.path.as_deref() else {
                        return Err(invalid("path: needed with scope \"file\"".into()));
                    };
                    // Inside the workspace, with no symbolic link on the way (behaviour 27).
                    let relative = ferris_idea_core::OwnSources::new(self.workspace.root())
                        .readable(Path::new(path))
                        .map_err(|why| invalid(format!("path: {path}: {}", why.reason())))?;
                    if !self.workspace.root().join(&relative).is_file() {
                        return Err(McpError::resource_not_found(
                            format!("path: {path} is not a file"),
                            None,
                        ));
                    }
                    match ferris_idea_core::searchable_text(&self.workspace, &relative) {
                        Some(text)
                            if text.len() <= ferris_idea_languages::syntax::MAX_SYNTAX_BYTES =>
                        {
                            let scan = scan_text(&relative, &text);
                            let files = if scan.items.is_empty() {
                                Vec::new()
                            } else {
                                vec![FileItems {
                                    path: shown_path(&relative),
                                    items: scan.items,
                                }]
                            };
                            (files, false, 0, usize::from(scan.not_checked))
                        }
                        _ => (Vec::new(), false, 1, 0),
                    }
                }
                other => {
                    return Err(invalid(format!(
                        "scope: {other} is neither project nor file"
                    )));
                }
            };
        let mut items = Vec::new();
        'files: for file in &files {
            for item in &file.items {
                if pattern.is_some_and(|p| p != item.pattern) {
                    continue;
                }
                if items.len() == limit {
                    truncated = true;
                    break 'files;
                }
                items.push(serde_json::json!({
                    "path": file.path,
                    "line": item.line + 1,
                    "column": item.column + 1,
                    "pattern": item.pattern.name(),
                    "text": item.text,
                }));
            }
        }
        json_result(serde_json::json!({
            "items": items,
            "truncated": truncated,
            "files_not_read": not_read,
            "files_not_checked": not_checked,
        }))
    }

    #[tool(
        description = "Set or change the bookmark on a line of a workspace file. A `mnemonic` is unique in the project: giving it here takes it from another bookmark (dry run reports `mnemonic_taken_from`). Omitted fields are kept, empty strings remove. Dry run unless `dry_run` false, which needs the user-granted `write` right; logged without the description. An open window updates within a second."
    )]
    async fn set_bookmark(
        &self,
        Parameters(args): Parameters<SetBookmarkArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::bookmarks::{
            Bookmarks, Change, description, listed, load, relative, save,
        };
        let file = self.resolve(&args.path)?;
        if !file.is_file() {
            return Err(McpError::invalid_params(
                format!("{} is not a file", args.path),
                None,
            ));
        }
        let root = self.workspace.root();
        let Some(rel) = relative(root, &file) else {
            return Err(McpError::invalid_params(
                format!("{} is not inside the workspace", args.path),
                None,
            ));
        };
        let lines = std::fs::read_to_string(&file)
            .map(|t| t.split('\n').count())
            .map_err(|e| McpError::invalid_params(format!("{}: {e}", args.path), None))?;
        if args.line == 0 || args.line > lines {
            return Err(McpError::invalid_params(
                format!(
                    "line {}: {} has the lines 1 to {lines}",
                    args.line, args.path
                ),
                None,
            ));
        }
        let line = args.line - 1;
        let mnemonic = match args.mnemonic.as_deref() {
            None => Change::Keep,
            Some(m) if m.trim().is_empty() => Change::Clear,
            Some(m) => Change::Set(bookmark_mnemonic(m)?),
        };
        let text = match &args.description {
            None => Change::Keep,
            Some(d) => description(d).map_or(Change::Clear, Change::Set),
        };
        let apply = |all: &mut Bookmarks| {
            let existed = all.at(&rel, line).is_some();
            let taken = all.set(&rel, line, mnemonic.clone(), text.clone());
            let shown = listed(root, &all.of_file(&rel), &|_| None)
                .iter()
                .find(|l| l.bookmark.line == line)
                .map(bookmark_json);
            serde_json::json!({
                "existed": existed,
                "bookmark": shown,
                "mnemonic_taken_from": taken
                    .map(|(path, line)| serde_json::json!({ "path": path, "line": line + 1 })),
            })
        };
        if args.dry_run.unwrap_or(true) {
            let mut answer = apply(&mut load(root));
            answer["dry_run"] = serde_json::json!(true);
            return json_result(answer);
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        // Read again: the user may have been asked, and the window may have saved meanwhile.
        let mut all = load(root);
        let mut answer = apply(&mut all);
        save(root, &all).map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            root,
            serde_json::json!({
                "time": unix_time(), "tool": "set_bookmark", "path": rel, "line": args.line,
                "mnemonic": all.at(&rel, line).and_then(|b| b.mnemonic).map(String::from),
            }),
        )?;
        answer["dry_run"] = serde_json::json!(false);
        json_result(answer)
    }

    #[tool(
        description = "Remove a bookmark of this workspace: the one on `line` (1-based) of `path`, or the one with `mnemonic`. Fails when there is none. dry_run defaults to true and returns the bookmark that would be removed; dry_run=false needs the user-granted `write` right and is logged in `.ferris-idea/agent-log.jsonl`. An open window shows the change within a second."
    )]
    async fn remove_bookmark(
        &self,
        Parameters(args): Parameters<RemoveBookmarkArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::bookmarks::{Bookmarks, clean, listed, load, save};
        let root = self.workspace.root();
        let by_mnemonic = match args.mnemonic.as_deref() {
            Some(m) => Some(bookmark_mnemonic(m)?),
            None => None,
        };
        // The file may be gone: the path is only compared, never opened.
        let by_place = match (&args.path, args.line) {
            (Some(path), Some(line)) if line > 0 => {
                let Some(file) = clean(&path.replace('\\', "/")) else {
                    return Err(McpError::invalid_params(
                        format!("{path} is not inside the workspace"),
                        None,
                    ));
                };
                Some((file, line - 1))
            }
            _ => None,
        };
        if by_mnemonic.is_some() == by_place.is_some() {
            return Err(McpError::invalid_params(
                "give `path` and `line` (1-based), or `mnemonic`",
                None,
            ));
        }
        let find = |all: &Bookmarks| {
            let found = match (&by_place, by_mnemonic) {
                (Some((file, line)), _) => all.at(file, *line).cloned(),
                (None, Some(m)) => all.with_mnemonic(m).cloned(),
                (None, None) => None,
            };
            found.ok_or_else(|| {
                McpError::invalid_params(
                    match (&by_place, by_mnemonic) {
                        (Some((file, line)), _) => format!("no bookmark at {file}:{}", line + 1),
                        (None, Some(m)) => format!("no bookmark has the mnemonic {m}"),
                        (None, None) => String::new(),
                    },
                    None,
                )
            })
        };
        let mut all = load(root);
        let found = find(&all)?;
        let shown = listed(root, &all.of_file(&found.file), &|_| None)
            .iter()
            .find(|l| l.bookmark.line == found.line)
            .map(bookmark_json);
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({ "dry_run": true, "bookmark": shown }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        all = load(root);
        let found = find(&all)?;
        all.remove(&found.file, found.line);
        save(root, &all).map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            root,
            serde_json::json!({
                "time": unix_time(), "tool": "remove_bookmark", "path": found.file,
                "line": found.line + 1, "mnemonic": found.mnemonic.map(String::from),
            }),
        )?;
        json_result(serde_json::json!({ "dry_run": false, "bookmark": shown }))
    }
}
