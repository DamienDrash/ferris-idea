//! The profiler tools of the MCP server: profile a run or attach to a process, the last profile and
//! the processes that can be profiled. Their own tool router and their own rows of the effects
//! table, the groups and the sources of untrusted text: `build.rs` finds them (ADR-0035). Moved
//! out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Change, Dry, RUN, Reach, TRUSTED, ToolEffect, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("profile_attach", &[Change::Processes], Dry::DryRun(true), &[Reach::Process], &[RUN]),
    tool("profile_last", &[], Dry::None, &[], &[]),
    tool("profile_processes", &[], Dry::None, &[Reach::Process], &[]),
    tool("profile_run", &[Change::Processes], Dry::DryRun(true), &[Reach::Process], &[RUN, TRUSTED]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("profile_attach", Group::Run),
    ("profile_last", Group::Run),
    ("profile_processes", Group::Run),
    ("profile_run", Group::Run),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("profile_attach", &[S::Process]),
    ("profile_last", &[S::Process]),
    ("profile_processes", &[S::Process]),
    ("profile_run", &[S::Process]),
];

/// Arguments of `profile_run`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProfileRunArgs {
    /// Name of the run configuration in `.ferris-idea/run.toml`.
    pub name: String,
    /// Only return what would run (default true).
    pub dry_run: Option<bool>,
    /// `cpu` (default) or `memory` (SPEC-0250).
    pub kind: Option<String>,
    /// Project code only (default false).
    pub only_project: Option<bool>,
    /// Workspace-relative file: add its per-line costs as `lines`.
    pub file: Option<String>,
    /// `cpu` (default) or `total` (Java only).
    pub time: Option<String>,
    /// Add the recording's events, at most 500 (default false).
    pub events: Option<bool>,
}

/// Arguments of `profile_attach`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProfileAttachArgs {
    /// Process id of one of the user's processes (see `profile_processes`).
    pub pid: u32,
    /// Seconds to record (default 10, 1–120).
    pub seconds: Option<u64>,
    /// `cpu` (default, sampling) or `memory` (heap snapshot, macOS).
    pub kind: Option<String>,
    /// Only return what would run (default true).
    pub dry_run: Option<bool>,
    /// Project code only (default false).
    pub only_project: Option<bool>,
    /// Workspace-relative file: add its per-line costs as `lines`.
    pub file: Option<String>,
    /// `cpu` (default) or `total` (Java only).
    pub time: Option<String>,
    /// Add the recording's events, at most 500 (default false).
    pub events: Option<bool>,
}

/// `cpu` or `memory`.
fn profile_kind(kind: Option<&str>) -> Result<ferris_idea_profiler::Kind, McpError> {
    match kind.unwrap_or("cpu") {
        "cpu" => Ok(ferris_idea_profiler::Kind::Cpu),
        "memory" => Ok(ferris_idea_profiler::Kind::Memory),
        other => Err(McpError::invalid_params(
            format!("kind must be cpu or memory, not {other}"),
            None,
        )),
    }
}

/// Arguments of `profile_last`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProfileLastArgs {
    /// Smallest share of the run a call tree node must have, in percent (default 1).
    pub min_percent: Option<f64>,
    /// Deepest call tree level returned (default 16, at most 64).
    pub max_depth: Option<usize>,
    /// Project code only (default false).
    pub only_project: Option<bool>,
    /// Workspace-relative file: add its per-line costs as `lines`.
    pub file: Option<String>,
    /// `cpu` (default) or `total` (Java only).
    pub time: Option<String>,
    /// Add the recording's events, at most 500 (default false).
    pub events: Option<bool>,
}

/// What a profile answer holds besides the run (`SPEC-0120` v5 behaviour 9).
struct ProfileShape<'a> {
    /// Smallest share of a call tree node, in percent.
    min_percent: f64,
    /// Deepest call tree level.
    max_depth: usize,
    /// Only the project's code (behaviour 12).
    only_project: bool,
    /// The workspace root and the workspace-relative file whose line costs are asked for.
    lines: Option<(&'a Path, PathBuf)>,
    /// Total time instead of CPU time (`SPEC-0120` v6 behaviour 13).
    total: bool,
    /// Add the events (v6 behaviour 16).
    events: bool,
}

/// `cpu` or `total` (`SPEC-0120` v6 behaviour 16): whether total time is asked for.
fn profile_time(time: Option<&str>) -> Result<bool, McpError> {
    match time.unwrap_or("cpu") {
        "cpu" => Ok(false),
        "total" => Ok(true),
        other => Err(McpError::invalid_params(
            format!("time must be cpu or total, not {other}"),
            None,
        )),
    }
}

