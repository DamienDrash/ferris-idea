//! The debugger tools of the MCP server: the known debug adapters, sessions, stepping, breakpoints,
//! variables, memory, threads and hot swap. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

/// The tools of this module split into one capability per operation (`SPEC-0361` v3.2
/// behaviours 25, 31): every value needs the `debug` right, as the tool checks it first; `wait`
/// resumes nothing.
#[rustfmt::skip]
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{bound, split};
    use crate::effects::{Change as C, DEBUG, Dry};
    const RESUMES: &[C] = &[C::Ide, C::Processes];
    &[split("debug_resume", "action", &[
        bound("continue", Some("continue"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("next", Some("next"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("step_in", Some("step_in"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("step_out", Some("step_out"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("force_next", Some("force_next"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("step_in_target", Some("step_in_target"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("step_out_block", Some("step_out_block"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("resume_all", Some("resume_all"), RESUMES, Dry::None, &[], &[DEBUG]),
        bound("wait", Some("wait"), &[], Dry::None, &[], &[DEBUG]),
    ])]
};

/// At most this many debug sessions are open at once.
const MAX_DEBUG_SESSIONS: usize = 4;

/// Waits for `session` to stop or end, remembers the stopped thread and describes the state with
/// the output so far (as `debug_resume` answers).
fn debug_state(
    session: &mut ferris_idea_debugger::DebugSession,
    thread: &mut Option<i64>,
    wait: std::time::Duration,
) -> Result<serde_json::Value, String> {
    let mut state = session
        .wait_state(wait, DEBUG_FRAMES)
        .map_err(|e| e.to_string())?;
    name_exception(session, &mut state);
    *thread = match &state {
        ferris_idea_debugger::StopState::Stopped { thread_id, .. } => Some(*thread_id),
        _ => None,
    };
    Ok(serde_json::json!({
        "state": state,
        "output": session.output(),
        "console": session.console(),
    }))
}

/// A breakpoint for `debug_start`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugBreakpointArg {
    /// Workspace-relative source file.
    pub path: String,
    /// 1-based line.
    pub line: u64,
    /// Stop only when this expression is true.
    pub condition: Option<String>,
    /// Stop only on this hit count (adapter syntax, e.g. `3` or `>= 3`).
    pub hit_condition: Option<String>,
    /// Log this message (`{expr}` interpolated) instead of stopping.
    pub log_message: Option<String>,
    /// false switches the breakpoint off (default true).
    pub enabled: Option<bool>,
}

/// A line breakpoint of `debug_breakpoints`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugLineBreakpointArg {
    /// 1-based line.
    pub line: u64,
    /// Stop only when this expression is true.
    pub condition: Option<String>,
    /// Stop only on this hit count (adapter syntax, e.g. `3` or `>= 3`).
    pub hit_condition: Option<String>,
    /// Log this message (`{expr}` interpolated) instead of stopping.
    pub log_message: Option<String>,
    /// false switches the breakpoint off (default true).
    pub enabled: Option<bool>,
}

/// Arguments of `debug_breakpoints`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugBreakpointsArgs {
    /// Session id.
    pub session: u64,
    /// Workspace-relative source file whose line breakpoints are replaced; omitted: only list.
    pub path: Option<String>,
    /// The file's line breakpoints from now on (empty: none). Needs `path`.
    pub breakpoints: Option<Vec<DebugLineBreakpointArg>>,
}

/// The line breakpoint a debugging tool was given; text that is empty counts as not given.
fn source_breakpoint(
    line: u64,
    condition: Option<String>,
    hit_condition: Option<String>,
    log_message: Option<String>,
) -> ferris_idea_debugger::SourceBreakpoint {
    let text = |s: Option<String>| s.filter(|s| !s.trim().is_empty());
    ferris_idea_debugger::SourceBreakpoint {
        line,
        condition: text(condition),
        hit_condition: text(hit_condition),
        log_message: text(log_message),
        ..Default::default()
    }
}

/// The exception and function breakpoints a debugging tool was given (`SPEC-0146` behaviour 6),
/// on top of `base` (the workspace's saved ones, or none): what is not given stays as in `base`.
fn special_breakpoints(
    mut base: ferris_idea_debugger::SpecialBreakpoints,
    exception_breakpoints: Option<&str>,
    exception_types: Option<&str>,
    function_breakpoints: Option<&[String]>,
) -> Result<ferris_idea_debugger::SpecialBreakpoints, McpError> {
    match exception_breakpoints {
        None | Some("") => {}
        Some("none") => (base.caught, base.uncaught) = (false, false),
        Some("caught") => (base.caught, base.uncaught) = (true, false),
        Some("uncaught") => (base.caught, base.uncaught) = (false, true),
        Some("both") => (base.caught, base.uncaught) = (true, true),
        Some(other) => {
            return Err(McpError::invalid_params(
                format!("exception_breakpoints `{other}`: caught, uncaught, both or none"),
                None,
            ));
        }
    }
    if let Some(types) = exception_types {
        base.exception_condition = types.trim().to_owned();
    }
    if let Some(functions) = function_breakpoints {
        base.functions = functions
            .iter()
            .filter(|n| !n.trim().is_empty())
            .map(|name| ferris_idea_debugger::FunctionBreakpoint {
                name: name.trim().to_owned(),
                ..ferris_idea_debugger::FunctionBreakpoint::default()
            })
            .collect();
    }
    Ok(base)
}

/// Names the exception of a stop on one (`SPEC-0146` behaviour 5): `exception: <type or
/// description>` where the adapter can tell.
fn name_exception(
    session: &mut ferris_idea_debugger::DebugSession,
    state: &mut ferris_idea_debugger::StopState,
) {
    if let ferris_idea_debugger::StopState::Stopped {
        reason, thread_id, ..
    } = state
        && reason == "exception"
        && let Some(info) = session.exception_info(*thread_id)
    {
        *reason = format!("exception: {info}");
    }
}

/// Arguments of `debug_start`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugStartArgs {
    /// Workspace-relative program built with debug information.
    pub program: String,
    /// Program arguments.
    pub args: Option<Vec<String>>,
    /// Workspace-relative working directory (default the root).
    pub cwd: Option<String>,
    /// Breakpoints set before the program runs.
    pub breakpoints: Option<Vec<DebugBreakpointArg>>,
    /// Stop at the program entry (default false).
    pub stop_on_entry: Option<bool>,
    /// Path pairs [as built, as on disk], for a program built through a symbolic link. See
    /// `pending_breakpoints` in the state.
    pub source_map: Option<Vec<Vec<String>>>,
    /// Seconds to wait for the first stop or the end (default 30, at most 300).
    pub wait_seconds: Option<u64>,
    /// Kotlin: the main class (`demo.MainKt`) of the Gradle or Maven project in `program`; build it
    /// first. It runs under kotlin-debug-adapter (SPEC-0132).
    pub main_class: Option<String>,
    /// A script of the `package.json` in the folder `program`. Runs with the package's manager
    /// under js-debug; its Node.js child processes are debugged (SPEC-0168).
    pub npm_script: Option<String>,
    /// Go: debug the tests of package `program` (its folder or a file): a test function's name, or
    /// empty for all. `args` then go to the test binary (SPEC-0039 v7).
    pub go_test: Option<String>,
    /// Stop on exceptions (SPEC-0146): `caught` (every thrown one), `uncaught` or `both`.
    pub exception_breakpoints: Option<String>,
    /// Only for these exception types, in the adapter's syntax (e.g. `java.lang.NullPointerException`).
    pub exception_types: Option<String>,
    /// Stop on entry of these functions or methods (`main`, `Shapes::area`).
    pub function_breakpoints: Option<Vec<String>>,
    /// Also set the workspace's saved breakpoints (default false). As the window's Debug action
    /// does: the line breakpoints with their properties, switched-off ones left out, and the saved
    /// exception, method and field breakpoints where the arguments above give none.
    pub saved_breakpoints: Option<bool>,
    /// Dry run (default true); false needs `debug`.
    pub dry_run: Option<bool>,
}

/// Whether `program` is debugged as Go (SPEC-0039 v7 behaviour 11): a `.go` file, or a folder
/// with a `go.mod` or Go files.
fn is_go_program(program: &std::path::Path) -> bool {
    if program.extension().is_some_and(|e| e == "go") {
        return true;
    }
    program.join("go.mod").is_file()
        || std::fs::read_dir(program).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "go"))
        })
}

/// The words after `go` that `debug_start` stands for: `run <file or folder> <args>`, or for
/// `go_test` and a `_test.go` file `test -v [-run ^Name$] <folder> [-args <args>]`.
fn go_words(program: &std::path::Path, test: Option<&str>, args: &[String]) -> Vec<String> {
    let file = program.extension().is_some_and(|e| e == "go");
    let test_file = file
        && program
            .file_stem()
            .is_some_and(|s| s.to_string_lossy().ends_with("_test"));
    if test.is_none() && !test_file {
        let mut words = vec!["run".to_owned(), program.display().to_string()];
        words.extend(args.iter().cloned());
        return words;
    }
    let folder = if file {
        program.parent().unwrap_or(program)
    } else {
        program
    };
    let mut words = vec!["test".to_owned(), "-v".to_owned()];
    if let Some(name) = test.map(str::trim).filter(|n| !n.is_empty()) {
        // A plain name is that test alone; anything else is go's own pattern.
        let plain = name.chars().all(|c| c.is_alphanumeric() || c == '_');
        words.push("-run".into());
        words.push(if plain {
            format!("^{name}$")
        } else {
            name.to_owned()
        });
    }
    words.push(folder.display().to_string());
    if !args.is_empty() {
        words.push("-args".into());
        words.extend(args.iter().cloned());
    }
    words
}

/// Arguments of `debug_processes`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugProcessesArgs {
    /// Only processes whose name, command line or id contain this.
    pub filter: Option<String>,
    /// At most this many (default 50).
    pub limit: Option<usize>,
}

/// Arguments of `debug_attach`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugAttachArgs {
    /// `native` (lldb-dap), `python` (debugpy), `node` (js-debug), `java` (java-debug, JDWP) or
    /// `go` (Delve).
    pub runtime: String,
    /// Local process id (native, python, node, go).
    pub pid: Option<u32>,
    /// Host of a debug port (default 127.0.0.1 when `port` is given).
    pub host: Option<String>,
    /// Debug port: JDWP, `debugpy --listen`, `node --inspect`, a gdb-remote server or a
    /// `dlv --headless` server (on this machine only).
    pub port: Option<u16>,
    /// Breakpoints set right after attaching.
    pub breakpoints: Option<Vec<DebugBreakpointArg>>,
    /// Stop on exceptions (SPEC-0146): `caught` (every thrown one), `uncaught` or `both`.
    pub exception_breakpoints: Option<String>,
    /// Only for these exception types, in the adapter's syntax.
    pub exception_types: Option<String>,
    /// Stop on entry of these functions or methods.
    pub function_breakpoints: Option<Vec<String>>,
    /// Seconds to wait for the first stop (default 30, at most 300).
    pub wait_seconds: Option<u64>,
    /// Dry run (default true); false needs `debug`.
    pub dry_run: Option<bool>,
}

/// Arguments of `debug_resume`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugResumeArgs {
    /// Session id from `debug_start`.
    pub session: u64,
    /// `continue`, `next`, `step_in`, `step_out`, `force_next` (over breakpoints), `step_in_target`
    /// (with `target`) or `wait` (for the next stop, resuming nothing).
    pub action: String,
    /// For `step_in_target`: an id from `debug_step_targets`.
    pub target: Option<i64>,
    /// Seconds to wait for the next stop or the end (default 30, at most 300).
    pub wait_seconds: Option<u64>,
}

/// Arguments of `debug_pause`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugPauseArgs {
    /// Session id.
    pub session: u64,
    /// Pause every thread (Java) (SPEC-0091 v12).
    pub all: Option<bool>,
    /// Seconds to wait for the stop (default 10, at most 300).
    pub wait_seconds: Option<u64>,
}

/// Arguments of `debug_run_to_line`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugRunToLineArgs {
    /// Session id.
    pub session: u64,
    /// Workspace-relative source file.
    pub path: String,
    /// Line (1-based).
    pub line: u64,
    /// Seconds to wait for the next stop or the end (default 30, at most 300).
    pub wait_seconds: Option<u64>,
    /// Force Run to Cursor: no stop at other breakpoints on the way (default false).
    pub force: Option<bool>,
}

