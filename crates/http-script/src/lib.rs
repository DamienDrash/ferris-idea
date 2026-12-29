//! Response handler scripts of request files (`SPEC-0046` v7 behaviour 13).
//!
//! A script runs only after a person approved it for the project ([`approval`]). It runs in the
//! JavaScript engine Boa, which has no file, network or process functions; its only API is
//! `client` and `response` (`prelude.js`), and its only way out is the result text. The engine runs
//! in a process of its own ([`Runner`]): the IDE's executable started as `ferris-idea http-script`
//! ([`child_main`]), with an empty environment, inside the system's sandbox where there is one
//! (Seatbelt on macOS, Landlock and a network namespace on Linux), limited in loop iterations,
//! recursion, CPU time, wall time and memory. A script that runs into a limit is stopped and the
//! result says which limit.

pub mod approval;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
#[cfg(not(target_os = "macos"))]
use std::process::Command;
use std::process::{Child, ExitCode, Stdio};
use std::time::{Duration, Instant};

use boa_engine::{Context, JsString, JsValue, Source};
use serde::{Deserialize, Serialize};

/// Largest script, in bytes.
pub const MAX_SCRIPT: usize = 64 * 1024;
/// Largest response body a script gets; a larger one is `null` for the script, with a note.
pub const MAX_SCRIPT_BODY: usize = 2 * 1024 * 1024;
/// Loop iterations a script may make in all of its loops together.
pub const LOOP_LIMIT: u64 = 10_000_000;
/// Depth of nested calls.
pub const RECURSION_LIMIT: usize = 256;
/// Wall time of the script process.
pub const WALL_LIMIT: Duration = Duration::from_secs(5);
/// CPU time of the script process, a second wall behind [`WALL_LIMIT`].
pub const CPU_LIMIT_SECS: u64 = 10;
/// Memory of the script process (resident), watched from outside and enforced as a data limit
/// inside on Linux.
pub const MEMORY_LIMIT: u64 = 512 * 1024 * 1024;
/// The data limit of the script process on Linux (`RLIMIT_DATA`, which since Linux 4.7 also counts
/// private anonymous mappings, so large allocations too): an allocation that would take the process
/// over it is refused before a page is written.
pub const DATA_LIMIT: u64 = MEMORY_LIMIT + 256 * 1024 * 1024;
/// What the standard library writes to standard error when an allocation is refused, before it
/// aborts the process.
const ALLOCATION_REFUSED: &str = "memory allocation of ";
/// Most bytes of the script process's standard error that are read.
const MAX_STDERR: u64 = 4096;
/// Most test results, log lines and globals kept from one run, each.
pub const MAX_ENTRIES: usize = 1000;
/// Longest log line, test name or message, global name, in bytes; longer ones are cut.
pub const MAX_LINE: usize = 4096;
/// Longest value of a global, in bytes; a longer one is refused with a note.
pub const MAX_GLOBAL_VALUE: usize = 64 * 1024;
/// Largest input and output of the script process.
const MAX_WIRE: usize = 8 * 1024 * 1024;

const PRELUDE: &str = include_str!("prelude.js");

/// The response as a script sees it (`response.*`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptResponse {
    /// `response.status`.
    pub status: u16,
    /// `response.headers`, in order.
    pub headers: Vec<(String, String)>,
    /// `response.body`: the text, parsed as JSON when [`Self::json`]; `None` without text.
    pub body: Option<String>,
    /// `response.contentType.mimeType`.
    pub mime_type: Option<String>,
    /// `response.contentType.charset`.
    pub charset: Option<String>,
    /// Whether the content type is JSON.
    pub json: bool,
}

