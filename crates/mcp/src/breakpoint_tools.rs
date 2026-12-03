//! The breakpoint tools of the MCP server: the saved line breakpoints and the exception, method
//! and field breakpoints of the Breakpoints dialog. Their own tool router and their own rows of
//! the effects table, the groups, the sources of untrusted text and the open-files list:
//! `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, ToolEffect, WRITE, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("saved_breakpoints", &[], Dry::None, &[], &[]),
    tool("set_breakpoint", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
    tool("set_special_breakpoints", &[Change::Files], Dry::DryRun(true), &[], &[WRITE]),
];

/// These tools change only Ferris IDEA's own files (`SPEC-0220` v4 behaviour 11), with the reason.
pub(crate) const OWN_FILES_TOOLS: &[(&str, &str)] = &[
    ("set_breakpoint", ".ferris-idea breakpoints"),
    ("set_special_breakpoints", ".ferris-idea breakpoints"),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("saved_breakpoints", Group::Debug),
    ("set_breakpoint", Group::Debug),
    ("set_special_breakpoints", Group::Debug),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("saved_breakpoints", &[S::Files]),
    ("set_breakpoint", &[S::Files]),
    ("set_special_breakpoints", &[S::Files]),
];

/// Arguments of `set_breakpoint`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetBreakpointArgs {
    /// Workspace-relative file.
    pub path: String,
    /// 1-based line (not read with `remove_all`).
    #[serde(default)]
    pub line: usize,
    /// Expression that must be true for the program to stop.
    pub condition: Option<String>,
    /// Pass count: stop only on this hit.
    pub hit_condition: Option<String>,
    /// Log this message instead of stopping; `{expr}` parts are evaluated.
    pub log_message: Option<String>,
    /// false keeps the breakpoint but switches it off (default true).
    pub enabled: Option<bool>,
    /// Which threads stop (SPEC-0127 v3): `all`, `thread` or `none` (log and go on); omitted:
    /// as the debugger does.
    pub suspend: Option<String>,
    /// Write "Breakpoint hit" with the place to the debug console.
    pub log_hit: Option<bool>,
    /// Write the call stack to the debug console.
    pub log_stack: Option<bool>,
    /// Remove the breakpoint after its first hit.
    pub remove_once_hit: Option<bool>,
    /// Inactive until the breakpoint `path:line` (workspace-relative, 1-based) was hit.
    pub depends_on: Option<String>,
    /// After that hit stay active (default false: wait for it again after each own hit).
    pub depends_keep: Option<bool>,
    /// Only for these objects: ids as the values show them (`33`, `0x1f`).
    pub instance_filter: Option<String>,
    /// Only in these classes: patterns with `*`, `-` before one excludes it.
    pub class_filter: Option<String>,
    /// Only when called from these methods (`Class.method` patterns, `-` excludes).
    pub caller_filter: Option<String>,
    /// Remove the breakpoint instead (default false).
    pub remove: Option<bool>,
    /// Remove every line breakpoint of `path`, or of the whole workspace when `path` is `.`, with
    /// their properties; `line` is not read (SPEC-0127 v15 behaviour 32, default false).
    pub remove_all: Option<bool>,
    /// Only return what would be saved (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `set_special_breakpoints`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SetSpecialBreakpointsArgs {
    /// Stop when an exception is thrown, caught or not.
    pub caught: Option<bool>,
    /// Stop when an exception is not caught.
    pub uncaught: Option<bool>,
    /// Only for these exception types (adapter syntax); empty: any exception.
    pub exception_types: Option<String>,
    /// Method or function breakpoints; replaces the saved ones when given.
    pub functions: Option<Vec<FunctionBreakpointArg>>,
    /// Exceptions only where thrown in these classes (Java): patterns with `*`, `-` excludes.
    pub exception_classes: Option<String>,
    /// Field watchpoints (SPEC-0146 v3); replaces the saved ones when given.
    pub fields: Option<Vec<FieldWatchpointArg>>,
    /// The language whose exception settings `caught`, `uncaught`, `exception_types` and
    /// `exception_classes` change (SPEC-0146 v6): `java`, `python`, `javascript`, `native` or
    /// `go`; without it the shared setting every language without its own uses.
    pub language: Option<String>,
    /// Only return what would be saved (default true).
    pub dry_run: Option<bool>,
}