/// Arguments of `debug_step_targets` and `debug_reset_frame`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugFrameArgs {
    /// Session id.
    pub session: u64,
    /// Frame id (default the last stopped thread's top frame).
    pub frame: Option<i64>,
}

/// Arguments of `debug_completions`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugCompletionsArgs {
    /// Session id.
    pub session: u64,
    /// The expression typed so far.
    pub text: String,
    /// 1-based caret column in `text` (default its end).
    pub column: Option<usize>,
    /// Frame id (default the last stopped thread's top frame).
    pub frame: Option<i64>,
}

/// Arguments of `debug_set_variable`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugSetVariableArgs {
    /// Session id.
    pub session: u64,
    /// Name of the variable (or of the field within `reference`).
    pub name: String,
    /// New value in the program's language, e.g. `42`.
    pub value: String,
    /// Frame id of the local variable (default the last stopped thread's top frame).
    pub frame: Option<i64>,
    /// Structured variable whose field `name` is changed instead of a local.
    pub reference: Option<i64>,
}

/// Arguments of `debug_evaluate`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugEvaluateArgs {
    /// Session id.
    pub session: u64,
    /// Expression in the program's language; with `fragment` several statements.
    pub expression: String,
    /// Frame id (default the last stopped thread's top frame).
    pub frame: Option<i64>,
    /// `watch` (default) or `repl` (Python statements run too) (SPEC-0091 v12).
    pub context: Option<String>,
    /// A code fragment of several statements; the last one's value is returned (SPEC-0091 v12).
    pub fragment: Option<bool>,
}

/// Arguments of `debug_registers`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugRegistersArgs {
    /// Session id.
    pub session: u64,
}

/// Arguments of `debug_memory`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugMemoryArgs {
    /// Session id.
    pub session: u64,
    /// Start address, hexadecimal with 0x (e.g. a register's or a pointer's value).
    pub address: String,
    /// Bytes to read (default 256, at most 4096).
    #[serde(default)]
    pub count: Option<u64>,
}

/// Arguments of `debug_disassemble`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugDisassembleArgs {
    /// Session id.
    pub session: u64,
    /// Address, hexadecimal with 0x; default: the top frame's.
    #[serde(default)]
    pub address: Option<String>,
    /// Instructions before the address to start with (default 0, at most 256).
    #[serde(default)]
    pub before: Option<u64>,
    /// Instructions to list (default 32, at most 256).
    #[serde(default)]
    pub count: Option<u64>,
}

/// Arguments of `debug_threads`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugThreadsArgs {
    /// Session id.
    pub session: u64,
    /// Frames per suspended thread (default 20, 0 for none).
    pub frames: Option<usize>,
}

/// Arguments of `debug_inspect`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugInspectArgs {
    /// Session id.
    pub session: u64,
    /// Expression whose value is inspected.
    pub expression: String,
    /// Frame id (default the last stopped thread's top frame).
    pub frame: Option<i64>,
    /// The objects that refer to the value instead (Python).
    pub referring: Option<bool>,
    /// `auto`, `decimal`, `hex`, `binary`, `char`, `text`, `elements` or `entries`.
    pub view: Option<String>,
}

/// Arguments of `debug_hot_swap`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugHotSwapArgs {
    /// Session id.
    pub session: u64,
    /// Workspace-relative sources that changed.
    pub files: Vec<String>,
    /// Seconds the build may take (default 60, at most 300).
    pub wait_seconds: Option<u64>,
}