impl ScriptResponse {
    /// The script's view of a response with `status`, `headers` and the body's text; a note
    /// when the body is too large to hand over.
    pub fn new(
        status: u16,
        headers: &[(String, String)],
        text: Option<&str>,
    ) -> (Self, Option<String>) {
        let content_type = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.as_str());
        let mime_type = content_type
            .and_then(|c| c.split(';').next())
            .map(|m| m.trim().to_ascii_lowercase())
            .filter(|m| !m.is_empty());
        let charset = content_type.and_then(|c| {
            c.split(';').skip(1).find_map(|p| {
                let (k, v) = p.split_once('=')?;
                k.trim()
                    .eq_ignore_ascii_case("charset")
                    .then(|| v.trim().trim_matches('"').to_owned())
            })
        });
        let json = mime_type
            .as_deref()
            .is_some_and(|m| m == "application/json" || m.ends_with("+json"));
        let (body, note) = match text {
            Some(t) if t.len() > MAX_SCRIPT_BODY => (
                None,
                Some(format!(
                    "The body ({} bytes) was not given to the script: it takes at most {} MiB.",
                    t.len(),
                    MAX_SCRIPT_BODY / (1024 * 1024)
                )),
            ),
            t => (t.map(str::to_owned), None),
        };
        (
            Self {
                status,
                headers: headers.to_vec(),
                body,
                mime_type,
                charset,
                json,
            },
            note,
        )
    }
}

/// What a script runs on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptInput {
    /// The script text.
    pub script: String,
    /// The response.
    pub response: ScriptResponse,
    /// The globals before the script (`client.global`).
    pub globals: BTreeMap<String, String>,
}

/// One `client.test`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestResult {
    /// Its name.
    pub name: String,
    /// Whether its function returned without an error or a failed `client.assert`.
    pub passed: bool,
    /// The error's message when it failed.
    pub message: Option<String>,
}

/// What a script did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptOutcome {
    /// `client.test` results in order.
    pub tests: Vec<TestResult>,
    /// `client.log` lines in order.
    pub log: Vec<String>,
    /// The globals after the script: what the next request resolves `{{name}}` from.
    pub globals: BTreeMap<String, String>,
    /// Names the script set or cleared.
    pub changed: Vec<String>,
    /// Why the script stopped early: an error it threw, a syntax error or a limit.
    pub error: Option<String>,
    /// What was cut or left out, one sentence each.
    pub notes: Vec<String>,
    /// How the script process was confined: `seatbelt`, `landlock`, `process` or `in-process`.
    pub isolation: String,
    /// Wall time in milliseconds.
    pub millis: u64,
}

impl ScriptOutcome {
    fn failed(globals: &BTreeMap<String, String>, error: String) -> Self {
        Self {
            globals: globals.clone(),
            error: Some(error),
            ..Self::default()
        }
    }

    /// Whether every test passed and the script ended without an error.
    pub fn passed(&self) -> bool {
        self.error.is_none() && self.tests.iter().all(|t| t.passed)
    }
}

/// The results as the prelude returns them.
#[derive(Deserialize)]
struct Raw {
    tests: Vec<TestResult>,
    log: Vec<String>,
    globals: BTreeMap<String, String>,
    changed: Vec<String>,
}

fn cut(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut end = max;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
        s.push('…');
    }
    s
}

/// Applies the output limits to `out`: entries, line lengths, global names and values. Globals
/// that break a limit keep their earlier value.
fn limit(mut out: ScriptOutcome, before: &BTreeMap<String, String>) -> ScriptOutcome {
    if out.tests.len() > MAX_ENTRIES {
        out.tests.truncate(MAX_ENTRIES);
        out.notes.push(format!(
            "Only the first {MAX_ENTRIES} test results were kept."
        ));
    }
    for t in &mut out.tests {
        t.name = cut(std::mem::take(&mut t.name), MAX_LINE);
        t.message = t.message.take().map(|m| cut(m, MAX_LINE));
    }
    if out.log.len() > MAX_ENTRIES {
        out.log.truncate(MAX_ENTRIES);
        out.notes
            .push(format!("Only the first {MAX_ENTRIES} log lines were kept."));
    }
    out.log = std::mem::take(&mut out.log)
        .into_iter()
        .map(|l| cut(l, MAX_LINE))
        .collect();
    out.error = out.error.take().map(|e| cut(e, MAX_LINE));
    let mut globals = BTreeMap::new();
    let mut refused = Vec::new();
    for (k, v) in std::mem::take(&mut out.globals) {
        let fits = !k.is_empty()
            && k.len() <= MAX_LINE
            && !k.contains(['{', '}'])
            && v.len() <= MAX_GLOBAL_VALUE
            && globals.len() < MAX_ENTRIES;
        if fits {
            globals.insert(k, v);
        } else {
            if let Some(old) = before.get(&k) {
                globals.insert(k.clone(), old.clone());
            }
            refused.push(cut(k, 64));
        }
    }
    if !refused.is_empty() {
        out.notes.push(format!(
            "Globals left unchanged (empty name, braces in the name, a value over {} KiB or more than {MAX_ENTRIES}): {}.",
            MAX_GLOBAL_VALUE / 1024,
            refused.join(", ")
        ));
    }
    out.globals = globals;
    out.changed.truncate(MAX_ENTRIES);
    out.changed = std::mem::take(&mut out.changed)
        .into_iter()
        .map(|c| cut(c, MAX_LINE))
        .collect();
    out
}

