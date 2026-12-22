//! Debugging on the host of a remote project (`SPEC-0322`): the part of a Debug session that
//! differs from a local one. The adapter starts through the backend; every command, variable and
//! stop then flows through the normal [`DebugSession`] over the session stream.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_debugger::{
    Breakpoint, DebugSession, Kind, PathMap, Runtime, SourceBreakpoint, Target, attach_arguments,
    with_source_map,
};
use ferris_idea_remote::LiveProject;
use ferris_idea_remote::host_debug::{HostLink, java_exception_types, java_host, start_host_debug};
use ferris_idea_session::RpcError;
use serde_json::{Value, json};

use crate::debug_model::{Launch, Update};

/// Where a remote Debug session runs.
#[derive(Clone)]
pub struct RemoteLaunch {
    /// The project's connection.
    pub live: LiveProject,
    /// The project's stand-in folder in the window.
    pub stand_in: PathBuf,
    /// The host project folder.
    pub root: String,
    /// The `attach` parameter of an attach (`SPEC-0322` behaviour 10), else `None`.
    pub attach: Option<Value>,
    /// The folder in the target named by the user, which replaces detected mappings.
    pub target_root: Option<String>,
}

impl std::fmt::Debug for RemoteLaunch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RemoteLaunch({})", self.root)
    }
}

impl PartialEq for RemoteLaunch {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root && self.attach == other.attach
    }
}

impl Eq for RemoteLaunch {}

/// The placed breakpoints per file of a started session.
type Started = (DebugSession, BTreeMap<PathBuf, Vec<Breakpoint>>);

/// What the Debug console says before an attach to `host:port` from the host (`SPEC-0322`
/// behaviour 11): an address outside the host's loopback is not protected by Ferris IDEA.
fn address_note(host: &str, port: u16) -> Option<String> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    (!ferris_idea_debugger::is_loopback(bare)).then(|| {
        format!(
            "[Ferris IDEA] The traffic between the host and {host}:{port} is not protected by Ferris IDEA.\n"
        )
    })
}

/// The `attach` parameter of `dap.start` for a process or address the dialog offers
/// (`SPEC-0322` behaviour 10).
pub fn host_attach(target: &Target) -> Value {
    match target {
        Target::Pid(pid) => json!({ "kind": "pid", "pid": pid }),
        Target::Address { host, port } => json!({ "kind": "address", "host": host, "port": port }),
    }
}

/// Why the window does not attach `runtime`'s debugger to `attach` on the host, or `None`
/// (`SPEC-0322` behaviours 10 and 17). Go only as a headless Delve server on the host's loopback,
/// as for agents (behaviour 19): it speaks DAP itself, its port is neither encrypted nor
/// authenticated, and a Go process, container or pod is debugged by starting it (`SPEC-0147` v3).
pub fn host_attach_refusal(runtime: Runtime, attach: &Value) -> Option<String> {
    if runtime != Runtime::Go {
        return None;
    }
    if attach["kind"] != "address" {
        return Some(
            "Cannot attach: Go on a host is attached to as a headless Delve server by its host:port on the host's loopback; start other Go programs with Debug"
                .into(),
        );
    }
    let host = attach["host"].as_str().unwrap_or_default();
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    (!ferris_idea_debugger::is_loopback(bare)).then(|| {
        format!(
            "Cannot attach: a Delve server's port is not protected, so it is attached to on the host's loopback only, not {host}"
        )
    })
}

/// What the window says when the host does not start the adapter: its code and reason, and the
/// host's fix when it gives one, such as `-p 127.0.0.1:<port>:<port>` for a container port
/// published on every interface (`SPEC-0322` behaviour 12).
fn host_refusal(e: &RpcError) -> String {
    match &e.hint {
        Some(fix) => format!("{}: {}; {fix}", e.code.as_str(), e.message),
        None => format!("{}: {}", e.code.as_str(), e.message),
    }
}