/// Refuses total time for a profile that has none, naming its engine.
fn check_total(engine: &str, has_total: bool, total: bool) -> Result<(), McpError> {
    if total && !has_total {
        return Err(McpError::invalid_params(
            format!(
                "this {engine} profile has no total time: only Java profiles (JFR) record it; \
                 ask for time `cpu`"
            ),
            None,
        ));
    }
    Ok(())
}

/// The costs per line of the project file `relative` (`SPEC-0120` v5 behaviour 10): granularity,
/// whether the file on disk still has the digest kept with the profile, and the costs by line.
fn profile_lines(
    run: &ferris_idea_profiler::ProfileRun,
    root: &Path,
    relative: &Path,
    total: bool,
) -> serde_json::Value {
    let p = run.profile.of_time(total);
    let mut index = ferris_idea_profiler::SourceIndex::new(root);
    let costs: Vec<ferris_idea_profiler::LineCost> = p
        .line_costs()
        .into_iter()
        .filter(|c| index.project_file(&c.file).as_deref() == Some(relative))
        .collect();
    let now = std::fs::read(root.join(relative))
        .ok()
        .map(|b| ferris_idea_core::sha256_hex(&b));
    let matches = !costs.is_empty()
        && costs
            .iter()
            .all(|c| now.is_some() && run.sources.get(&c.file) == now.as_ref());
    let percent = |cost: f64| {
        if p.total > 0.0 {
            (cost / p.total * 1000.0).round() / 10.0
        } else {
            0.0
        }
    };
    let time_ms = |cost: f64| match (run.kind, p.unit) {
        (ferris_idea_profiler::Kind::Cpu, ferris_idea_profiler::Unit::Samples) if p.total > 0.0 => {
            Some((cost / p.total * run.millis as f64).round())
        }
        (ferris_idea_profiler::Kind::Cpu, ferris_idea_profiler::Unit::Seconds) => {
            Some((cost * 1000.0).round())
        }
        _ => None,
    };
    let mut rows: Vec<serde_json::Value> = costs
        .iter()
        .map(|c| {
            let mut row = serde_json::json!({
                "line": c.line,
                "function": c.function,
                "total": c.total,
                "self": c.self_cost,
                "total_percent": percent(c.total),
                "self_percent": percent(c.self_cost),
            });
            if let Some(ms) = time_ms(c.total) {
                row["time_ms"] = ms.into();
            }
            row
        })
        .collect();
    rows.sort_by_key(|r| r["line"].as_u64());
    serde_json::json!({
        "file": relative.to_string_lossy().replace('\\', "/"),
        "granularity": if p.engine == "cProfile" { "function" } else { "line" },
        "matches": matches,
        "costs": rows,
    })
}

/// A profile run as answered to agents: summary, hot spots and the pruned call tree, each frame
/// with `in_project`; with `only_project` the project's hot spots and the folded tree, with a
/// file its costs per line (`SPEC-0120` v5 behaviour 9).
fn profile_json(run: &ferris_idea_profiler::ProfileRun, shape: &ProfileShape) -> serde_json::Value {
    let p = run.profile.of_time(shape.total);
    let hot: Vec<_> = ferris_idea_profiler::hot_spots(p)
        .into_iter()
        .filter(|h| !shape.only_project || h.in_project)
        .take(25)
        .collect();
    let folded = shape.only_project.then(|| p.project_only());
    let tree = folded.as_ref().unwrap_or(p);
    let mut out = serde_json::json!({
        "engine": p.engine,
        "kind": run.kind,
        "attached": run.attached,
        "exit_unknown": run.exit_unknown,
        "unit": p.unit,
        "total": p.total,
        "command": run.plan.command,
        "exit_code": run.exit_code,
        "timed_out": run.timed_out,
        "millis": run.millis,
        "notes": p.notes,
        "output": run.output,
        "hot_spots": hot,
        "only_project": shape.only_project,
        "call_tree": tree.pruned(shape.min_percent / 100.0, shape.max_depth),
        "time": if shape.total { "total" } else { "cpu" },
        "times": if run.profile.total_time.is_some() {
            vec!["cpu", "total"]
        } else {
            vec!["cpu"]
        },
    });
    if let Some(t) = &run.profile.timeline {
        out["timeline"] = t
            .lanes
            .iter()
            .map(|l| {
                serde_json::json!({
                    "thread": l.thread,
                    "start_ms": l.start_ms.round(),
                    "end_ms": l.end_ms.round(),
                    "samples": l.samples,
                    "waited_ms": l.waited_ms.round(),
                })
            })
            .collect();
        out["events_count"] = (t.events.len() + t.dropped).into();
        if shape.events {
            out["events"] = t
                .events
                .iter()
                .take(500)
                .map(|e| {
                    let frame = e.frame().map(|f| {
                        serde_json::json!({
                            "function": f.name,
                            "file": f.location.as_ref().map(|(file, _)| file),
                            "line": f.location.as_ref().map(|(_, line)| line),
                            "in_project": f.in_project,
                        })
                    });
                    serde_json::json!({
                        "kind": e.kind,
                        "thread": e.thread,
                        "start_ms": (e.start_ms * 10.0).round() / 10.0,
                        "duration_ms": (e.duration_ms * 10.0).round() / 10.0,
                        "detail": e.detail,
                        "frame": frame,
                    })
                })
                .collect();
        }
    }
    if let Some((root, relative)) = &shape.lines {
        out["lines"] = profile_lines(run, root, relative, shape.total);
    }
    out
}