/// Runs `input` in Boa inside this process, with the engine's limits. Used by the script process
/// ([`child_main`]); a caller in the IDE uses [`Runner`].
fn evaluate(input: &ScriptInput) -> ScriptOutcome {
    if input.script.len() > MAX_SCRIPT {
        return ScriptOutcome::failed(
            &input.globals,
            format!("The script is larger than {} KiB.", MAX_SCRIPT / 1024),
        );
    }
    let wire = serde_json::json!({ "response": input.response, "globals": input.globals });
    let mut context = Context::default();
    {
        let limits = context.runtime_limits_mut();
        limits.set_loop_iteration_limit(LOOP_LIMIT);
        limits.set_recursion_limit(RECURSION_LIMIT);
    }
    let reader = context
        .eval(Source::from_bytes(PRELUDE))
        .and_then(|prelude| {
            let f = prelude
                .as_callable()
                .ok_or_else(|| boa_engine::JsNativeError::typ().with_message("no prelude"))?;
            f.call(
                &JsValue::undefined(),
                &[JsValue::from(JsString::from(wire.to_string().as_str()))],
                &mut context,
            )
        });
    let reader = match reader {
        Ok(r) => r,
        Err(e) => return ScriptOutcome::failed(&input.globals, format!("prelude: {e}")),
    };
    let ran = context
        .eval(Source::from_bytes(input.script.as_bytes()))
        .and_then(|_| context.run_jobs());
    let error = ran.err().map(|e| e.to_string());
    let read = reader
        .as_callable()
        .ok_or_else(|| "the results cannot be read".to_owned())
        .and_then(|f| {
            f.call(&JsValue::undefined(), &[], &mut context)
                .map_err(|e| e.to_string())
        })
        .and_then(|v| {
            v.as_string()
                .map(|s| s.to_std_string_escaped())
                .ok_or_else(|| "the results are not text".to_owned())
        })
        .and_then(|text| serde_json::from_str::<Raw>(&text).map_err(|e| e.to_string()));
    match read {
        Ok(raw) => ScriptOutcome {
            tests: raw.tests,
            log: raw.log,
            globals: raw.globals,
            changed: raw.changed,
            error,
            ..ScriptOutcome::default()
        },
        Err(why) => ScriptOutcome::failed(
            &input.globals,
            error.unwrap_or_else(|| format!("The script's results cannot be read: {why}")),
        ),
    }
}

/// Sets the script process's resource limits through `set`, which gets the resource and the value
/// for both the soft and the hard limit: CPU time, no core files, and on Linux the data size
/// ([`DATA_LIMIT`]). Fails closed: the first limit that cannot be set is the error, and the script
/// must not run then.
#[cfg(unix)]
fn set_limits(
    set: &mut dyn FnMut(nix::sys::resource::Resource, u64) -> nix::Result<()>,
) -> Result<(), String> {
    use nix::sys::resource::Resource;
    let limits = [
        (Resource::RLIMIT_CPU, CPU_LIMIT_SECS),
        (Resource::RLIMIT_CORE, 0),
        #[cfg(target_os = "linux")]
        (Resource::RLIMIT_DATA, DATA_LIMIT),
    ];
    for (resource, value) in limits {
        set(resource, value).map_err(|e| format!("{resource:?} cannot be set to {value}: {e}"))?;
    }
    Ok(())
}