/// Arguments of `debug_field_watch`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugFieldWatchArgs {
    /// Session id.
    pub session: u64,
    /// Reference of the object whose field is watched.
    pub reference: i64,
    /// The field's name.
    pub name: String,
    /// `write` (default), `read` or `readWrite`.
    pub access: Option<String>,
}

/// Arguments of `debug_renderers`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugRenderersArgs {
    /// Type to give a renderer (its name or simple name); omitted: only list them.
    pub r#type: Option<String>,
    /// Expression shown for the value (`this` in Java, `self` in Python); empty removes the
    /// renderer.
    pub expression: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `debug_variables`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugVariablesArgs {
    /// Session id.
    pub session: u64,
    /// Variable reference from a previous answer (non-zero).
    pub reference: i64,
}

/// Arguments of `debug_stop`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DebugStopArgs {
    /// Session id.
    pub session: u64,
}

#[tool_router(router = debug_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Start a debug session: native programs with lldb-dap, Go with Delve (`go_test` for tests), Python with debugpy, Node.js/TypeScript scripts or an `npm_script` with js-debug, or a Kotlin `main_class`. Breakpoints are set first, then it waits for the first stop or the end. Dry run (returns the launch request) unless `dry_run` false, which needs the `debug` right. Logged. At most 4 sessions. It returns a session id, the placed breakpoints (`verified`, moved `line`, `reason` if unbound; change with debug_breakpoints) and the state (stop reason, thread, frames, locals, or exit code)."
    )]
    pub(crate) async fn debug_start(
        &self,
        Parameters(args): Parameters<DebugStartArgs>,
    ) -> Result<CallToolResult, McpError> {
        let program = self.resolve(&args.program)?;
        let cwd = match &args.cwd {
            Some(c) => self.resolve(c)?,
            None => self.workspace.root().to_path_buf(),
        };
        let mut breakpoints: std::collections::BTreeMap<
            std::path::PathBuf,
            Vec<ferris_idea_debugger::SourceBreakpoint>,
        > = Default::default();
        // The lines the arguments name, also the switched-off ones: a saved breakpoint on such
        // a line is not added beside it.
        let mut given: std::collections::BTreeSet<(std::path::PathBuf, u64)> = Default::default();
        for b in args.breakpoints.unwrap_or_default() {
            let path = self.resolve(&b.path)?;
            given.insert((path.clone(), b.line));
            if b.enabled == Some(false) {
                continue;
            }
            breakpoints.entry(path).or_default().push(source_breakpoint(
                b.line,
                b.condition,
                b.hit_condition,
                b.log_message,
            ));
        }
        // The workspace's saved breakpoints, as the window's Debug action sends them
        // (SPEC-0127 v6 behaviour 16). A file is named by its resolved path, as the arguments'
        // files are, so one file is never sent under two spellings.
        let saved = args.saved_breakpoints.unwrap_or(false);
        if saved {
            let root = self.workspace.root();
            let (lines, props) = ferris_idea_debugger::saved::load_all(root);
            for (path, lines) in &lines {
                let Ok(resolved) = std::fs::canonicalize(path) else {
                    continue;
                };
                let list = breakpoints.entry(resolved.clone()).or_default();
                list.extend(
                    ferris_idea_debugger::saved::source_breakpoints(lines, props.get(path))
                        .into_iter()
                        .filter(|b| !given.contains(&(resolved.clone(), b.line))),
                );
                list.sort_by_key(|b| b.line);
            }
            breakpoints.retain(|_, list| !list.is_empty());
        }
        let mut source_map: Vec<[String; 2]> = Vec::new();
        for pair in args.source_map.clone().unwrap_or_default() {
            let [from, to]: [String; 2] = pair.try_into().map_err(|_| {
                McpError::invalid_params(
                    "source_map entries are [as built, as on disk] pairs",
                    None,
                )
            })?;
            source_map.push([from, to]);
        }
        let mut launch = serde_json::json!({
            "program": program,
            "args": args.args.clone().unwrap_or_default(),
            "cwd": cwd,
            "stopOnEntry": args.stop_on_entry.unwrap_or(false),
        });
        if !source_map.is_empty() {
            launch["sourceMap"] = serde_json::json!(source_map);
        }
        // A Node.js script (also TypeScript, SPEC-0168) or a package script runs under js-debug
        // (SPEC-0039 v5), everything else under lldb-dap.
        let node = args.npm_script.is_some()
            || [".js", ".mjs", ".cjs", ".ts", ".mts", ".cts"]
                .iter()
                .any(|e| args.program.ends_with(e));
        let user_args = args.args.clone().unwrap_or_default();
        if let Some(script) = &args.npm_script {
            let text = std::fs::read_to_string(program.join("package.json")).map_err(|e| {
                McpError::invalid_params(format!("{}/package.json: {e}", args.program), None)
            })?;
            if !ferris_idea_core::package_scripts(&text)
                .iter()
                .any(|s| &s.name == script)
            {
                return Err(McpError::invalid_params(
                    format!("package.json has no script `{script}` (see package_scripts)"),
                    None,
                ));
            }
            let pm = ferris_idea_core::package_manager_of(&program, &text);
            let runner = std::env::var_os("PATH")
                .and_then(|p| {
                    std::env::split_paths(&p)
                        .map(|d| d.join(&pm))
                        .find(|f| f.is_file())
                })
                .unwrap_or_else(|| PathBuf::from(&pm));
            let mut run = vec!["run".to_owned(), script.clone()];
            if !user_args.is_empty() {
                run.push("--".into());
                run.extend(user_args.iter().cloned());
            }
            let cwd = if args.cwd.is_some() { &cwd } else { &program };
            launch = ferris_idea_debugger::node_launch(
                &runner,
                Some(&runner),
                &run,
                cwd,
                &Default::default(),
            );
        } else if node {
            launch = ferris_idea_debugger::node_launch(
                &program,
                None,
                &user_args,
                &cwd,
                &Default::default(),
            );
        }
        if node {
            launch["stopOnEntry"] = serde_json::json!(args.stop_on_entry.unwrap_or(false));
        }
        // A Kotlin main class of a Gradle or Maven project runs under kotlin-debug-adapter
        // (SPEC-0132).
        let kotlin = args.main_class.is_some();
        if let Some(class) = &args.main_class {
            launch = serde_json::json!({
                "projectRoot": program, "mainClass": class, "cwd": cwd,
            });
        }
        // A Python script runs under debugpy with the workspace's selected interpreter, as in
        // the window (SPEC-0054 v3 behaviour 6).
        let python = !kotlin && !node && args.program.ends_with(".py");
        if python {
            launch = serde_json::json!({
                "type": "python",
                "request": "launch",
                "program": program,
                "args": user_args,
                "cwd": cwd,
                "console": "internalConsole",
                "justMyCode": true,
                "stopOnEntry": args.stop_on_entry.unwrap_or(false),
            });
            if self.require_trusted().is_ok()
                && let Some((interpreter, _)) =
                    ferris_idea_languages::python_server::interpreter(self.workspace.root())
            {
                launch["python"] = serde_json::json!(interpreter);
            }
        }
        // A Go file or package runs under Delve, which builds it (SPEC-0039 v7 behaviour 11).
        let go = !node && !kotlin && !python && (args.go_test.is_some() || is_go_program(&program));
        if go {
            let words = go_words(&program, args.go_test.as_deref(), &user_args);
            launch = ferris_idea_debugger::go_launch(&words, &cwd, &Default::default())
                .map_err(|e| McpError::invalid_params(e, None))?;
            launch["stopOnEntry"] = serde_json::json!(args.stop_on_entry.unwrap_or(false));
            // Delve's form of a source map: the path on disk first, then the path as built.
            if !source_map.is_empty() {
                launch["substitutePath"] = source_map
                    .iter()
                    .map(|[built, disk]| serde_json::json!({ "from": disk, "to": built }))
                    .collect();
            }
        }
        let adapter_name = if go {
            "dlv"
        } else if kotlin {
            "kotlin-debug-adapter"
        } else if node {
            "js-debug"
        } else if python {
            "debugpy"
        } else {
            "lldb-dap"
        };
        let special = special_breakpoints(
            if saved {
                ferris_idea_debugger::saved::load_special_breakpoints(self.workspace.root())
            } else {
                Default::default()
            },
            args.exception_breakpoints.as_deref(),
            args.exception_types.as_deref(),
            args.function_breakpoints.as_deref(),
        )?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "adapter": adapter_name,
                "launch": launch,
                "breakpoints": breakpoints,
                "special": special,
            }));
        }
        self.require(ferris_idea_core::Grant::Debug).await?;
        self.require_trusted()?;
        if self
            .debug_sessions
            .lock()
            .map(|s| s.open.len())
            .unwrap_or(0)
            >= MAX_DEBUG_SESSIONS
        {
            return Err(McpError::invalid_params(
                format!("at most {MAX_DEBUG_SESSIONS} debug sessions; stop one with debug_stop"),
                None,
            ));
        }
        let interpreter = launch["python"].as_str().map(PathBuf::from);
        let adapter = if let Some(interpreter) = interpreter.filter(|_| python) {
            // The project's own interpreter has the project's debugpy (SPEC-0054 v8 behaviour 6);
            // asking it runs it, below the trust question above.
            tokio::task::spawn_blocking(move || ferris_idea_debugger::debugpy_for(&interpreter))
                .await
                .map_err(|e| McpError::internal_error(e.to_string(), None))?
                .map_err(|why| McpError::invalid_params(why, None))?
        } else if node || kotlin || python || go {
            ferris_idea_debugger::known_adapters()
                .into_iter()
                .find(|a| a.name == adapter_name)
                .and_then(|a| a.command)
                .ok_or_else(|| {
                    McpError::invalid_params(
                        format!("{adapter_name} is not installed (see debug_adapters)"),
                        None,
                    )
                })?
        } else {
            ferris_idea_debugger::lldb_dap().ok_or_else(|| {
                McpError::invalid_params("lldb-dap is not installed (see debug_adapters)", None)
            })?
        };
        if !node && !kotlin && !python && !ferris_idea_debugger::can_debug_unattended() {
            return Err(McpError::invalid_params(
                "debugging on this Mac needs Developer Mode (`sudo DevToolsSecurity -enable`); otherwise every start waits for a password dialog",
                None,
            ));
        }
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(30).clamp(1, 300));
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "debug_start",
                "program": args.program,
                "args": args.args,
            }),
        )?;
        let (session, placed, state) = tokio::task::spawn_blocking(move || {
            let (mut session, placed) = if go {
                ferris_idea_debugger::launch_go(&adapter, launch, &breakpoints, &special)?
            } else if node {
                let server = ferris_idea_debugger::JsDebugServer::start(&adapter)?;
                let address = server.address();
                ferris_idea_debugger::DebugSession::launch_js(
                    &address,
                    "launch",
                    launch,
                    &breakpoints,
                    &special,
                    Box::new(server),
                )?
            } else {
                let id = if kotlin {
                    "kotlin"
                } else if python {
                    "debugpy"
                } else {
                    "lldb-dap"
                };
                ferris_idea_debugger::DebugSession::launch(
                    &adapter,
                    id,
                    launch,
                    &breakpoints,
                    &special,
                )?
            };
            let mut state = session.wait_state(wait, DEBUG_FRAMES)?;
            name_exception(&mut session, &mut state);
            // As the adapter has them after the wait: one that binds breakpoints only once the
            // code is loaded (js-debug) answered them all as not bound (SPEC-0127 v6).
            drop(placed);
            let placed = session.placed();
            Ok((session, placed, state))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(dap_error)?;
        let thread = match &state {
            ferris_idea_debugger::StopState::Stopped { thread_id, .. } => Some(*thread_id),
            _ => None,
        };
        let mut sessions = self
            .debug_sessions
            .lock()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        sessions.next += 1;
        let id = sessions.next;
        let mut session = session;
        let output = session.output().to_owned();
        let console = session.console().to_owned();
        sessions.open.insert(id, (session, thread));
        json_result(serde_json::json!({
            "dry_run": false,
            "session": id,
            "breakpoints": placed,
            "state": state,
            "output": output,
            "console": console,
        }))
    }

    #[tool(
        description = "Local processes of this user that a debugger can attach to; processes with a debug port first. Read-only. Fields: id, name, command line, runtime (native, python, node, java) and the debug port its command line opens (JDWP agent, `node --inspect`, `debugpy --listen`)."
    )]
    pub(crate) async fn debug_processes(
        &self,
        Parameters(args): Parameters<DebugProcessesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let needle = args.filter.unwrap_or_default().to_lowercase();
        let list: Vec<_> = tokio::task::spawn_blocking(ferris_idea_debugger::processes)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .into_iter()
            .filter(|p| {
                needle.is_empty()
                    || p.name.to_lowercase().contains(&needle)
                    || p.command.to_lowercase().contains(&needle)
                    || p.pid.to_string() == needle
            })
            .collect();
        let total = list.len();
        let shown: Vec<_> = list.into_iter().take(args.limit.unwrap_or(50)).collect();
        json_result(serde_json::json!({ "total": total, "processes": shown }))
    }

    #[tool(
        description = "Attach a debugger to a running program: native (lldb-dap), python (debugpy), node (js-debug), java (JDWP) or go (Delve), by `pid` or debug `port`. Breakpoints are set right after attaching, then it waits for the first stop. Dry run unless `dry_run` false, which needs the `debug` right and returns a session for debug_resume, debug_variables and debug_evaluate; debug_stop detaches and the program keeps running. Logged. Counts towards the 4 sessions."
    )]
    pub(crate) async fn debug_attach(
        &self,
        Parameters(args): Parameters<DebugAttachArgs>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_debugger::{Runtime, Target};
        let runtime = Runtime::parse(&args.runtime).ok_or_else(|| {
            McpError::invalid_params(
                format!(
                    "runtime `{}`: native, python, node, java or go",
                    args.runtime
                ),
                None,
            )
        })?;
        let target = match (args.pid, args.port) {
            (Some(pid), None) => Target::Pid(pid),
            (None, Some(port)) => Target::Address {
                host: args.host.clone().unwrap_or_else(|| "127.0.0.1".into()),
                port,
            },
            _ => {
                return Err(McpError::invalid_params(
                    "give either pid or port (with an optional host)",
                    None,
                ));
            }
        };
        let root = self.workspace.root().to_path_buf();
        let arguments = ferris_idea_debugger::attach_arguments(runtime, &target, &root)
            .map_err(|e| McpError::invalid_params(e, None))?;
        let mut breakpoints: std::collections::BTreeMap<
            std::path::PathBuf,
            Vec<ferris_idea_debugger::SourceBreakpoint>,
        > = Default::default();
        for b in args.breakpoints.unwrap_or_default() {
            let path = self.resolve(&b.path)?;
            if b.enabled == Some(false) {
                continue;
            }
            breakpoints.entry(path).or_default().push(source_breakpoint(
                b.line,
                b.condition,
                b.hit_condition,
                b.log_message,
            ));
        }
        let special = special_breakpoints(
            Default::default(),
            args.exception_breakpoints.as_deref(),
            args.exception_types.as_deref(),
            args.function_breakpoints.as_deref(),
        )?;
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "adapter": runtime.adapter_name(),
                "target": target,
                "attach": arguments,
                "breakpoints": breakpoints,
                "special": special,
            }));
        }
        self.require(ferris_idea_core::Grant::Debug).await?;
        self.require_trusted()?;
        if self
            .debug_sessions
            .lock()
            .map(|s| s.open.len())
            .unwrap_or(0)
            >= MAX_DEBUG_SESSIONS
        {
            return Err(McpError::invalid_params(
                format!("at most {MAX_DEBUG_SESSIONS} debug sessions; stop one with debug_stop"),
                None,
            ));
        }
        // `debugpy --listen` and a Delve server speak the protocol themselves.
        let listening = matches!(runtime, Runtime::Python | Runtime::Go)
            && matches!(target, Target::Address { .. });
        let adapter = match runtime {
            Runtime::Java => ferris_idea_languages::java_debug::java_debug_plugin()
                .map(|p| vec![p.display().to_string()]),
            _ if listening => Some(Vec::new()),
            _ => ferris_idea_debugger::known_adapters()
                .into_iter()
                .find(|a| a.name == runtime.adapter_name())
                .and_then(|a| a.command),
        }
        .ok_or_else(|| {
            McpError::invalid_params(
                format!(
                    "{} is not installed (see debug_adapters)",
                    runtime.adapter_name()
                ),
                None,
            )
        })?;
        let takes_over = runtime == Runtime::Native || (runtime == Runtime::Go && !listening);
        if takes_over && !ferris_idea_debugger::can_debug_unattended() {
            return Err(McpError::invalid_params(
                "debugging on this Mac needs Developer Mode (`sudo DevToolsSecurity -enable`); otherwise every attach waits for a password dialog",
                None,
            ));
        }
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "debug_attach",
                "runtime": runtime,
                "target": target,
            }),
        )?;
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(30).clamp(1, 300));
        let (session, placed, state) = tokio::task::spawn_blocking(move || {
            let (mut session, placed) = if runtime == Runtime::Java {
                let server = ferris_idea_languages::java_debug::JavaDebugServer::start(&root)?;
                // java-debug evaluates nothing without the project's name: no expression, no
                // breakpoint condition, no log message (SPEC-0147 v2 behaviour 3a).
                let mut arguments = arguments;
                let sources: Vec<std::path::PathBuf> = breakpoints.keys().cloned().collect();
                if let Some(project) =
                    server.project_of_sources(&sources, std::time::Duration::from_secs(20))
                {
                    arguments["projectName"] = serde_json::json!(project);
                }
                let address = server.dap_address();
                // Settings and hot swap go through jdtls (SPEC-0091 v12).
                let server = std::sync::Arc::new(std::sync::Mutex::new(server));
                let (settings, sources) = (server.clone(), server.clone());
                let client =
                    ferris_idea_debugger::DapClient::connect(&address, Some(Box::new(server)))
                        .map_err(|e| e.to_string())?
                        .with_host(Box::new(ferris_idea_debugger::FnHost {
                            settings: Box::new(move |s| {
                                settings
                                    .lock()
                                    .map_err(|_| "jdtls is gone".to_owned())?
                                    .update_settings(s)
                            }),
                            sources: Box::new(move |f| {
                                sources
                                    .lock()
                                    .map_err(|_| "jdtls is gone".to_owned())?
                                    .sources_changed(f)
                            }),
                        }));
                ferris_idea_debugger::DebugSession::attach_on(
                    client,
                    "java",
                    arguments,
                    &breakpoints,
                    &special,
                )
                .map_err(|e| format!("cannot attach to {target}: {e}"))?
            } else {
                ferris_idea_debugger::attach(
                    runtime,
                    &target,
                    &adapter,
                    &root,
                    &breakpoints,
                    &special,
                )?
            };
            let mut state = session
                .wait_state(wait, DEBUG_FRAMES)
                .map_err(|e| e.to_string())?;
            name_exception(&mut session, &mut state);
            drop(placed);
            let placed = session.placed();
            Ok::<_, String>((session, placed, state))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        let thread = match &state {
            ferris_idea_debugger::StopState::Stopped { thread_id, .. } => Some(*thread_id),
            _ => None,
        };
        let mut sessions = self
            .debug_sessions
            .lock()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        sessions.next += 1;
        let id = sessions.next;
        let mut session = session;
        let output = session.output().to_owned();
        let console = session.console().to_owned();
        sessions.open.insert(id, (session, thread));
        json_result(serde_json::json!({
            "dry_run": false,
            "session": id,
            "breakpoints": placed,
            "state": state,
            "output": output,
            "console": console,
        }))
    }

    #[tool(
        description = "Resume a debug session (`continue`, `next`, `step_in`, `step_out` on the thread that stopped last; `force_next` steps over without stopping at breakpoints; `step_in_target` steps into the call `target` from `debug_step_targets`) and wait for the next stop or the end; `wait` resumes nothing and only waits again, for a program that still ran when the last wait ended. Returns the state as `debug_start` does plus program output and debug console text received so far. Needs the `debug` right."
    )]
    pub(crate) async fn debug_resume(
        &self,
        Parameters(args): Parameters<DebugResumeArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        if ![
            "continue",
            "next",
            "step_in",
            "step_out",
            "force_next",
            "step_in_target",
            "step_out_block",
            "resume_all",
            "wait",
        ]
        .contains(&args.action.as_str())
        {
            return Err(McpError::invalid_params(
                format!(
                    "unknown action {}; use continue, next, step_in, step_out, force_next, step_in_target, step_out_block, resume_all or wait",
                    args.action
                ),
                None,
            ));
        }
        if args.action == "step_in_target" && args.target.is_none() {
            return Err(McpError::invalid_params(
                "step_in_target needs `target` (an id from debug_step_targets)",
                None,
            ));
        }
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(30).clamp(1, 300));
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            // Only waits: for a program that still ran when the last wait ended (SPEC-0054 v3
            // behaviour 7).
            if args.action == "wait" {
                if thread.is_some() {
                    return Err(
                        "the program is stopped; `wait` is for a program that is still running"
                            .to_owned(),
                    );
                }
                return debug_state(session, thread, wait);
            }
            let t = thread.ok_or(
                "the program is not stopped (action `wait` waits for its next stop, debug_pause pauses it)",
            )?;
            match args.action.as_str() {
                "continue" => session.resume_continue(t),
                "next" => session.next(t),
                "step_in" => session.step_in(t),
                "force_next" => session.force_next(t),
                "step_in_target" => session.step_in_target(t, args.target.unwrap_or_default()),
                // SPEC-0091 v12 behaviours 25, 27.
                "step_out_block" => session.step_out_of_block(t),
                "resume_all" => session.resume_all(t),
                _ => session.step_out(t),
            }
            .map_err(|e| e.to_string())?;
            // Smart Step Into and Step Out of Code Block return already stopped (SPEC-0091 v11,
            // v12).
            let mut state = if args.action == "step_in_target" || args.action == "step_out_block" {
                session.stopped_state("step", t, DEBUG_FRAMES)
            } else {
                session.wait_state(wait, DEBUG_FRAMES)
            }
            .map_err(|e| e.to_string())?;
            name_exception(session, &mut state);
            *thread = match &state {
                ferris_idea_debugger::StopState::Stopped { thread_id, .. } => Some(*thread_id),
                _ => None,
            };
            Ok::<_, String>(serde_json::json!({
                "state": state,
                "output": session.output(),
                "console": session.console(),
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Pause a running debug session's program (after debug_resume returned while it still ran) and return where it stopped, like debug_resume. Needs the `debug` right."
    )]
    pub(crate) async fn debug_pause(
        &self,
        Parameters(args): Parameters<DebugPauseArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(10).clamp(1, 300));
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            // Pause All while stopped suspends the other threads at once (SPEC-0091 v12).
            if let (Some(t), true) = (*thread, args.all.unwrap_or(false)) {
                session.pause_all(t, true).map_err(|e| e.to_string())?;
                return Ok(serde_json::json!({
                    "state": "stopped",
                    "threads": session.thread_dump(None, 0).map_err(|e| e.to_string())?
                        .into_iter()
                        .map(|(t, _)| t)
                        .collect::<Vec<_>>(),
                }));
            }
            if thread.is_some() {
                return Err("the program is already stopped".to_owned());
            }
            if args.all.unwrap_or(false) {
                session.pause_all(0, false).map_err(|e| e.to_string())?;
            } else {
                session.pause(0).map_err(|e| e.to_string())?;
            }
            debug_state(session, thread, wait)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "The line breakpoints of a debug session, and changing them while it goes on — stopped or running: with `path` and `breakpoints` the file's line breakpoints are replaced by that list (line, condition, hit_condition, log_message, enabled; an empty list removes them all), as the Breakpoints dialog does for a running session; the saved breakpoints of the workspace stay as they are. Returns every file's breakpoints as the debug adapter has them now (`verified`, `line` it moved them to, `requested_line`, `reason`), the ones still not bound with Ferris IDEA's hint, and the debug console. Without `breakpoints` it only lists. Needs the `debug` right."
    )]
    pub(crate) async fn debug_breakpoints(
        &self,
        Parameters(args): Parameters<DebugBreakpointsArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let path = match &args.path {
            Some(p) => Some(self.resolve(p)?),
            None => None,
        };
        if path.is_none() && args.breakpoints.is_some() {
            return Err(McpError::invalid_params(
                "`breakpoints` needs the `path` of the file they are in",
                None,
            ));
        }
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, _) = guard.session_mut(args.session)?;
            let changed = match (&path, args.breakpoints) {
                (Some(path), Some(list)) => {
                    let list: Vec<ferris_idea_debugger::SourceBreakpoint> = list
                        .into_iter()
                        .filter(|b| b.enabled != Some(false))
                        .map(|b| {
                            source_breakpoint(b.line, b.condition, b.hit_condition, b.log_message)
                        })
                        .collect();
                    session
                        .set_breakpoints(path, &list)
                        .map_err(|e| e.to_string())?;
                    true
                }
                _ => false,
            };
            Ok::<_, String>(serde_json::json!({
                "changed": changed,
                "breakpoints": session.placed(),
                "pending_breakpoints": session.pending_breakpoints(),
                "console": session.console(),
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Run a stopped debug session's program to a line (Run to Cursor): a breakpoint is added there until the next stop, wherever that is. Refused without resuming when the adapter cannot place it. Returns the state like debug_resume. Needs the `debug` right."
    )]
    pub(crate) async fn debug_run_to_line(
        &self,
        Parameters(args): Parameters<DebugRunToLineArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let file = self.resolve(&args.path)?;
        let file = file.canonicalize().unwrap_or(file);
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(30).clamp(1, 300));
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let t = thread.ok_or("the program is not stopped")?;
            if args.force.unwrap_or(false) {
                session.force_run_to_line(t, &file, args.line)
            } else {
                session.run_to_line(t, &file, args.line)
            }
            .map_err(|e| e.to_string())?;
            debug_state(session, thread, wait)
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "List the calls on the stopped line that Smart Step Into can enter (`id`, `label`), for `debug_resume` with `step_in_target`. Refused when the debug adapter cannot list them. Needs the `debug` right."
    )]
    pub(crate) async fn debug_step_targets(
        &self,
        Parameters(args): Parameters<DebugFrameArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let t = thread.ok_or("the program is not stopped")?;
            let frame = match args.frame {
                Some(f) => f,
                None => session
                    .stack_trace(t)
                    .map_err(|e| e.to_string())?
                    .first()
                    .map(|f| f.id)
                    .ok_or("no frames")?,
            };
            let targets = session.step_in_targets(frame).map_err(|e| e.to_string())?;
            Ok::<_, String>(serde_json::json!({
                "targets": targets
                    .into_iter()
                    .map(|(id, label)| serde_json::json!({"id": id, "label": label}))
                    .collect::<Vec<_>>(),
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Reset Frame: run a frame of a stopped debug session again from its start (default the top frame) and return where it stopped, like debug_resume. Refused when the debug adapter cannot reset frames (debugpy, lldb-dap). Needs the `debug` right."
    )]
    pub(crate) async fn debug_reset_frame(
        &self,
        Parameters(args): Parameters<DebugFrameArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let t = thread.ok_or("the program is not stopped")?;
            let frame = match args.frame {
                Some(f) => f,
                None => session
                    .stack_trace(t)
                    .map_err(|e| e.to_string())?
                    .first()
                    .map(|f| f.id)
                    .ok_or("no frames")?,
            };
            session.restart_frame(frame).map_err(|e| e.to_string())?;
            debug_state(session, thread, std::time::Duration::from_secs(30))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Completions the debug adapter offers for an expression in a stopped session (as in the Evaluate field): `text` with the caret at its end or at 1-based `column`, in `frame` (default the top frame). Refused when the adapter offers none. Needs the `debug` right."
    )]
    pub(crate) async fn debug_completions(
        &self,
        Parameters(args): Parameters<DebugCompletionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let t = thread.ok_or("the program is not stopped")?;
            let frame = match args.frame {
                Some(f) => f,
                None => session
                    .stack_trace(t)
                    .map_err(|e| e.to_string())?
                    .first()
                    .map(|f| f.id)
                    .ok_or("no frames")?,
            };
            let column = args.column.unwrap_or(args.text.chars().count() + 1);
            let items = session
                .completions(frame, &args.text, column)
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(serde_json::json!({"completions": items}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Change a local variable (or, with `reference`, a field of a structured variable) in a stopped debug session and return the value as the debugger now shows it. Refused when the debug adapter cannot change values. Logged. Needs the `debug` right."
    )]
    pub(crate) async fn debug_set_variable(
        &self,
        Parameters(args): Parameters<DebugSetVariableArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "debug_set_variable",
                "session": args.session,
                "name": args.name,
                "value": args.value,
            }),
        )?;
        let name = args.name.clone();
        let sessions = self.debug_sessions.clone();
        let value = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let container = match args.reference {
                Some(r) => r,
                None => {
                    let frame = match args.frame {
                        Some(f) => f,
                        None => {
                            let t = thread.ok_or("the program is not stopped")?;
                            session
                                .stack_trace(t)
                                .map_err(|e| e.to_string())?
                                .first()
                                .map(|f| f.id)
                                .ok_or("no stack frame")?
                        }
                    };
                    session
                        .locals_reference(frame)
                        .map_err(|e| e.to_string())?
                        .ok_or("the frame has no variables")?
                }
            };
            session
                .set_variable(container, &args.name, &args.value)
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "name": name, "value": value }))
    }

    #[tool(
        description = "Evaluate an expression in a stopped debug session (default: top frame of the thread that stopped last). Expressions can call functions and change the program; each one is logged. Needs the `debug` right."
    )]
    pub(crate) async fn debug_evaluate(
        &self,
        Parameters(args): Parameters<DebugEvaluateArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "debug_evaluate",
                "session": args.session,
                "expression": args.expression,
            }),
        )?;
        let sessions = self.debug_sessions.clone();
        let value = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let frame = match args.frame {
                Some(f) => f,
                None => {
                    let t = thread.ok_or("the program is not stopped")?;
                    session
                        .stack_trace(t)
                        .map_err(|e| e.to_string())?
                        .first()
                        .map(|f| f.id)
                        .ok_or("no stack frame")?
                }
            };
            match (args.fragment.unwrap_or(false), args.context.as_deref()) {
                (true, _) => session.evaluate_fragment(&args.expression, frame),
                (false, Some("repl")) => session
                    .evaluate_value(&args.expression, frame, "repl")
                    .map(|v| v.value),
                (false, None | Some("watch")) => session.evaluate(&args.expression, frame),
                (false, Some(other)) => {
                    return Err(format!("context `{other}`: watch or repl"));
                }
            }
            .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "value": value }))
    }

    #[tool(
        description = "Children of a structured variable in a stopped debug session (struct fields, array elements) by its non-zero reference.  the sizes are read from fields, nothing is evaluated for them. Needs the `debug` right. Java and Kotlin values have the form of the Variables list: `Type@id`, collections with ` size = N`, no `this` in a frame without a receiver."
    )]
    pub(crate) async fn debug_variables(
        &self,
        Parameters(args): Parameters<DebugVariablesArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let vars = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, _) = guard.session_mut(args.session)?;
            session.variables(args.reference).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(vars)
    }

    #[tool(
        description = "The debug sessions this server holds, oldest first: per session `session` (the number the other debug tools take), `stopped` (true with the `thread` that stopped last; false while the program runs or after it ended — debug_resume with `wait` tells which), `adapter` and `attached`; plus `limit`, how many sessions may be open at once. Talks to no adapter, changes nothing and needs no right. A server knows only the sessions started through it: over stdio each `ferris-idea call` is a server of its own; the window's HTTP server keeps them while it runs. Adapter: the debug adapter's id, e.g. `lldb-dap`, `debugpy`."
    )]
    pub(crate) async fn debug_sessions(&self) -> Result<CallToolResult, McpError> {
        let guard = self
            .debug_sessions
            .lock()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut ids: Vec<u64> = guard.open.keys().copied().collect();
        ids.sort_unstable();
        let sessions: Vec<serde_json::Value> = ids
            .into_iter()
            .filter_map(|id| {
                let (session, thread) = guard.open.get(&id)?;
                let mut entry = serde_json::json!({
                    "session": id,
                    "stopped": thread.is_some(),
                    "adapter": session.adapter_id(),
                    "attached": session.attached(),
                });
                if let Some(why) = session.ended() {
                    entry["ended"] = serde_json::json!(why);
                }
                if let Some(thread) = thread {
                    entry["thread"] = serde_json::json!(thread);
                }
                Some(entry)
            })
            .collect();
        json_result(serde_json::json!({ "sessions": sessions, "limit": MAX_DEBUG_SESSIONS }))
    }

    #[tool(
        description = "The registers of the top frame of a stopped native debug session (lldb-dap), by group as the adapter gives them (General Purpose Registers, …), at most 512 per group with `left_out` beyond. Reads only; refused while the program runs and for an adapter without a register scope. Needs the `debug` right."
    )]
    pub(crate) async fn debug_registers(
        &self,
        Parameters(args): Parameters<DebugRegistersArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let groups = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let thread = thread.ok_or(ferris_idea_debugger::native::NOT_STOPPED)?;
            session.registers(thread).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({ "groups": groups }))
    }

    #[tool(
        description = "Bytes of memory of a stopped native debug session (DAP readMemory): `address` hexadecimal with 0x, `count` bytes (default 256, at most 4096; `capped` when cut). Returns the start address, bytes read, `unreadable` bytes after them, and rows of 16 bytes in hexadecimal and ASCII; every address is written as 0x with 16 digits. Reads only; refused while the program runs and for an adapter that cannot read memory. Needs the `debug` right."
    )]
    pub(crate) async fn debug_memory(
        &self,
        Parameters(args): Parameters<DebugMemoryArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let address = ferris_idea_debugger::native::parse_address(&args.address)
            .map_err(|e| McpError::invalid_params(e, None))?;
        let sessions = self.debug_sessions.clone();
        let block = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            thread.ok_or(ferris_idea_debugger::native::NOT_STOPPED)?;
            session
                .read_memory(address, args.count)
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(block)
    }

    #[tool(
        description = "Disassembly of a stopped native debug session (DAP disassemble with symbols): from `address` (hexadecimal with 0x; default the stopped thread's current instruction), starting `before` instructions ahead of it, `count` instructions (default 32, at most 256). Each instruction has its address (0x with 16 digits), bytes, text, symbol and, where known, file and line. Reads only; refused while the program runs and for an adapter that cannot disassemble. Needs the `debug` right."
    )]
    pub(crate) async fn debug_disassemble(
        &self,
        Parameters(args): Parameters<DebugDisassembleArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let address = args
            .address
            .as_deref()
            .map(ferris_idea_debugger::native::parse_address)
            .transpose()
            .map_err(|e| McpError::invalid_params(e, None))?;
        let sessions = self.debug_sessions.clone();
        let code = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let thread = thread.ok_or(ferris_idea_debugger::native::NOT_STOPPED)?;
            let at = match address {
                Some(a) => a,
                None => session
                    .instruction_pointer(thread)
                    .map_err(|e| e.to_string())?,
            };
            session
                .disassemble(at, args.before.unwrap_or(0), args.count)
                .map(|code| (at, code))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(serde_json::json!({
            "address": ferris_idea_debugger::native::hex_address(code.0),
            "instructions": code.1,
        }))
    }

    #[tool(
        description = "The threads of a stopped debug session: id, name, state (Java: RUNNING, WAIT, MONITOR, NEW, ZOMBIE, read from the JVM; empty where the adapter cannot tell, e.g. Python), thread group and whether it is suspended, with up to `frames` frames of each suspended thread (a thread dump). Needs the `debug` right."
    )]
    pub(crate) async fn debug_threads(
        &self,
        Parameters(args): Parameters<DebugThreadsArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let frame = match *thread {
                Some(t) => session
                    .stack_trace(t)
                    .ok()
                    .and_then(|f| f.first().map(|f| f.id)),
                None => None,
            };
            let dump = session
                .thread_dump(frame, args.frames.unwrap_or(DEBUG_FRAMES).min(100))
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(serde_json::json!({
                "threads": dump
                    .into_iter()
                    .map(|(t, frames)| {
                        let mut v = serde_json::to_value(&t).unwrap_or_default();
                        v["frames"] = serde_json::to_value(frames).unwrap_or_default();
                        v
                    })
                    .collect::<Vec<_>>(),
            }))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Inspect a value of a stopped debug session: the expression's value with its type, reference and first level of children, optionally in a view (`hex`, `binary`, `char`, `decimal` of an integer; `text`, `elements`, `entries` evaluated as Java `String.valueOf`/`toArray()`/`entrySet().toArray()` or Python `str`/`list`), or with `referring` the objects that refer to it (Python's gc; refused by java-debug, which offers no such request). The expression is evaluated in the program and can call functions and change it, like debug_evaluate; each one is logged. Needs the `debug` right."
    )]
    pub(crate) async fn debug_inspect(
        &self,
        Parameters(args): Parameters<DebugInspectArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let view = match args.view.as_deref() {
            None => ferris_idea_debugger::ViewAs::Auto,
            Some(v) => ferris_idea_debugger::ViewAs::from_id(v).ok_or_else(|| {
                McpError::invalid_params(
                    format!(
                        "view `{v}`: auto, decimal, hex, binary, char, text, elements or entries"
                    ),
                    None,
                )
            })?,
        };
        // Inspecting evaluates the expression in the program, as debug_evaluate does, and is
        // logged like it (SPEC-0054 v3 behaviour 4).
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "debug_inspect",
                "session": args.session,
                "expression": args.expression,
            }),
        )?;
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, thread) = guard.session_mut(args.session)?;
            let frame = match args.frame {
                Some(f) => f,
                None => {
                    let t = thread.ok_or("the program is not stopped")?;
                    session
                        .stack_trace(t)
                        .map_err(|e| e.to_string())?
                        .first()
                        .map(|f| f.id)
                        .ok_or("no stack frame")?
                }
            };
            let mut value = if args.referring.unwrap_or(false) {
                session.referring_objects(&args.expression, frame)
            } else {
                match ferris_idea_debugger::extras::view_expression(
                    session.lang(),
                    &args.expression,
                    view,
                ) {
                    Some(e) => session.evaluate_value(&e, frame, "watch"),
                    None if view.numeric() || view == ferris_idea_debugger::ViewAs::Auto => {
                        session.evaluate_value(&args.expression, frame, "watch")
                    }
                    None => {
                        return Err(format!("the view `{}` needs Java or Python", view.id()));
                    }
                }
            }
            .map_err(|e| e.to_string())?;
            if view.numeric()
                && let Some(n) = ferris_idea_debugger::extras::view_number(&value.value, view)
            {
                value.value = n;
            }
            let children = match value.reference {
                0 => Vec::new(),
                r => session.variables(r).map_err(|e| e.to_string())?,
            };
            Ok::<_, String>(serde_json::json!({"value": value, "children": children}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Hot swap (Reload Changed Classes, SPEC-0091 v12): builds the changed workspace sources `files` for a Java debug session (java-debug in jdtls) and reloads the changed classes into the running program; returns their names. Refused for adapters that cannot reload code (debugpy, lldb-dap, js-debug). Logged. Needs the `debug` right."
    )]
    pub(crate) async fn debug_hot_swap(
        &self,
        Parameters(args): Parameters<DebugHotSwapArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        // A remote session's files are on the host: relative to its folder, or host paths below
        // it, which the host checks (SPEC-0322 v10 behaviour 19); others are workspace files.
        let files = match self.remote_java_root(args.session, false) {
            Some(root) => args
                .files
                .iter()
                .map(|f| on_host(&root, f))
                .collect::<Result<Vec<_>, _>>()?,
            None => args
                .files
                .iter()
                .map(|f| self.resolve(f))
                .collect::<Result<Vec<_>, _>>()?,
        };
        let root = self.workspace.root().to_path_buf();
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(),
                "tool": "debug_hot_swap",
                "session": args.session,
                "files": args.files,
            }),
        )?;
        let wait = std::time::Duration::from_secs(args.wait_seconds.unwrap_or(60).clamp(1, 300));
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, _) = guard.session_mut(args.session)?;
            session
                .build_changed(&files, wait)
                .map_err(|e| e.to_string())?;
            let classes = session.reload_classes().map_err(|e| e.to_string())?;
            Ok::<_, String>(serde_json::json!({"reloaded": classes}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Watch a field of an object in a stopped debug session: the field `name` of the structured value `reference` becomes a field watchpoint (data breakpoint) that stops on writes (or `read`, `readWrite`); returns the adapter's id of the field, which `set_special_breakpoints` `fields` also takes. Refused by adapters without data breakpoints (debugpy). Needs the `debug` right."
    )]
    pub(crate) async fn debug_field_watch(
        &self,
        Parameters(args): Parameters<DebugFieldWatchArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Debug).await?;
        let sessions = self.debug_sessions.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut guard = sessions.lock().map_err(|e| e.to_string())?;
            let (session, _) = guard.session_mut(args.session)?;
            let id = session
                .field_watch_id(args.reference, &args.name)
                .map_err(|e| e.to_string())?;
            let special = ferris_idea_debugger::SpecialBreakpoints {
                fields: vec![ferris_idea_debugger::FieldWatchpoint {
                    field: id.clone(),
                    access: args.access.clone().unwrap_or_default(),
                    condition: None,
                }],
                ..Default::default()
            };
            session
                .set_special_breakpoints(&special)
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(serde_json::json!({"field": id}))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?
        .map_err(|e| McpError::invalid_params(e, None))?;
        json_result(result)
    }

    #[tool(
        description = "Renderers of the Debug window: how values of a type are shown, an expression in which `this` (Java) or `self` (Python) is the value, kept in `.ferris-idea/debug-renderers.json`. Without `type` lists them; with `type` and `expression` sets that type's renderer (an empty expression removes it). Dry run by default; saving needs the `write` right."
    )]
    pub(crate) async fn debug_renderers(
        &self,
        Parameters(args): Parameters<DebugRenderersArgs>,
    ) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let mut renderers = ferris_idea_debugger::saved::load_renderers(root);
        let Some(kind) = args.r#type.filter(|t| !t.trim().is_empty()) else {
            return json_result(serde_json::json!({ "renderers": renderers }));
        };
        let expression = args.expression.unwrap_or_default();
        renderers.retain(|r| !ferris_idea_debugger::extras::type_matches(&r.type_name, &kind));
        if !expression.trim().is_empty() {
            renderers.push(ferris_idea_debugger::extras::Renderer {
                type_name: kind.trim().to_owned(),
                expression: expression.trim().to_owned(),
                enabled: true,
            });
        }
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({ "dry_run": true, "renderers": renderers }));
        }
        self.require(ferris_idea_core::Grant::Write).await?;
        ferris_idea_debugger::saved::save_renderers(root, &renderers);
        json_result(serde_json::json!({ "saved": true, "renderers": renderers }))
    }

    #[tool(
        description = "End a debug session: the program is terminated and the adapter stops. Returns the program output and debug console text."
    )]
    pub(crate) async fn debug_stop(
        &self,
        Parameters(args): Parameters<DebugStopArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Ending a debuggee changes the state of the IDE (SPEC-0053 v8 behaviour 13).
        self.require(ferris_idea_core::Grant::Debug).await?;
        let entry = self
            .debug_sessions
            .lock()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .open
            .remove(&args.session);
        self.remote_java_root(args.session, true);
        let Some((mut session, _)) = entry else {
            return Err(McpError::invalid_params(
                format!("no debug session {}", args.session),
                None,
            ));
        };
        let output = session.output().to_owned();
        let mut console = session.console().to_owned();
        let ended = session.ended().map(str::to_owned);
        // An attached program is detached and goes on running (SPEC-0147 behaviour 5); the
        // console says what Stop did to a headless Delve server (SPEC-0322 v13 behaviour 10).
        let detached = session.attached();
        if let Ok((_, said)) = tokio::task::spawn_blocking(move || session.end()).await {
            console.push_str(&said);
        }
        let mut answer = serde_json::json!({
            "stopped": args.session, "detached": detached, "output": output, "console": console,
        });
        if let Some(why) = ended {
            answer["ended"] = serde_json::json!(why);
        }
        json_result(answer)
    }

    #[tool(
        description = "Debug adapters (Debug Adapter Protocol) Ferris IDEA knows: name, languages, start command when installed, and whether this machine lets a debugger run without a password prompt."
    )]
    async fn debug_adapters(&self) -> Result<CallToolResult, McpError> {
        // This asks for no trust, so nothing of an untrusted project runs (SPEC-0039 v11).
        let programs = if self.require_trusted().is_ok() {
            ferris_idea_debugger::Programs::default()
        } else {
            ferris_idea_debugger::Programs::without(self.workspace.root())
        };
        json_result(serde_json::json!({
            "adapters": ferris_idea_debugger::known_adapters_of(&programs),
            "can_debug_unattended": ferris_idea_debugger::can_debug_unattended(),
        }))
    }
}