/// A field watchpoint.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FieldWatchpointArg {
    /// The field: `pkg.Class.field` or java-debug's `pkg.Class$Inner#field`.
    pub field: String,
    /// `write` (default), `read` or `readWrite`.
    pub access: Option<String>,
    /// Expression that must be true for the program to stop.
    pub condition: Option<String>,
}

/// A method or function breakpoint.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FunctionBreakpointArg {
    /// Name in the adapter's syntax: `main`, `Shapes::area`, `com.acme.Shop.total`.
    pub name: String,
    /// Expression that must be true for the program to stop.
    pub condition: Option<String>,
    /// Stop on entry (default true; SPEC-0146 v6).
    pub entry: Option<bool>,
    /// Stop after the method returned (default false; emulated with a step out).
    pub exit: Option<bool>,
    /// false keeps it saved but switched off (default true).
    pub enabled: Option<bool>,
    /// Workspace-relative file of the method's header line, for the gutter mark.
    pub file: Option<String>,
    /// 1-based header line in `file`.
    pub line: Option<usize>,
}

#[tool_router(router = breakpoint_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Breakpoints saved for this workspace, as the editor's gutter and the Breakpoints dialog show them: file, 1-based line, condition, pass count (hit_condition), log message, enabled. The Debug action of the window starts with these."
    )]
    async fn saved_breakpoints(&self) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let lines = ferris_idea_debugger::saved::load_breakpoints(root);
        let props = ferris_idea_debugger::saved::load_breakpoint_props(root);
        let list: Vec<serde_json::Value> = lines
            .iter()
            .flat_map(|(path, ls)| {
                let props = props.get(path);
                ls.iter().map(move |l| {
                    let p = props.and_then(|m| m.get(l)).cloned().unwrap_or_default();
                    serde_json::json!({
                        "path": path.strip_prefix(root).unwrap_or(path).display().to_string(),
                        "line": l + 1,
                        "condition": p.condition,
                        "hit_condition": p.hit_condition,
                        "log_message": p.log_message,
                        "enabled": !p.disabled,
                        "rules": relative_rules(root, p.rules),
                    })
                })
            })
            .collect();
        json_result(serde_json::json!({
            "breakpoints": list,
            "special": ferris_idea_debugger::saved::load_special_breakpoints(root),
        }))
    }

    #[tool(
        description = "Exception and method breakpoints of this workspace, as the Breakpoints dialog shows them: stop on caught and/or uncaught exceptions (optionally only `exception_types`), and on entry or exit of functions (a given list replaces the saved one). With `language` only that language's exception settings, else the shared ones. Omitted fields keep their saved value. Dry run by default: returns what would be saved. Used by the window's Debug action and `debug_start` with `saved_breakpoints: true` where the adapter can."
    )]
    async fn set_special_breakpoints(
        &self,
        Parameters(args): Parameters<SetSpecialBreakpointsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let mut special = ferris_idea_debugger::saved::load_special_breakpoints(root);
        // One language's exception settings (SPEC-0146 v6 behaviour 15), else the shared ones.
        let language = match args.language.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(l) => {
                if !ferris_idea_debugger::EXCEPTION_LANGUAGES
                    .iter()
                    .any(|(key, _)| *key == l)
                {
                    let keys: Vec<&str> = ferris_idea_debugger::EXCEPTION_LANGUAGES
                        .iter()
                        .map(|(k, _)| *k)
                        .collect();
                    return Err(McpError::invalid_params(
                        format!("unknown language `{l}` ({})", keys.join(", ")),
                        None,
                    ));
                }
                Some(l.to_owned())
            }
        };
        let mut e = match &language {
            Some(l) => special.exceptions_of(l),
            // The shared setting itself, not a language's.
            None => ferris_idea_debugger::LanguageExceptions {
                caught: special.caught,
                uncaught: special.uncaught,
                exception_condition: special.exception_condition.clone(),
                exception_classes: special.exception_classes.clone(),
            },
        };
        if let Some(c) = args.caught {
            e.caught = c;
        }
        if let Some(u) = args.uncaught {
            e.uncaught = u;
        }
        if let Some(t) = args.exception_types {
            e.exception_condition = t.trim().to_owned();
        }
        // SPEC-0146 v3.
        if let Some(c) = args.exception_classes {
            e.exception_classes = c.trim().to_owned();
        }
        match &language {
            Some(l) => {
                special.languages.insert(l.clone(), e);
            }
            None => {
                special.caught = e.caught;
                special.uncaught = e.uncaught;
                special.exception_condition = e.exception_condition;
                special.exception_classes = e.exception_classes;
            }
        }
        if let Some(functions) = args.functions {
            let mut list = Vec::new();
            for f in functions.into_iter().filter(|f| !f.name.trim().is_empty()) {
                let entry = f.entry.unwrap_or(true);
                let exit = f.exit.unwrap_or(false);
                if !entry && !exit {
                    return Err(McpError::invalid_params(
                        format!("{}: entry and exit cannot both be false", f.name.trim()),
                        None,
                    ));
                }
                let file = match f.file.as_deref() {
                    Some(rel) => Some(self.resolve(rel)?),
                    None => None,
                };
                list.push(ferris_idea_debugger::FunctionBreakpoint {
                    name: f.name.trim().to_owned(),
                    condition: f.condition.filter(|c| !c.trim().is_empty()),
                    entry,
                    exit,
                    disabled: f.enabled == Some(false),
                    line: file.as_ref().and(f.line.map(|l| l.saturating_sub(1))),
                    file,
                });
            }
            special.functions = list;
        }
        if let Some(fields) = args.fields {
            special.fields = fields
                .into_iter()
                .filter(|f| !f.field.trim().is_empty())
                .map(|f| ferris_idea_debugger::FieldWatchpoint {
                    field: f.field.trim().to_owned(),
                    access: f.access.unwrap_or_default(),
                    condition: f.condition.filter(|c| !c.trim().is_empty()),
                })
                .collect();
        }
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({ "dry_run": true, "special": special }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        ferris_idea_debugger::saved::save_special_breakpoints(root, &special);
        json_result(serde_json::json!({ "saved": true, "special": special }))
    }

    #[tool(
        description = "Add, change or remove a saved breakpoint of this workspace: 1-based line with an optional condition, pass count (hit_condition), log message (logs instead of stopping) and enabled=false to keep it switched off; remove=true removes it; remove_all=true removes every breakpoint of path (`.`: of the whole workspace) and reports how many. dry_run defaults to true and returns the breakpoint as it would be saved. A window opened afterwards shows it; a window that is already open keeps its own list."
    )]
    async fn set_breakpoint(
        &self,
        Parameters(args): Parameters<SetBreakpointArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_debugger::saved::{
            BreakpointProps, load_breakpoint_props, load_breakpoints, save_all,
        };
        // Remove All Breakpoints (in File), SPEC-0127 v15 behaviour 32.
        if args.remove_all.unwrap_or(false) {
            let root = self.workspace.root();
            let file = match args.path.trim() {
                "." | "" => None,
                p => {
                    let f = self.resolve(p)?;
                    if !f.is_file() {
                        return Err(McpError::invalid_params(
                            format!("{p} is not a file (`.` for the whole workspace)"),
                            None,
                        ));
                    }
                    Some(root.join(f.strip_prefix(root).unwrap_or(&f)))
                }
            };
            let mut lines = load_breakpoints(root);
            let mut all = load_breakpoint_props(root);
            let removed =
                ferris_idea_debugger::saved::remove_all(&mut lines, &mut all, file.as_deref());
            let dry_run = args.dry_run.unwrap_or(true);
            if !dry_run {
                self.require(ferris_idea_core::Grant::Write).await?;
                save_all(root, &lines, &all);
            }
            return json_result(serde_json::json!({
                "dry_run": dry_run, "remove_all": true, "removed": removed,
            }));
        }
        let file = self.resolve(&args.path)?;
        if !file.is_file() {
            return Err(McpError::invalid_params(
                format!("{} is not a file", args.path),
                None,
            ));
        }
        if args.line == 0 {
            return Err(McpError::invalid_params("lines start at 1", None));
        }
        let root = self.workspace.root();
        let rel = file.strip_prefix(root).unwrap_or(&file).to_path_buf();
        let path = root.join(&rel);
        let line = args.line - 1;
        let remove = args.remove.unwrap_or(false);
        let suspend = match args.suspend.as_deref().map(str::trim) {
            None | Some("") | Some("default") => None,
            Some("all") => Some(ferris_idea_debugger::Suspend::All),
            Some("thread") => Some(ferris_idea_debugger::Suspend::Thread),
            Some("none") => Some(ferris_idea_debugger::Suspend::None),
            Some(other) => {
                return Err(McpError::invalid_params(
                    format!("suspend `{other}`: all, thread or none"),
                    None,
                ));
            }
        };
        let text = |s: Option<String>| s.filter(|s| !s.trim().is_empty());
        let depends_on = match text(args.depends_on) {
            Some(d) => {
                let Some((p, l)) = ferris_idea_debugger::breakpoint_place(&d) else {
                    return Err(McpError::invalid_params(
                        "depends_on is `path:line` (1-based)",
                        None,
                    ));
                };
                Some(format!(
                    "{}:{l}",
                    self.resolve(&p.to_string_lossy())?.display()
                ))
            }
            None => None,
        };
        let props = BreakpointProps {
            condition: args.condition.filter(|s| !s.trim().is_empty()),
            hit_condition: args.hit_condition.filter(|s| !s.trim().is_empty()),
            log_message: args.log_message.filter(|s| !s.trim().is_empty()),
            disabled: !args.enabled.unwrap_or(true),
            // SPEC-0127 v3.
            rules: ferris_idea_debugger::BreakpointRules {
                suspend,
                log_hit: args.log_hit.unwrap_or(false),
                log_stack: args.log_stack.unwrap_or(false),
                remove_once_hit: args.remove_once_hit.unwrap_or(false),
                depends_on,
                depends_keep: args.depends_keep.unwrap_or(false),
                instance_filter: text(args.instance_filter),
                class_filter: text(args.class_filter),
                caller_filter: text(args.caller_filter),
            },
        };
        let mut lines = load_breakpoints(root);
        let mut all = load_breakpoint_props(root);
        let existed = lines.get(&path).is_some_and(|l| l.contains(&line));
        if remove && !existed {
            return Err(McpError::invalid_params(
                format!("no breakpoint at {}:{}", rel.display(), args.line),
                None,
            ));
        }
        let shown = serde_json::json!({
            "path": rel.display().to_string(),
            "line": args.line,
            "condition": props.condition,
            "hit_condition": props.hit_condition,
            "log_message": props.log_message,
            "enabled": !props.disabled,
            "rules": relative_rules(root, props.rules.clone()),
        });
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true, "existed": existed, "remove": remove, "breakpoint": shown,
            }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        let entry = lines.entry(path.clone()).or_default();
        entry.retain(|l| *l != line);
        if !remove {
            entry.push(line);
            entry.sort_unstable();
        }
        if entry.is_empty() {
            lines.remove(&path);
        }
        let file_props = all.entry(path.clone()).or_default();
        if remove || props.is_plain() {
            file_props.remove(&line);
        } else {
            file_props.insert(line, props);
        }
        if file_props.is_empty() {
            all.remove(&path);
        }
        save_all(root, &lines, &all);
        json_result(serde_json::json!({
            "dry_run": false, "existed": existed, "remove": remove, "breakpoint": shown,
        }))
    }
}