/// Limits the script process sets on itself before it reads the script: CPU time, no core files,
/// and on Linux its data size, the sandbox (Landlock, no network) when the kernel has it, and no
/// core dump at all (not dumpable: a refused allocation aborts the process, and a crash handler
/// such as apport would otherwise get its memory, the response, and hold the process for seconds
/// while it writes a report). The isolation that holds, or why the limits cannot be applied.
fn confine() -> Result<String, String> {
    #[cfg(unix)]
    {
        use nix::sys::resource::{getrlimit, setrlimit};
        set_limits(&mut |resource, value| {
            // Never above a hard limit the process already has: raising it is refused.
            let (_, hard) = getrlimit(resource)?;
            let value = value.min(hard);
            setrlimit(resource, value, value)
        })?;
    }
    #[allow(unused_mut)]
    let mut isolation = "process".to_owned();
    #[cfg(target_os = "linux")]
    {
        let empty = ferris_idea_sandbox::Policy {
            read: Vec::new(),
            write: Vec::new(),
            hosts: Vec::new(),
            listen_loopback: false,
            keychain: false,
            unix_socket: None,
            connect_socket: None,
        };
        if let Ok(policy) = empty.validate(None)
            && ferris_idea_sandbox::linux::enter(&policy).is_ok()
        {
            isolation = "landlock".into();
        }
        // After the namespace: writing its user map needs a dumpable process.
        nix::sys::prctl::set_dumpable(false)
            .map_err(|e| format!("the process cannot be made not dumpable: {e}"))?;
    }
    Ok(isolation)
}

/// The script process: reads a [`ScriptInput`] as JSON from standard input, runs it and writes
/// the [`ScriptOutcome`] as JSON to standard output. `ferris-idea http-script` runs this.
pub fn child_main() -> ExitCode {
    let out = serve(confine(), std::io::stdin());
    let text = serde_json::to_string(&out).unwrap_or_default();
    let mut stdout = std::io::stdout().lock();
    if stdout.write_all(text.as_bytes()).is_err() || stdout.flush().is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// What the script process answers: the script's outcome when `confined` holds the isolation, else
/// an error without reading or running the script.
fn serve(confined: Result<String, String>, input: impl Read) -> ScriptOutcome {
    let isolation = match confined {
        Ok(isolation) => isolation,
        Err(why) => {
            let mut out = ScriptOutcome::failed(
                &BTreeMap::new(),
                format!(
                    "The script did not run: the limits for scripts cannot be applied ({why})."
                ),
            );
            out.isolation = "none".into();
            return out;
        }
    };
    let mut bytes = Vec::new();
    let read = input.take(MAX_WIRE as u64 + 1).read_to_end(&mut bytes);
    let mut out = match read {
        Ok(_) if bytes.len() <= MAX_WIRE => match serde_json::from_slice::<ScriptInput>(&bytes) {
            Ok(input) => limit(evaluate(&input), &input.globals),
            Err(e) => ScriptOutcome::failed(&BTreeMap::new(), format!("bad input: {e}")),
        },
        _ => ScriptOutcome::failed(&BTreeMap::new(), "the input is too large".into()),
    };
    out.isolation = isolation;
    out
}

/// How scripts are started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runner {
    /// A script process: `program` with `args` runs [`child_main`].
    Process {
        /// The executable.
        program: PathBuf,
        /// Its arguments.
        args: Vec<OsString>,
    },
    /// Inside the calling process, for tests of crates that cannot start the script process.
    #[cfg(feature = "in-process")]
    InProcess,
}