#[tool_router(router = profile_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Profile a run configuration from `.ferris-idea/run.toml` for CPU (default) or memory: before-launch configurations run normally, then the configuration runs once under a profiler (cProfile/tracemalloc for Python, JDK Flight Recorder for Java, `sample`/`leaks` on macOS, `perf`/Massif on Linux; Java memory refused). Dry run by default: returns profiler and command. dry_run=false needs the user-granted `run` right, runs within the configuration's timeout and returns exit code, duration, the 25 hottest functions by self cost and the call tree pruned to nodes of at least 1 %; nodes carry `in_project`. Java profiles also have `time: total` (wall time, waits included), a `timeline` per thread and, with `events: true`, the recording's events (GC, sleeps, waits, I/O, threads). Kept in `.ferris-idea/profiles/`, shown in the Profiler tool window, logged in the agent log."
    )]
    async fn profile_run(
        &self,
        Parameters(args): Parameters<ProfileRunArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root().to_path_buf();
        let configs = ferris_idea_core::load_run_configs(&root);
        if !configs.problems.is_empty() {
            return Err(McpError::invalid_params(
                format!(
                    "{} has problems: {}",
                    ferris_idea_core::RUN_FILE,
                    configs.problems.join("; ")
                ),
                None,
            ));
        }
        let steps = ferris_idea_core::run_plan(&root, &configs, &args.name)
            .map_err(|e| McpError::invalid_params(e, None))?;
        let last = steps
            .last()
            .ok_or_else(|| McpError::invalid_params("nothing to run", None))?;
        let kind = profile_kind(args.kind.as_deref())?;
        let total = profile_time(args.time.as_deref())?;
        let plan = ferris_idea_profiler::plan_kind(
            &ferris_idea_profiler::ProfileTarget {
                command: last.command.clone(),
                cwd: root.join(&last.cwd),
                env: Default::default(),
            },
            kind,
        )
        .map_err(|e| McpError::invalid_params(e, None))?;
        check_total(
            &format!("{:?}", plan.engine),
            plan.engine == ferris_idea_profiler::Engine::Jfr
                && kind == ferris_idea_profiler::Kind::Cpu,
            total,
        )?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "kind": kind,
                "before": steps[..steps.len() - 1].iter().map(|s| &s.name).collect::<Vec<_>>(),
                "engine": plan.engine,
                "would_run": plan.command,
                "timeout": last.timeout,
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()?;
        let name = args.name.clone();
        let run_root = root.clone();
        let run = tokio::task::spawn_blocking(move || {
            ferris_idea_profiler::profile_config_kind(&run_root, &configs, &name, kind)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "profile_run",
                "name": args.name,
                "kind": kind,
                "command": plan.command,
                "ok": run.is_ok(),
                "exit_code": run.as_ref().ok().and_then(|r| r.exit_code),
            }),
        )?;
        let run = run.map_err(|e| McpError::invalid_params(e, None))?;
        let lines = self.profile_file(args.file.as_deref())?;
        let mut out = profile_json(
            &run,
            &ProfileShape {
                min_percent: 1.0,
                max_depth: 16,
                only_project: args.only_project.unwrap_or(false),
                lines: lines.as_ref().map(|(r, f)| (r.as_path(), f.clone())),
                total,
                events: args.events.unwrap_or(false),
            },
        );
        out["dry_run"] = serde_json::json!(false);
        json_result(out)
    }

    #[tool(
        description = "The workspace's last profile (CPU, memory or attached, from the Profiler tool window, `profile_run` or `profile_attach`), read from `.ferris-idea/profiles/last.json` without running anything: engine, unit (samples = milliseconds, or seconds), command, exit code, duration, notes, the 25 hottest functions by self cost with file and line, and the pruned call tree. Nodes carry `in_project`; `only_project` and `file` narrow to the project's code and add per-line costs; for Java profiles `time: total` counts wall time and `events: true` adds the recording's events next to the per-thread `timeline`."
    )]
    async fn profile_last(
        &self,
        Parameters(args): Parameters<ProfileLastArgs>,
    ) -> Result<CallToolResult, McpError> {
        let dir = self
            .workspace
            .root()
            .join(ferris_idea_profiler::PROFILES_DIR);
        let Some(run) = ferris_idea_profiler::last_profile(&dir) else {
            return Err(McpError::invalid_params(
                "no profile yet: run `profile_run` or Profile in the IDE first",
                None,
            ));
        };
        let lines = self.profile_file(args.file.as_deref())?;
        let total = profile_time(args.time.as_deref())?;
        check_total(&run.profile.engine, run.profile.total_time.is_some(), total)?;
        json_result(profile_json(
            &run,
            &ProfileShape {
                min_percent: args.min_percent.unwrap_or(1.0).clamp(0.0, 100.0),
                max_depth: args.max_depth.unwrap_or(16).clamp(1, 64),
                only_project: args.only_project.unwrap_or(false),
                lines: lines.as_ref().map(|(r, f)| (r.as_path(), f.clone())),
                total,
                events: args.events.unwrap_or(false),
            },
        ))
    }

    #[tool(
        description = "The user's own processes that the profiler can attach to, newest first: pid, command line and `refused` with the reason for processes that must not be attached to (JetBrains IDEs are always refused). Nothing is attached."
    )]
    async fn profile_processes(&self) -> Result<CallToolResult, McpError> {
        let list = tokio::task::spawn_blocking(ferris_idea_profiler::processes)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::internal_error(e, None))?;
        // Only the program: arguments may hold secrets (SEC-10, as `dap.processes`).
        let list: Vec<serde_json::Value> = list
            .into_iter()
            .map(|p| {
                let program = p
                    .command
                    .split_whitespace()
                    .next()
                    .and_then(|c| c.rsplit('/').next())
                    .unwrap_or_default()
                    .to_owned();
                let mut v = serde_json::json!({ "pid": p.pid, "command": program });
                if let Some(why) = p.refused {
                    v["refused"] = why.into();
                }
                v
            })
            .collect();
        json_result(serde_json::json!({ "processes": list }))
    }

    #[tool(
        description = "Attach the profiler to one of the user's running processes without restarting it: `cpu` samples from outside (macOS `sample`, Linux `perf`), `memory` takes a heap snapshot by class (macOS `heap`). Nothing is loaded into the process; JetBrains IDEs are refused. Dry run by default: returns tool and command. dry_run=false needs the user-granted `run` right, is logged, keeps the profile in `.ferris-idea/profiles/` and returns it as `profile_run` does."
    )]
    async fn profile_attach(
        &self,
        Parameters(args): Parameters<ProfileAttachArgs>,
    ) -> Result<CallToolResult, McpError> {
        let kind = profile_kind(args.kind.as_deref())?;
        let total = profile_time(args.time.as_deref())?;
        // Attaching samples from outside (`sample`, `perf`, `heap`): no total time.
        check_total("attached", false, total)?;
        let seconds = args.seconds.unwrap_or(10);
        let pid = args.pid;
        let process = tokio::task::spawn_blocking(move || ferris_idea_profiler::attachable(pid))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| McpError::invalid_params(e, None))?;
        let plan = ferris_idea_profiler::attach_plan(pid, seconds, kind)
            .map_err(|e| McpError::invalid_params(e, None))?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "process": process,
                "engine": plan.engine,
                "would_run": plan.command,
            }));
        }
        self.require(ferris_idea_core::Grant::Run).await?;
        let root = self.workspace.root().to_path_buf();
        let dir = root.join(ferris_idea_profiler::PROFILES_DIR);
        let run = tokio::task::spawn_blocking(move || {
            ferris_idea_profiler::attach(pid, seconds, kind, &dir)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "profile_attach",
                "pid": pid,
                "command": process.command,
                "kind": kind,
                "ok": run.is_ok(),
            }),
        )?;
        let run = run.map_err(|e| McpError::invalid_params(e, None))?;
        let lines = self.profile_file(args.file.as_deref())?;
        let mut out = profile_json(
            &run,
            &ProfileShape {
                min_percent: 1.0,
                max_depth: 16,
                only_project: args.only_project.unwrap_or(false),
                lines: lines.as_ref().map(|(r, f)| (r.as_path(), f.clone())),
                total,
                events: args.events.unwrap_or(false),
            },
        );
        out["dry_run"] = serde_json::json!(false);
        json_result(out)
    }
}
