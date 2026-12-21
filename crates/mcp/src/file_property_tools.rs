//! The file property tools of the MCP server: the properties of a file (encoding, line separator,
//! read-only) and comparing two files. Their own tool router and their own rows of the effects
//! table, the open-files list, the groups and the sources of untrusted text: `build.rs` finds them
//! (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.2
/// behaviours 25, 31): `get` is the call without `action` and needs no right;
/// `reload_encoding` writes nothing but keeps the tool's dry run and right.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn set(verb: &'static str) -> Bound {
        bound(verb, Some(verb), &[Change::Files], Dry::DryRun(true), &[], &[WRITE])
    }
    &[split("file_properties", "action", &[
        bound("get", None, &[], Dry::None, &[], &[]),
        set("set_line_separator"),
        set("convert_encoding"),
        bound("reload_encoding", Some("reload_encoding"), &[], Dry::DryRun(true), &[], &[WRITE]),
        set("set_read_only"),
    ])]
};

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("compare_files", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("file_properties", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
];

/// These tools edit an open file through its buffer (`SPEC-0220` v4 behaviour 11).
pub(crate) const THROUGH_BUFFER_TOOLS: &[&str] = &["compare_files", "file_properties"];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("compare_files", Group::Files),
    ("file_properties", Group::Files),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("compare_files", &[S::Files]),
    ("file_properties", &[S::Files]),
];

/// Arguments of `compare_files` (`SPEC-0084` v4 behaviour 16, v5 behaviour 23).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CompareFilesArgs {
    /// Workspace-relative path of the file shown on the left.
    pub left: String,
    /// Workspace-relative path of the file shown on the right.
    pub right: String,
    /// Also return `unified`: the rows of the unified view (kind, old, new, text).
    pub unified: Option<bool>,
    /// The 1-based `index` of the change (of `changes`) to take over; needs `take`.
    pub apply: Option<usize>,
    /// `left` or `right`: the side whose lines are taken; the other file is the one that changes.
    pub take: Option<String>,
    /// Default true: only say what the other file would become.
    pub dry_run: Option<bool>,
}

/// Arguments of `file_properties` (`SPEC-0336` behaviour 23).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FilePropertiesArgs {
    /// Workspace-relative path of the file.
    pub path: String,
    /// `get` (default), `set_line_separator`, `convert_encoding`, `reload_encoding` or
    /// `set_read_only`.
    pub action: Option<String>,
    /// For `set_line_separator`: `lf`, `crlf` or `cr`.
    pub line_separator: Option<String>,
    /// For the encoding actions: `UTF-8`, `UTF-16LE`, `UTF-16BE`, `ISO-8859-1`, `windows-1252`
    /// or `US-ASCII`.
    pub encoding: Option<String>,
    /// For `convert_encoding` to UTF-8: whether the file starts with a byte order mark (default:
    /// as it is now when the file is UTF-8, else none).
    pub bom: Option<bool>,
    /// For `convert_encoding`: true confirms a conversion that loses characters; each one the
    /// encoding cannot hold is written as `?`. Default false: such a conversion is refused.
    pub lossy: Option<bool>,
    /// For `set_read_only`: the wanted state.
    pub read_only: Option<bool>,
    /// Only report what would change (default true); false changes and needs the `write` right.
    pub dry_run: Option<bool>,
}