impl Runner {
    /// The IDE's own executable as `ferris-idea http-script`.
    pub fn ide() -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(Self::Process {
            program,
            args: vec!["http-script".into()],
        })
    }

    /// Runs `input` and returns what the script did; failures of the process are the outcome's
    /// error, never a panic.
    pub fn run(&self, input: &ScriptInput) -> ScriptOutcome {
        let started = Instant::now();
        let mut out = match self {
            Self::Process { program, args } => run_process(program, args, input),
            #[cfg(feature = "in-process")]
            Self::InProcess => {
                let mut out = evaluate(input);
                out.isolation = "in-process".into();
                out
            }
        };
        out = limit(out, &input.globals);
        out.millis = started.elapsed().as_millis() as u64;
        out
    }
}

/// Starts the script process for `program`: inside Seatbelt on macOS (no network, reading only
/// the system and the executable's folder), with an empty environment elsewhere.
fn spawn(program: &std::path::Path, args: &[OsString]) -> Result<(Child, String), String> {
    #[cfg(target_os = "macos")]
    {
        let folder = program
            .parent()
            .and_then(|p| std::fs::canonicalize(p).ok())
            .ok_or_else(|| format!("{} has no folder", program.display()))?;
        let policy = ferris_idea_sandbox::Policy {
            read: vec![folder],
            write: Vec::new(),
            hosts: Vec::new(),
            listen_loopback: false,
            keychain: false,
            unix_socket: None,
            connect_socket: None,
        }
        .validate(None)
        .map_err(|p| {
            p.iter()
                .map(|p| p.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let child = ferris_idea_sandbox::SandboxCommand::new(policy, program)
            .args(args)
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("the sandbox for scripts cannot be applied: {e}"))?;
        Ok((child.child, "seatbelt".into()))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("the script process did not start: {e}"))?;
        Ok((child, String::new()))
    }
}

/// The resident memory of process `pid`, in bytes.
fn memory_of(system: &mut sysinfo::System, pid: u32) -> Option<u64> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate};
    let pid = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_memory(),
    );
    system.process(pid).map(sysinfo::Process::memory)
}