impl DebugSessions {
    /// Session `id`, or why there is none. A remote session whose link to the host ended for
    /// good is dropped with that reason, so the agent gets a definite answer once instead of a
    /// broken pipe and can start again (`SPEC-0322` v13 behaviour 19).
    fn session_mut(
        &mut self,
        id: u64,
    ) -> Result<&mut (ferris_idea_debugger::DebugSession, Option<i64>), String> {
        if let Some(why) = self
            .open
            .get(&id)
            .and_then(|(s, _)| s.ended().map(str::to_owned))
        {
            self.open.remove(&id);
            return Err(format!(
                "debug session {id} ended: {why}; start a new one with remote_debug_start or remote_debug_attach"
            ));
        }
        self.open
            .get_mut(&id)
            .ok_or_else(|| format!("no debug session {id}"))
    }
}

/// `file` as a path below the host folder `root`: relative, or a host path below it; nothing that
/// leaves the folder.
fn on_host(root: &str, file: &str) -> Result<std::path::PathBuf, McpError> {
    use std::path::{Component, Path};
    let root = Path::new(root);
    let path = Path::new(file);
    let relative = if path.is_absolute() {
        path.strip_prefix(root).unwrap_or(path)
    } else {
        path
    };
    let leaves = relative.is_absolute()
        || relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir));
    if leaves {
        return Err(McpError::invalid_params(
            format!("{file} is not inside the remote project's folder"),
            None,
        ));
    }
    Ok(root.join(relative))
}

#[cfg(test)]
mod hot_swap_tests {
    use super::on_host;

    /// SPEC-0322 v10 behaviour 19: a remote session's changed files are named on the host.
    #[test]
    fn remote_files_stay_in_the_host_folder() {
        let root = "/home/u/app";
        let ok = |f: &str| on_host(root, f).unwrap().display().to_string();
        assert_eq!(ok("src/App.java"), "/home/u/app/src/App.java");
        assert_eq!(ok("/home/u/app/src/App.java"), "/home/u/app/src/App.java");
        for bad in [
            "../x/App.java",
            "/etc/passwd",
            "/home/u/application/A.java",
            "",
            "a/../../b",
        ] {
            assert!(on_host(root, bad).is_err(), "{bad}");
        }
    }
}