#[tool_router(router = file_property_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Encoding, line separator and read-only state of a workspace text file. `get` returns them with counts, size and editor state. `set_line_separator`, `convert_encoding` (`safety` same, reversible or lossy; lossy refused unless `lossy` true, writing `?`), `reload_encoding` (reads in that encoding until Ferris IDEA quits, writes nothing) and `set_read_only` are dry runs unless `dry_run` false, which needs the `write` right and is logged. Writes go through a temp file and rename, keeping permissions. Refused: paths outside the workspace, non-text or >20 MiB files, read-only files, and unsaved editor changes for the encoding and read-only actions."
    )]
    async fn file_properties(
        &self,
        Parameters(args): Parameters<FilePropertiesArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::file_properties as fp;
        let invalid = |m: String| McpError::invalid_params(m, None);
        let root = self.workspace.root().to_path_buf();
        let path = self.resolve(&args.path)?;
        let relative = args.path.clone();
        let refused = |why: fp::Refusal| invalid(format!("{relative}: {why}"));
        let action = args.action.as_deref().unwrap_or("get");
        let dry_run = args.dry_run.unwrap_or(true);
        let open = self.documents.get(&path);
        let modified = open.as_ref().is_some_and(|d| d.modified);
        // The refusal of SPEC-0220 v2 behaviour 9.
        let unsaved = || self.unsaved_error(&path);
        let encoding_of = |e: fp::FileEncoding| serde_json::json!({"name": e.charset.name(), "bom": e.bom, "label": e.label()});
        let counts =
            |c: fp::SeparatorCounts| serde_json::json!({"lf": c.lf, "crlf": c.crlf, "cr": c.cr});
        let lost = |u: Option<fp::Unrepresentable>| {
            u.map(|u| serde_json::json!({"count": u.count, "first": u.first.to_string()}))
        };
        let names: Vec<&str> = fp::Charset::ALL.iter().map(|c| c.name()).collect();
        let charset = || {
            let name = args
                .encoding
                .as_deref()
                .ok_or_else(|| invalid(format!("`encoding` is missing ({})", names.join(", "))))?;
            fp::Charset::from_name(name)
                .ok_or_else(|| invalid(format!("unknown encoding `{name}` ({})", names.join(", "))))
        };
        let logged = |what: serde_json::Value| {
            let mut entry = serde_json::json!({
                "time": unix_time(), "tool": "file_properties", "action": action, "path": relative,
            });
            if let (Some(entry), Some(what)) = (entry.as_object_mut(), what.as_object()) {
                entry.extend(what.clone());
            }
            self.log(&root, entry)
        };
        match action {
            "get" => {
                let p = fp::properties(&root, &path).map_err(refused)?;
                json_result(serde_json::json!({
                    "path": relative,
                    "encoding": encoding_of(p.encoding),
                    "line_separator": p.separators.dominant().map(|s| s.name().to_lowercase()),
                    "line_separators": counts(p.separators),
                    "read_only": p.read_only,
                    "size": p.size,
                    "open": open.is_some(),
                    "modified": modified,
                    "encodings": names,
                }))
            }
            "set_line_separator" => {
                let target = args
                    .line_separator
                    .as_deref()
                    .and_then(fp::LineSeparator::from_name)
                    .ok_or_else(|| invalid("`line_separator` must be lf, crlf or cr".into()))?;
                // The checks of the file (inside, text, size, read-only) as for a closed file.
                let mut change =
                    fp::set_line_separator(&root, &path, target, true).map_err(refused)?;
                // An open file: the shown text's line breaks, in its editor (SPEC-0220 v5
                // behaviour 17).
                let shown = if open.is_some() {
                    Some(self.read_document(&path)?)
                } else {
                    None
                };
                if let Some(shown) = &shown {
                    let (_, changed) = fp::convert_separators(shown, target);
                    change.before = fp::SeparatorCounts::of(shown);
                    change.changed = changed;
                }
                if !dry_run {
                    self.require(ferris_idea_core::Grant::Write).await?;
                    logged(serde_json::json!({"line_separator": target.name().to_lowercase()}))?;
                    match &shown {
                        Some(shown) => {
                            let (text, changed) = fp::convert_separators(shown, target);
                            self.write_shown(
                                "Convert Line Separators",
                                &[(path.clone(), shown.clone(), text)],
                                false,
                            )
                            .await?;
                            change.written = changed > 0;
                        }
                        None => {
                            change = fp::set_line_separator(&root, &path, target, false)
                                .map_err(refused)?;
                        }
                    }
                }
                json_result(serde_json::json!({
                    "action": action, "path": relative, "dry_run": dry_run,
                    "line_separator": target.name().to_lowercase(),
                    "before": counts(change.before),
                    "changed": change.changed,
                    "written": change.written,
                }))
            }
            "convert_encoding" => {
                let to = charset()?;
                if modified {
                    return Err(unsaved());
                }
                let now = fp::properties(&root, &path).map_err(refused)?.encoding;
                let to = fp::FileEncoding::with_bom(
                    to,
                    args.bom.unwrap_or(now.charset == to && now.bom),
                );
                let lossy = args.lossy.unwrap_or(false);
                let mut change =
                    fp::convert_encoding(&root, &path, to, lossy, true).map_err(refused)?;
                if !dry_run {
                    if let (fp::Safety::Lossy, Some(u), false) =
                        (change.safety, change.unrepresentable, lossy)
                    {
                        return Err(invalid(format!(
                            "{relative}: {}; nothing was written (lossy=true writes each of them as ?)",
                            u.message(to.charset)
                        )));
                    }
                    self.require(ferris_idea_core::Grant::Write).await?;
                    logged(serde_json::json!({"encoding": to.label(), "lossy": lossy}))?;
                    change =
                        fp::convert_encoding(&root, &path, to, lossy, false).map_err(refused)?;
                }
                json_result(serde_json::json!({
                    "action": action, "path": relative, "dry_run": dry_run,
                    "from": encoding_of(change.from),
                    "to": encoding_of(change.to),
                    "safety": change.safety.name(),
                    "unrepresentable": lost(change.unrepresentable),
                    "written": change.written,
                }))
            }
            "reload_encoding" => {
                let to = charset()?;
                if modified {
                    return Err(unsaved());
                }
                let mut change = fp::reload_encoding(&root, &path, to, true).map_err(refused)?;
                if !dry_run {
                    self.require(ferris_idea_core::Grant::Write).await?;
                    logged(serde_json::json!({"encoding": to.name()}))?;
                    change = fp::reload_encoding(&root, &path, to, false).map_err(refused)?;
                }
                json_result(serde_json::json!({
                    "action": action, "path": relative, "dry_run": dry_run,
                    "from": encoding_of(change.from),
                    "to": encoding_of(change.reload.encoding),
                    "safety": change.reload.safety.name(),
                    "text_changes": change.reload.safety != fp::Safety::Same,
                    "chosen": change.chosen,
                    "written": false,
                }))
            }
            "set_read_only" => {
                let on = args
                    .read_only
                    .ok_or_else(|| invalid("`read_only` is missing (true or false)".into()))?;
                if on && modified {
                    return Err(unsaved());
                }
                let mut change = fp::set_read_only(&root, &path, on, true).map_err(refused)?;
                if !dry_run {
                    self.require(ferris_idea_core::Grant::Write).await?;
                    logged(serde_json::json!({"read_only": on}))?;
                    change = fp::set_read_only(&root, &path, on, false).map_err(refused)?;
                }
                json_result(serde_json::json!({
                    "action": action, "path": relative, "dry_run": dry_run,
                    "was": change.was,
                    "read_only": if dry_run { change.was } else { change.now },
                    "would_be": change.now,
                    "written": change.written,
                }))
            }
            other => Err(invalid(format!(
                "unknown action `{other}` (get, set_line_separator, convert_encoding, reload_encoding, set_read_only)"
            ))),
        }
    }

    #[tool(
        description = "Compare two workspace files as the diff viewer does: `differences`, `rows` (left/right line and text, changed word ranges) and `changes` (1-based inclusive line ranges; an empty range has end = start - 1); `unified=true` adds the unified view. With `apply` (a change index) and `take` (`left` or `right`) it accepts that side into the other file, returning `target` and its new `text`. Dry run by default; dry_run=false needs the `write` right and is refused for a read-only target. Open files are compared as the editor shows them; an open target changes as one undo step. Folders and non-text files are errors."
    )]
    async fn compare_files(
        &self,
        Parameters(args): Parameters<CompareFilesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dry_run = args.dry_run.unwrap_or(true);
        // The right is asked before anything is read (SPEC-0084 v5 behaviour 23).
        if args.apply.is_some() && !dry_run {
            self.require(ferris_idea_core::Grant::Write).await?;
        }
        let read = |relative: &str| -> Result<(PathBuf, String), McpError> {
            let path = self.resolve(relative)?;
            if !path.is_file() {
                return Err(McpError::invalid_params(
                    format!("{relative} is not a file"),
                    None,
                ));
            }
            // The text the window shows, saved or not (SPEC-0220 v5 behaviour 17).
            let text = self.read_document(&path).map_err(|e| {
                McpError::invalid_params(
                    format!("{relative} cannot be read as text: {}", e.message),
                    None,
                )
            })?;
            Ok((path, text))
        };
        let ((left_path, old), (right_path, new)) = (read(&args.left)?, read(&args.right)?);
        let rows = ferris_idea_vcs::side_by_side(&old, &new);
        let changes = ferris_idea_vcs::row_changes(&rows);
        let listed: Vec<serde_json::Value> = ferris_idea_vcs::change_starts(&rows)
            .into_iter()
            .zip(&changes)
            .enumerate()
            .map(|(i, (start, c))| {
                let block: Vec<&ferris_idea_vcs::DiffRow> = rows[start..]
                    .iter()
                    .take_while(|r| r.kind == Some(c.kind))
                    .collect();
                let text = |pick: fn(&ferris_idea_vcs::DiffRow) -> Option<&(usize, String)>| {
                    block
                        .iter()
                        .filter_map(|r| pick(r).map(|l| l.1.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                serde_json::json!({
                    "index": i + 1,
                    "kind": c.kind,
                    "left_start": c.old_start,
                    "left_end": c.old_end,
                    "right_start": c.new_start,
                    "right_end": c.new_end,
                    "left_text": text(|r| r.left.as_ref()),
                    "right_text": text(|r| r.right.as_ref()),
                })
            })
            .collect();
        let mut value = serde_json::json!({
            "left": args.left,
            "right": args.right,
            "differences": ferris_idea_vcs::line_changes(&old, &new).len(),
            "rows": rows_with_words(&rows),
            "changes": listed,
        });
        if args.unified == Some(true) {
            value["unified"] = serde_json::to_value(ferris_idea_vcs::unified_rows(&rows))
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        }
        if let Some(index) = args.apply {
            let from_left = match args.take.as_deref() {
                Some("left") => true,
                Some("right") => false,
                _ => {
                    return Err(McpError::invalid_params(
                        "`take` names the side whose lines are taken: left or right",
                        None,
                    ));
                }
            };
            let Some(change) = index.checked_sub(1).and_then(|i| changes.get(i)) else {
                return Err(McpError::invalid_params(
                    format!(
                        "no change {index}: {} and {} have {} change(s)",
                        args.left,
                        args.right,
                        changes.len()
                    ),
                    None,
                ));
            };
            // The side that changes is the other one.
            let (target, target_path, before) = if from_left {
                (&args.right, &right_path, &new)
            } else {
                (&args.left, &left_path, &old)
            };
            let text = ferris_idea_vcs::take_change(&old, &new, change, from_left);
            let changed = &text != before;
            if !dry_run && changed {
                let read_only = std::fs::metadata(target_path)
                    .map(|m| m.permissions().readonly())
                    .unwrap_or(true);
                if read_only {
                    return Err(McpError::invalid_params(
                        format!("{target} is read-only: nothing was written"),
                        None,
                    ));
                }
                // Through the target's editor when it is open (SPEC-0220 v5 behaviour 17).
                let name = if from_left {
                    "Accept Left Side"
                } else {
                    "Accept Right Side"
                };
                self.write_shown(
                    name,
                    &[(target_path.clone(), before.clone(), text.clone())],
                    false,
                )
                .await?;
            }
            value["target"] = serde_json::json!(target);
            value["text"] = serde_json::json!(text);
            value["changed"] = serde_json::json!(changed);
            value["dry_run"] = serde_json::json!(dry_run);
        }
        json_result(value)
    }
}