fn run_process(program: &std::path::Path, args: &[OsString], input: &ScriptInput) -> ScriptOutcome {
    let fail = |why: String| ScriptOutcome::failed(&input.globals, why);
    let wire = match serde_json::to_vec(input) {
        Ok(w) if w.len() <= MAX_WIRE => w,
        _ => return fail("The script and the response are too large to hand over.".into()),
    };
    // Without it nothing holds the script to its memory limit, so none runs.
    let mut system = match sysinfo::System::new() {
        Ok(s) => s,
        Err(e) => {
            return fail(format!(
                "The script was not run: its memory use cannot be watched on this system ({e})."
            ));
        }
    };
    let (mut child, isolation) = match spawn(program, args) {
        Ok(c) => c,
        Err(e) => return fail(e),
    };
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        let _ = child.wait();
        return fail("the script process has no pipes".into());
    };
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&wire);
    });
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.take(MAX_WIRE as u64 + 1).read_to_end(&mut out);
        out
    });
    let errors = std::thread::spawn(move || {
        let mut stderr = stderr;
        let mut out = Vec::new();
        let _ = Read::by_ref(&mut stderr)
            .take(MAX_STDERR)
            .read_to_end(&mut out);
        // The rest is read and dropped, so that the process never waits on a full pipe.
        let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        out
    });
    let started = Instant::now();
    let stopped = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                break status.success().then_some(()).ok_or(format!(
                    "The script process ended without a result ({status})."
                ));
            }
            Ok(None) => {}
            Err(e) => break Err(e.to_string()),
        }
        if started.elapsed() > WALL_LIMIT {
            break Err(format!(
                "The script was stopped after {} s, its time limit.",
                WALL_LIMIT.as_secs()
            ));
        }
        if memory_of(&mut system, child.id()).is_some_and(|m| m > MEMORY_LIMIT) {
            break Err(format!(
                "The script was stopped: it used more than {} MiB of memory, its limit.",
                MEMORY_LIMIT / (1024 * 1024)
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if stopped.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let _ = writer.join();
    let bytes = reader.join().unwrap_or_default();
    let errors = errors.join().unwrap_or_default();
    let stopped = stopped.map_err(|why| {
        if String::from_utf8_lossy(&errors).contains(ALLOCATION_REFUSED) {
            format!(
                "The script was stopped: it asked for more memory than its limit of {} MiB.",
                DATA_LIMIT / (1024 * 1024)
            )
        } else {
            why
        }
    });
    if let Err(why) = stopped {
        let mut out = fail(why);
        out.isolation = isolation;
        return out;
    }
    if bytes.len() > MAX_WIRE {
        return fail("The script's results are too large.".into());
    }
    match serde_json::from_slice::<ScriptOutcome>(&bytes) {
        Ok(mut out) => {
            if !isolation.is_empty() {
                out.isolation = isolation;
            }
            out
        }
        Err(e) => fail(format!("The script's results cannot be read: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(script: &str, body: &str) -> ScriptInput {
        let headers = vec![
            (
                "Content-Type".to_owned(),
                "application/json; charset=utf-8".to_owned(),
            ),
            ("Set-Cookie".to_owned(), "a=1".to_owned()),
            ("Set-Cookie".to_owned(), "b=2".to_owned()),
        ];
        ScriptInput {
            script: script.into(),
            response: ScriptResponse::new(200, &headers, Some(body)).0,
            globals: BTreeMap::from([("kept".to_owned(), "yes".to_owned())]),
        }
    }

    /// `SPEC-0046` v7 behaviour 13: the documented API in the engine itself.
    #[test]
    fn the_api_of_client_and_response() {
        let out = limit(
            evaluate(&input(
                r#"
                client.test("status", function () { client.assert(response.status === 200, "not 200"); });
                client.test("fails", function () { client.assert(response.body.path === "/x", "wrong path"); });
                client.test("throws", function () { null.x; });
                client.global.set("seen", response.body.path);
                client.global.set("count", 3);
                client.global.clear("kept");
                client.log("mime", response.contentType.mimeType, response.contentType.charset);
                client.log(response.headers.valueOf("content-type"), response.headers.valuesOf("set-cookie"));
                client.log(client.global.get("seen"), client.global.get("none"), client.global.isEmpty());
                "#,
                r#"{"path": "/login"}"#,
            )),
            &BTreeMap::new(),
        );
        assert_eq!(out.error, None);
        let results: Vec<(&str, bool)> = out
            .tests
            .iter()
            .map(|t| (t.name.as_str(), t.passed))
            .collect();
        assert_eq!(
            results,
            [("status", true), ("fails", false), ("throws", false)]
        );
        assert_eq!(out.tests[1].message.as_deref(), Some("wrong path"));
        assert!(out.tests[2].message.is_some());
        assert_eq!(
            out.globals,
            BTreeMap::from([
                ("count".to_owned(), "3".to_owned()),
                ("seen".to_owned(), "/login".to_owned()),
            ])
        );
        assert_eq!(out.changed, ["seen", "count", "kept"]);
        assert_eq!(
            out.log,
            [
                "mime application/json utf-8",
                "application/json; charset=utf-8 [\"a=1\",\"b=2\"]",
                "/login null false",
            ]
        );
        assert!(!out.passed());
    }

    /// `SPEC-0046` v8 behaviour 13: the process limits are all set, and a limit that cannot be
    /// set stops the script before it is read or run.
    #[cfg(unix)]
    #[test]
    fn limits_fail_closed() {
        use nix::sys::resource::Resource;
        let mut set = Vec::new();
        set_limits(&mut |resource, value| {
            set.push((resource, value));
            Ok(())
        })
        .unwrap();
        assert!(set.contains(&(Resource::RLIMIT_CPU, CPU_LIMIT_SECS)));
        assert!(set.contains(&(Resource::RLIMIT_CORE, 0)));
        #[cfg(target_os = "linux")]
        assert!(set.contains(&(Resource::RLIMIT_DATA, DATA_LIMIT)));

        let mut tried = Vec::new();
        let refused = set_limits(&mut |resource, _| {
            tried.push(resource);
            if resource == Resource::RLIMIT_CORE {
                Err(nix::errno::Errno::EPERM)
            } else {
                Ok(())
            }
        });
        assert!(
            refused.as_ref().is_err_and(|e| e.contains("RLIMIT_CORE")),
            "{refused:?}"
        );
        assert_eq!(tried.last(), Some(&Resource::RLIMIT_CORE), "stops at once");

        let script = serde_json::to_vec(&input("client.log('ran');", "{}")).unwrap();
        let out = serve(Err("RLIMIT_DATA: EPERM".into()), script.as_slice());
        assert!(out.log.is_empty(), "the script must not run: {out:?}");
        assert!(
            out.error
                .as_deref()
                .is_some_and(|e| e.contains("did not run") && e.contains("RLIMIT_DATA")),
            "{out:?}"
        );
        let ran = serve(Ok("process".into()), script.as_slice());
        assert_eq!(ran.log, ["ran"]);
    }

    /// `SPEC-0046` v7 behaviour 13: no host functions, errors and the engine's limits.
    #[test]
    fn scripts_reach_nothing_and_stop_at_limits() {
        for probe in [
            "require('fs')",
            "process.exit(1)",
            "fetch('http://127.0.0.1/')",
            "new XMLHttpRequest()",
            "Deno.readTextFile('/etc/passwd')",
        ] {
            let out = evaluate(&input(&format!("{probe};"), "{}"));
            assert!(out.error.is_some(), "{probe} must fail: {out:?}");
        }
        let imported = evaluate(&input(
            "import('fs').then(() => client.log('loaded'), () => client.log('refused'));",
            "{}",
        ));
        assert_eq!(imported.log, ["refused"], "no module can be loaded");
        let out = evaluate(&input(
            "client.log(typeof require, typeof process, typeof fetch, typeof console);",
            "{}",
        ));
        assert_eq!(out.log, ["undefined undefined undefined undefined"]);
        let looped = evaluate(&input("client.log('before'); while (true) {}", "{}"));
        assert!(looped.error.is_some(), "{looped:?}");
        assert_eq!(looped.log, ["before"], "what ran before the limit is kept");
        assert_eq!(looped.globals.get("kept").map(String::as_str), Some("yes"));
        let deep = evaluate(&input("function f() { return f(); } f();", "{}"));
        assert!(deep.error.is_some(), "{deep:?}");
        let syntax = evaluate(&input("client.log(", "{}"));
        assert!(syntax.error.is_some());
        let big = "x".repeat(MAX_SCRIPT + 1);
        assert!(evaluate(&input(&big, "{}")).error.is_some());
        let not_json = evaluate(&input("client.log(typeof response.body);", "not json"));
        assert_eq!(not_json.log, ["string"]);
        let overwrite = evaluate(&input(
            "client = 1; response = 2; client.log('still');",
            "{}",
        ));
        assert_eq!(
            overwrite.log,
            ["still"],
            "client and response cannot be replaced"
        );
    }

    /// `SPEC-0046` v7 behaviour 13: what a script leaves is cut to the limits.
    #[test]
    fn results_are_limited() {
        let out = limit(
            evaluate(&input(
                "for (let i = 0; i < 1500; i++) { client.log('x'.repeat(5000)); client.test('t' + i, function(){}); }
                 client.global.set('huge', 'y'.repeat(70000));
                 client.global.set('{{bad}}', 1);",
                "{}",
            )),
            &BTreeMap::from([("huge".to_owned(), "old".to_owned())]),
        );
        assert_eq!(out.log.len(), MAX_ENTRIES);
        assert_eq!(out.tests.len(), MAX_ENTRIES);
        assert!(out.log[0].len() <= MAX_LINE + '…'.len_utf8());
        assert_eq!(out.globals.get("huge").map(String::as_str), Some("old"));
        assert!(!out.globals.contains_key("{{bad}}"));
        assert_eq!(out.notes.len(), 3, "{:?}", out.notes);
        let (_, note) = ScriptResponse::new(200, &[], Some(&"z".repeat(MAX_SCRIPT_BODY + 1)));
        assert!(note.is_some());
    }
}