/// Starts the adapter on the host and launches or attaches.
pub fn start(
    launch: &Launch,
    remote: &RemoteLaunch,
    mut arguments: Value,
    breakpoints: &BTreeMap<PathBuf, Vec<SourceBreakpoint>>,
    send: &dyn Fn(Update),
) -> Result<Started, String> {
    let link = HostLink::Live(remote.live.clone());
    // An attach does not know the host root before it asks (`dap.plan` gave it for a launch).
    let root = if remote.root.is_empty() {
        link.call("dap.adapters", json!({}), Duration::from_secs(30))
            .ok()
            .and_then(|a| a["root"].as_str().map(str::to_owned))
            .ok_or("the host named no project folder")?
    } else {
        remote.root.clone()
    };
    let paths = Some(PathMap::new(&remote.stand_in, &root));
    let attaching = remote.attach.is_some();
    let runtime = launch.kind.runtime();
    let adapter = match (attaching, runtime) {
        (true, Some(r)) => r.adapter_name(),
        _ => launch.kind.adapter_name(),
    };
    let mut params = json!({ "mode": if attaching { "attach" } else { "launch" } });
    if let Some(attach) = &remote.attach {
        params["attach"] = attach.clone();
    }
    if !attaching && launch.kind == Kind::Java {
        params["main_class"] = json!(launch.program.to_string_lossy());
    }
    if !launch.prepare.is_empty() {
        send(Update::Output(format!("$ {}\n", launch.prepare)));
        params["prepare"] = json!(launch.prepare);
    }
    let debug = start_host_debug(&link, adapter, params, paths).map_err(|e| host_refusal(&e))?;
    if let Some(text) = debug.adapter.prepared.as_deref().filter(|t| !t.is_empty()) {
        send(Update::Output(text.to_owned()));
    }
    let info = debug.adapter;
    // js-debug runs the program in a second session the owner's window opens, which a share of
    // this one would not show (`SPEC-0323` v22 behaviour 96).
    if adapter != "js-debug" {
        send(Update::HostSession(info.session.clone()));
    }
    let mut client = debug.client;
    let id = launch_id(launch);
    if launch.kind == Kind::Java {
        client = client
            .with_exception_types(java_exception_types(&link, &info.session))
            .with_host(Box::new(java_host(&link, &info.session, &remote.stand_in)));
    }
    if attaching {
        let runtime = runtime.ok_or("this kind of program is not attached to")?;
        let target = match (&info.address, info.pid) {
            (Some((host, port)), _) => {
                if let Some(note) = address_note(host, *port) {
                    send(Update::Output(note));
                }
                // What Stop does to the program is the Delve server's doing, so it is said.
                if runtime == Runtime::Go {
                    send(Update::Output(
                        ferris_idea_debugger::DELVE_SERVER_NOTE.to_owned(),
                    ));
                }
                Target::Address {
                    host: host.clone(),
                    port: *port,
                }
            }
            (None, Some(pid)) => Target::Pid(pid),
            (None, None) => return Err("the host named no attach target".into()),
        };
        let mut arguments = attach_arguments(runtime, &target, &PathBuf::from(&root))?;
        let mappings = match &remote.target_root {
            Some(folder) => vec![(root.clone(), folder.clone())],
            None => info.mappings.clone(),
        };
        with_source_map(runtime, &mut arguments, &mappings);
        return if runtime == Runtime::Node {
            DebugSession::launch_js_on(
                debug.connect,
                "attach",
                arguments,
                breakpoints,
                &launch.special,
                Box::new(client),
            )
        } else {
            DebugSession::attach_on(client, &id, arguments, breakpoints, &launch.special)
        }
        .map_err(|e| format!("cannot attach: {e}"));
    }
    if launch.kind == Kind::Java
        && let Some(c) = &info.classpath
    {
        arguments["modulePaths"] = c["modules"].clone();
        arguments["classPaths"] = c["classes"].clone();
        if !c["project"].is_null() {
            arguments["projectName"] = c["project"].clone();
        }
    }
    if matches!(launch.kind, Kind::Node | Kind::PackageScript) {
        DebugSession::launch_js_on(
            debug.connect,
            "launch",
            arguments,
            breakpoints,
            &launch.special,
            Box::new(client),
        )
    } else {
        DebugSession::launch_on(client, &id, arguments, breakpoints, &launch.special)
    }
    .map_err(|e| e.to_string())
}

fn launch_id(launch: &Launch) -> String {
    match launch.kind {
        Kind::Java => "java".into(),
        k => k.adapter_name().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0322 behaviour 11 (AK-14): only an address outside the host's loopback gets the note.
    #[test]
    fn an_address_outside_the_hosts_loopback_is_said_to_be_unprotected() {
        for host in ["127.0.0.1", "127.0.0.2", "::1", "[::1]", "localhost"] {
            assert_eq!(address_note(host, 5005), None, "{host}");
        }
        let note = address_note("10.0.0.7", 5005).unwrap();
        assert!(
            note.contains("10.0.0.7:5005") && note.contains("not protected"),
            "{note}"
        );
        assert!(address_note("build.example", 2345).is_some());
    }

    /// SPEC-0322 behaviours 10 and 17 (AK-18, window): the dialog's `127.0.0.1:<port>` row for Go
    /// reaches the host as an address and is attached to, as for agents; a Go process, container
    /// or pod and an address outside the host's loopback are refused before the host is asked.
    #[test]
    fn the_window_attaches_go_only_to_a_delve_server_on_the_hosts_loopback() {
        let rows = crate::attach_view::attach_rows(&[], "127.0.0.1:38213");
        let go = rows
            .iter()
            .find(|r| r.runtime == Runtime::Go)
            .expect("a Go row for the host's loopback");
        assert_eq!(go.detail, "dlv --headless");
        let attach = host_attach(go.target.as_ref().unwrap());
        assert_eq!(
            attach,
            json!({ "kind": "address", "host": "127.0.0.1", "port": 38213 })
        );
        assert_eq!(host_attach_refusal(Runtime::Go, &attach), None);
        for host in ["localhost", "::1", "[::1]"] {
            let attach = json!({ "kind": "address", "host": host, "port": 2345 });
            assert_eq!(host_attach_refusal(Runtime::Go, &attach), None, "{host}");
        }
        let far = json!({ "kind": "address", "host": "10.0.0.7", "port": 2345 });
        let why = host_attach_refusal(Runtime::Go, &far).unwrap();
        assert!(
            why.contains("loopback") && why.contains("10.0.0.7"),
            "{why}"
        );
        for other in [
            host_attach(&Target::Pid(42)),
            json!({ "kind": "docker", "container": "api", "port": 2345 }),
            json!({ "kind": "pod", "pod": "api", "port": 2345 }),
        ] {
            let why = host_attach_refusal(Runtime::Go, &other).unwrap();
            assert!(why.contains("headless Delve"), "{why}");
        }
        // Other runtimes are left to the host, which knows their targets.
        for runtime in [
            Runtime::Python,
            Runtime::Java,
            Runtime::Node,
            Runtime::Native,
        ] {
            assert_eq!(host_attach_refusal(runtime, &far), None, "{runtime:?}");
            assert_eq!(
                host_attach_refusal(runtime, &host_attach(&Target::Pid(42))),
                None
            );
        }
    }
}
