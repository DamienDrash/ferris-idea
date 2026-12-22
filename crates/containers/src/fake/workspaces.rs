//! The fake engine's part for web IDE workspaces (`SPEC-0387` AK-14): networks that are made and
//! inspected, containers on more than one of them, images by digest and execs with input. Its
//! answers are shaped after Docker Engine 29.5.2's; [`FakeEngine::misbehave`] changes one of them.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use ferris_idea_netguard::secrets::WRITE_SCRIPT;
use serde_json::{Value, json};

use crate::devcontainer::PIDS_LIMIT;
use crate::devcontainer::context::append_file;
use crate::devcontainer::session::{BACKEND, HOME_SCRIPT, PROBE_SCRIPT};

use super::{FakeEngine, State, frame, query, respond};

/// What the fake keeps for workspaces; nothing of it answers before [`FakeEngine::workspaces`].
#[derive(Default)]
pub(super) struct Workspaces {
    on: bool,
    fault: Option<&'static str>,
    rootless: bool,
    /// Id and `networks/create` body.
    networks: Vec<(String, Value)>,
    /// Container id and network id joined after the create.
    joined: Vec<(String, String)>,
    /// References the engine has.
    images: Vec<String>,
    /// Path and value of each secret written.
    secrets: Vec<(String, Vec<u8>)>,
    /// Where a path in the container is on this machine ([`FakeEngine::run_locally`]).
    places: Vec<(String, String)>,
    /// Exec id and `exec` body.
    execs: Vec<(String, Value)>,
    /// Every JSON body received.
    bodies: Vec<String>,
    /// Kind and bytes of what a builder leaves.
    result: Option<(u8, Vec<u8>)>,
    /// What builders got on their standard input.
    contexts: Vec<Vec<u8>>,
    /// Container id, exit code and whether it ran out of memory.
    ended: Vec<(String, i64, bool)>,
    /// Name and inspection of each image loaded.
    built: Vec<(String, Value)>,
    /// Loads that broke off.
    cut: usize,
    /// Connections nobody reads.
    held: Vec<UnixStream>,
}

impl FakeEngine {
    /// Answers for web IDE workspaces too.
    pub fn workspaces(&self) {
        self.with(|st| st.ws.on = true);
    }

    /// From now on a program at or below `inside` runs as a process of this machine, with `inside`
    /// replaced by `outside` at the start of each argument: only with its exec's variables, its
    /// input and output on the exec's connection.
    pub fn run_locally(&self, inside: &str, outside: &str) {
        self.with(|st| st.ws.places.push((inside.to_owned(), outside.to_owned())));
    }

    /// The engine says it is rootless.
    pub fn rootless(&self) {
        self.with(|st| st.ws.rootless = true);
    }

    /// Gives one wrong answer from now on, `""` none.
    pub fn misbehave(&self, fault: &'static str) {
        self.with(|st| st.ws.fault = Some(fault).filter(|f| !f.is_empty()));
    }

    /// The engine has image `reference` already.
    pub fn has_image(&self, reference: &str) {
        self.with(|st| st.ws.images.push(reference.to_owned()));
    }

    /// What every builder leaves from now on: the bytes of an entry of `kind`, `b'0'` for a file.
    pub fn build_leaves(&self, kind: u8, bytes: Vec<u8>) {
        self.with(|st| st.ws.result = Some((kind, bytes)));
    }

    /// What builders got on their standard input, oldest first.
    pub fn contexts(&self) -> Vec<Vec<u8>> {
        self.with(|st| st.ws.contexts.clone()).unwrap_or_default()
    }

    /// Names of the images loaded and not removed, and how many loads broke off.
    pub fn loaded(&self) -> (Vec<String>, usize) {
        self.with(|st| {
            let names = st.ws.built.iter().map(|(n, _)| n.clone());
            (names.collect(), st.ws.cut)
        })
        .unwrap_or_default()
    }

    /// Path in the container and value of the secrets written so far.
    pub fn secrets(&self) -> Vec<(String, Vec<u8>)> {
        self.with(|st| st.ws.secrets.clone()).unwrap_or_default()
    }

    /// The JSON bodies received so far.
    pub fn bodies(&self) -> Vec<String> {
        self.with(|st| st.ws.bodies.clone()).unwrap_or_default()
    }

    /// Names of the networks made and not removed.
    pub fn networks_made(&self) -> Vec<String> {
        self.with(|st| {
            let names = st
                .ws
                .networks
                .iter()
                .filter_map(|(_, b)| b["Name"].as_str());
            names.map(str::to_owned).collect()
        })
        .unwrap_or_default()
    }

    /// Names of the running containers made by `containers/create`.
    pub fn running_made(&self) -> Vec<String> {
        self.with(|st| {
            let made = |n: &str| st.created.iter().any(|(c, _)| c == n);
            let up = st.containers.iter().filter(|c| c.running && made(&c.name));
            up.map(|c| c.name.clone()).collect()
        })
        .unwrap_or_default()
    }
}

/// A chunked body; `None` when it breaks off.
pub(super) fn chunks(from: &mut impl std::io::BufRead) -> Option<Vec<u8>> {
    let mut whole = Vec::new();
    loop {
        let mut line = String::new();
        from.read_line(&mut line).ok()?;
        let size = usize::from_str_radix(line.trim(), 16).ok()?;
        let at = whole.len();
        whole.resize(at + size + 2, 0);
        from.read_exact(&mut whole[at..]).ok()?;
        whole.truncate(at + size);
        if size == 0 {
            return Some(whole);
        }
    }
}

/// A load whose body broke off.
pub(super) fn cut_off(st: &mut State) {
    st.ws.cut += 1;
}

/// Takes an image archive as the engine does: what its list names, under the names it gives.
pub(super) fn load(st: &mut State, tar: &[u8], stream: &mut UnixStream) {
    let mut files: Vec<(String, &[u8])> = Vec::new();
    let mut at = 0;
    while let Some(head) = tar.get(at..at + 512).filter(|h| h[0] != 0) {
        let text = |b: &[u8]| String::from_utf8_lossy(b).trim_end_matches('\0').to_owned();
        let size = usize::from_str_radix(&text(&head[124..136]), 8).unwrap_or(0);
        files.push((text(&head[..100]), &tar[at + 512..at + 512 + size]));
        at += 512 + size.next_multiple_of(512);
    }
    let file = |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, d)| *d);
    let read = |name: &str| serde_json::from_slice::<Value>(file(name)?).ok();
    let fault = st.ws.fault.unwrap_or_default();
    let list = read("manifest.json").unwrap_or_default();
    let config = list[0]["Config"].as_str().unwrap_or_default().to_owned();
    let mut layers = read(&config).unwrap_or_default()["rootfs"]["diff_ids"].clone();
    if fault == "the engine shows other layers" {
        layers = json!(["sha256:00"]);
    }
    if fault == "the disk is full" || layers.is_null() {
        let body = json!({"errorDetail": {"message": "no space left"}, "error": "no space left"});
        respond(stream, "200 OK", body.to_string().as_bytes(), true);
        return;
    }
    let image = json!({"Id": config, "RootFS": {"Type": "layers", "Layers": layers}, "Config": {}});
    for name in list[0]["RepoTags"].as_array().into_iter().flatten() {
        let name = name.as_str().unwrap_or_default().to_owned();
        st.ws.built.retain(|(n, _)| *n != name);
        st.ws.built.push((name, image.clone()));
    }
    respond(stream, "200 OK", b"{\"stream\":\"Loaded image\"}\n", true);
}

/// An exec that runs on this machine: its id, command line and `exec` body.
pub(super) struct Local {
    id: String,
    command: Vec<String>,
    body: Value,
}

/// Keeps the bodies of execs, and answers the one a start asks for when it runs on this machine.
pub(super) fn local(st: &mut State, (method, path): (&str, &str), body: &Value) -> Option<Local> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match (method, parts.as_slice()) {
        ("POST", ["containers", _, "exec"]) => {
            let id = format!("e{}", st.execs.len() + 1);
            st.ws.execs.push((id, body.clone()));
            None
        }
        ("POST", ["exec", id, "start"]) => {
            let body = st.ws.execs.iter().rfind(|(e, _)| e == id)?.1.clone();
            let below = |a: &str| {
                let mut places = st.ws.places.iter();
                places.find_map(|(i, o)| Some(format!("{o}{}", a.strip_prefix(i.as_str())?)))
            };
            let arguments: Vec<String> = serde_json::from_value(body["Cmd"].clone()).ok()?;
            below(arguments.first()?)?;
            let command = arguments.into_iter().map(|a| below(&a).unwrap_or(a));
            Some(Local {
                id: (*id).to_owned(),
                command: command.collect(),
                body,
            })
        }
        _ => None,
    }
}

/// Runs `run` with the exec's connection as its input and output, in the engine's frames.
pub(super) fn run_local(stream: UnixStream, state: &Mutex<State>, run: Local) {
    let Ok(mut input) = stream.try_clone() else {
        return;
    };
    let out = Arc::new(Mutex::new(stream));
    let send = |bytes: &[u8]| {
        out.lock()
            .is_ok_and(|mut s| s.write_all(bytes).and_then(|()| s.flush()).is_ok())
    };
    send(b"HTTP/1.1 101 UPGRADED\r\nConnection: Upgrade\r\nUpgrade: tcp\r\n\r\n");
    let vars: Vec<String> = serde_json::from_value(run.body["Env"].clone()).unwrap_or_default();
    let child = Command::new(&run.command[0])
        .args(&run.command[1..])
        .env_clear()
        .envs(vars.iter().filter_map(|v| v.split_once('=')))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let code = match child {
        Err(e) => {
            send(&frame(2, format!("exec failed: {e}").as_bytes()));
            127
        }
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                // Not `io::copy`: on Linux it splices, which keeps the pipe's lock while it waits
                // for the socket, and the program cannot read what it was sent.
                std::thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    while let Ok(got @ 1..) = input.read(&mut buf) {
                        if stdin.write_all(&buf[..got]).is_err() {
                            break;
                        }
                    }
                });
            }
            let pump = |n: u8, mut from: Box<dyn Read + Send>| {
                let mut buf = [0u8; 4096];
                while let Ok(got @ 1..) = from.read(&mut buf) {
                    if !send(&frame(n, &buf[..got])) {
                        break;
                    }
                }
            };
            let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
            std::thread::scope(|s| {
                if let Some(e) = stderr {
                    s.spawn(|| pump(2, Box::new(e)));
                }
                if let Some(o) = stdout {
                    pump(1, Box::new(o));
                }
            });
            child
                .wait()
                .ok()
                .and_then(|s| s.code())
                .map_or(137, i64::from)
        }
    };
    if let Ok(mut st) = state.lock()
        && let Some(e) = st.execs.iter_mut().find(|e| e.0 == run.id)
    {
        e.3 = Some(code);
    }
    if let Ok(s) = out.lock() {
        let _ = s.shutdown(std::net::Shutdown::Both);
    }
}

/// The body container `name` was last created with.
fn body_of<'a>(st: &'a State, name: &str) -> Option<&'a Value> {
    st.created.iter().rfind(|(n, _)| n == name).map(|(_, b)| b)
}

fn is_gateway(body: &Value) -> bool {
    body["Labels"]["dev.ferris-idea.role"] == "gateway"
}

fn is_builder(body: &Value) -> bool {
    body["Labels"]["dev.ferris-idea.role"] == "builder"
}

/// Ends the builder `id`.
fn end(st: &mut State, id: &str, code: i64, memory: bool) {
    st.ws.ended.push((id.to_owned(), code, memory));
    if let Some(c) = st.find(id) {
        c.running = false;
    }
}

/// The ids of the networks container `id` is in: its `NetworkMode` and those joined later.
fn networks_of(st: &State, id: &str) -> Vec<(String, String)> {
    let name = st.containers.iter().find(|c| c.id == id).map(|c| &c.name);
    let mode = name
        .and_then(|n| body_of(st, n))
        .map(|b| &b["HostConfig"]["NetworkMode"]);
    let own = st.ws.networks.iter().filter(|(net, b)| {
        mode == Some(&b["Name"]) || st.ws.joined.contains(&(id.to_owned(), net.clone()))
    });
    own.map(|(net, b)| {
        (
            net.clone(),
            b["Name"].as_str().unwrap_or_default().to_owned(),
        )
    })
    .collect()
}

fn network_json(st: &State, at: usize) -> Value {
    let (id, body) = &st.ws.networks[at];
    let private = body["Internal"] == true;
    let fault = st.ws.fault.filter(|_| private);
    let mut v = body.clone();
    v["Id"] = json!(id);
    let mut range = json!({"Subnet": "172.20.0.0/16"});
    if fault == Some("the host has an address") {
        range["Gateway"] = json!("172.20.0.1");
    }
    v["IPAM"] = json!({"Driver": "default", "Config": [range]});
    v["EnableIPv6"] = json!(fault == Some("the network has IPv6"));
    v["Internal"] = json!(private && fault != Some("the network is not internal"));
    let mut inside = serde_json::Map::new();
    let up = st.containers.iter().filter(|c| c.running);
    for (n, c) in up
        .filter(|c| networks_of(st, &c.id).iter().any(|x| x.0 == *id))
        .enumerate()
    {
        let ip = format!("172.20.0.{}/16", n + 2);
        inside.insert(
            c.id.clone(),
            json!({"Name": c.name, "IPv4Address": ip, "IPv6Address": ""}),
        );
    }
    if fault == Some("a stranger is in the network") {
        inside.insert("ffff".into(), json!({"IPv4Address": "172.20.0.99/16"}));
    }
    v["Containers"] = Value::Object(inside);
    v
}

fn container_json(st: &State, id: &str, name: &str, running: bool) -> Option<Value> {
    let body = body_of(st, name)?;
    let gateway = is_gateway(body);
    let fault = st.ws.fault;
    let mut host = body["HostConfig"].clone();
    for own in ["PidMode", "UTSMode", "UsernsMode"] {
        if host[own].is_null() {
            host[own] = json!("");
        }
    }
    let mut networks = serde_json::Map::new();
    for (net, name) in networks_of(st, id) {
        networks.insert(name, json!({"NetworkID": net, "Gateway": ""}));
    }
    if networks.is_empty() {
        return None;
    }
    if !gateway && fault == Some("the workspace is on a second network") {
        networks.insert("bridge".into(), json!({"NetworkID": "b0"}));
    }
    if !gateway && fault == Some("the workspace publishes a port") {
        host["PortBindings"] = json!({"3000/tcp": [{"HostIp": "0.0.0.0", "HostPort": "3000"}]});
    }
    if !gateway {
        match fault {
            Some("the workspace has raw sockets") => host["CapAdd"] = json!(["CHOWN", "NET_RAW"]),
            Some("a right appears with the start") if running => {
                host["CapAdd"] = json!(["NET_ADMIN"]);
            }
            Some("the workspace may trace processes") => host["CapAdd"] = json!(["CAP_SYS_PTRACE"]),
            Some("the workspace is privileged") => host["Privileged"] = json!(true),
            Some("the workspace has a device") => {
                host["Devices"] =
                    json!([{"PathOnHost": "/dev/kvm", "PathInContainer": "/dev/kvm"}]);
            }
            Some("the workspace shares the host network stack") => {
                host["PidMode"] = json!("host");
            }
            Some("the workspace runs in another runtime") => host["Runtime"] = json!("other"),
            Some("the size was left out") => host["MemorySwap"] = json!(-1),
            _ => {}
        }
    }
    if gateway && fault == Some("the gateway has more rights") {
        host["CapAdd"] = json!(["NET_ADMIN"]);
    }
    let running = running && !(gateway && fault == Some("the gateway ends at once"));
    let ended = st.ws.ended.iter().rfind(|(e, ..)| e == id);
    let (code, memory) = ended.map_or((0, false), |(_, code, memory)| (*code, *memory));
    let other = !gateway && !is_builder(body) && fault == Some("another image was started");
    let image = if other {
        json!("sha256:00")
    } else {
        body["Image"].clone()
    };
    Some(json!({
        "Id": id, "Name": format!("/{name}"), "Image": image,
        "State": {"Running": running, "ExitCode": code, "OOMKilled": memory},
        "Config": {"User": body["User"], "Env": body["Env"], "Labels": body["Labels"],
            "Entrypoint": body["Entrypoint"]},
        "Mounts": mounts_of(&host, fault.filter(|_| !gateway)), "HostConfig": host,
        "NetworkSettings": {"Networks": networks, "Ports": {}}
    }))
}

/// The mounts of a container as its inspection lists them.
fn mounts_of(host: &Value, fault: Option<&str>) -> Value {
    let asked = host["Mounts"].as_array().into_iter().flatten();
    let mut list: Vec<Value> = asked
        .map(|m| {
            let own = m["Target"] == BACKEND;
            let rw = m["ReadOnly"] != true || (own && fault == Some("the backend is writable"));
            json!({"Type": m["Type"], "Source": m["Source"], "Destination": m["Target"], "RW": rw})
        })
        .collect();
    if fault == Some("the engine's socket is mounted") {
        list.push(json!({"Type": "bind", "Source": "/run/docker.sock",
            "Destination": "/run/docker.sock", "RW": false}));
    }
    json!(list)
}

/// The running figures of a container whose limits hold, or not.
fn stats_json(body: &Value, fault: &str) -> Value {
    let host = &body["HostConfig"];
    let mut v = json!({
        "memory_stats": {"usage": 417_792, "limit": host["Memory"]},
        "pids_stats": {"current": 1, "limit": PIDS_LIMIT},
        "cpu_stats": {"throttling_data": {"periods": 2}}
    });
    match fault {
        // As a rootless engine with gVisor answers that was told to ignore cgroups (measured).
        "no limit holds" => {
            v = json!({"memory_stats": {"usage": 347_480_064, "limit": 4_095_508_480_u64},
                "pids_stats": {"current": 83, "limit": u64::MAX},
                "cpu_stats": {"throttling_data": {"periods": 0}}});
        }
        "the processes are not limited" => v["pids_stats"]["limit"] = json!(u64::MAX),
        "the processor is not limited" => v["cpu_stats"] = json!({}),
        _ => {}
    }
    v
}

/// The file on this machine that a path in container `id` stands for.
fn outside(st: &State, inside: &str) -> Option<String> {
    let (_, body) = st.created.last()?;
    let mut mounts = body["HostConfig"]["Mounts"].as_array()?.iter();
    mounts.find_map(|m| {
        let rest = inside.strip_prefix(m["Target"].as_str()?)?;
        Some(format!("{}{rest}", m["Source"].as_str()?))
    })
}

fn ok(stream: &mut UnixStream, status: &str, v: &Value) -> bool {
    respond(stream, status, v.to_string().as_bytes(), false);
    true
}

/// Answers a request about workspaces; false leaves it to the fake's other answers.
pub(super) fn answer(
    st: &mut State,
    (method, path): (&str, &str),
    body: &Value,
    stream: &mut UnixStream,
) -> bool {
    if !st.ws.on {
        return false;
    }
    if !body.is_null() {
        st.ws.bodies.push(body.to_string());
    }
    let fault = st.ws.fault.unwrap_or_default();
    let error = |m: &str| json!({ "message": m });
    let bare = path.split('?').next().unwrap_or_default();
    let parts: Vec<&str> = bare.trim_start_matches('/').split('/').collect();
    match (method, parts.as_slice()) {
        ("GET", ["version"]) if fault == "the engine is old" => ok(
            stream,
            "200 OK",
            &json!({"Version": "24.0.9", "ApiVersion": "1.43"}),
        ),
        ("GET", ["info"]) => {
            let mut v = json!({"MemoryLimit": true, "SwapLimit": fault != "the engine has no swap limit",
                "CpuCfsQuota": true, "PidsLimit": true, "DefaultRuntime": "runc",
                "Runtimes": {"runc": {}}, "SecurityOptions": ["name=seccomp,profile=builtin"],
                "MemTotal": if fault == "the machine is small" { 2_u64 << 30 } else { 64 << 30 }});
            for r in &st.runtimes {
                v["Runtimes"][r] = json!({});
            }
            if let (true, Some(o)) = (st.ws.rootless, v["SecurityOptions"].as_array_mut()) {
                o.push(json!("name=rootless"));
            }
            ok(stream, "200 OK", &v)
        }
        ("GET", ["containers", key, "stats"]) => {
            let name = st.find(key).map(|c| c.name.clone()).unwrap_or_default();
            let Some(v) = body_of(st, &name).map(|b| stats_json(b, fault)) else {
                return false;
            };
            ok(stream, "200 OK", &v)
        }
        ("POST", ["networks", "create"]) => {
            if fault == "the network cannot be made" {
                return ok(
                    stream,
                    "500 Internal Server Error",
                    &error("no address pool"),
                );
            }
            if st
                .ws
                .networks
                .iter()
                .any(|(_, b)| b["Name"] == body["Name"])
            {
                return ok(stream, "409 Conflict", &error("network already exists"));
            }
            let id = format!("net{:04}", st.ws.networks.len() + st.history.len());
            st.ws.networks.push((id.clone(), body.clone()));
            ok(stream, "201 Created", &json!({ "Id": id }))
        }
        (_, ["networks", key, rest @ ..]) => {
            let named = |(id, b): &(String, Value)| id == key || b["Name"] == *key;
            let Some(at) = st.ws.networks.iter().position(named) else {
                return ok(stream, "404 Not Found", &error("network not found"));
            };
            match (method, rest) {
                ("GET", []) => {
                    let v = network_json(st, at);
                    ok(stream, "200 OK", &v)
                }
                ("DELETE", []) => {
                    if network_json(st, at)["Containers"]
                        .as_object()
                        .is_some_and(|c| !c.is_empty())
                        && !fault.contains("stranger")
                    {
                        return ok(
                            stream,
                            "403 Forbidden",
                            &error("network has active endpoints"),
                        );
                    }
                    st.ws.networks.remove(at);
                    respond(stream, "204 No Content", b"", false);
                    true
                }
                _ => {
                    if fault == "the gateway cannot join the outside" {
                        return ok(stream, "500 Internal Server Error", &error("cannot join"));
                    }
                    let id = st.ws.networks[at].0.clone();
                    let who = body["Container"].as_str().unwrap_or_default().to_owned();
                    st.ws.joined.push((who, id));
                    respond(stream, "200 OK", b"", false);
                    true
                }
            }
        }
        ("GET", ["containers", "json"]) if path.contains("filters=") => {
            let wanted = path.to_owned();
            let mine: Vec<Value> = st
                .containers
                .iter()
                .filter_map(|c| {
                    let labels = &body_of(st, &c.name)?["Labels"];
                    let ws = labels["dev.ferris-idea.workspace"].as_str()?;
                    wanted
                        .contains(ws)
                        .then(|| json!({"Id": c.id, "Labels": labels}))
                })
                .collect();
            ok(stream, "200 OK", &json!(mine))
        }
        ("GET", ["containers", key, "json"]) => {
            let Some(c) = st.find(key).cloned() else {
                return false;
            };
            match container_json(st, &c.id, &c.name, c.running) {
                Some(v) => ok(stream, "200 OK", &v),
                None => false,
            }
        }
        ("POST", ["containers", key, "start"]) if fault == "the workspace does not start" => {
            let c = st.find(key).map(|c| c.name.clone()).unwrap_or_default();
            if body_of(st, &c).is_none_or(is_gateway) {
                return false;
            }
            ok(
                stream,
                "500 Internal Server Error",
                &error("OCI runtime create failed"),
            )
        }
        ("POST", ["containers", key, "start"]) if fault == "the builder ends at once" => {
            let Some((id, name)) = st.find(key).map(|c| (c.id.clone(), c.name.clone())) else {
                return false;
            };
            if !body_of(st, &name).is_some_and(is_builder) {
                return false;
            }
            end(st, &id, 1, false);
            respond(stream, "204 No Content", b"", false);
            true
        }
        ("POST", ["containers", key, "attach"]) => {
            let Some(id) = st.find(key).map(|c| c.id.clone()) else {
                return false;
            };
            let _ = stream
                .write_all(b"HTTP/1.1 101 UPGRADED\r\nConnection: Upgrade\r\nUpgrade: tcp\r\n\r\n");
            if fault == "the builder never ends" {
                st.ws.held.extend(stream.try_clone());
                return true;
            }
            let mut context = Vec::new();
            let _ = stream.read_to_end(&mut context);
            st.ws.contexts.push(context);
            let (code, memory) = match fault {
                "the build fails" => (1, false),
                "the build runs out of memory" => (1, true),
                "the build is killed" => (137, false),
                _ => (0, false),
            };
            end(st, &id, code, memory);
            true
        }
        ("GET", ["containers", key, "logs"]) => {
            let name = st.find(key).map(|c| c.name.clone()).unwrap_or_default();
            if !body_of(st, &name).is_some_and(is_builder) {
                return false;
            }
            let mut out = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
            out.extend(frame(2, b"\x1b[36mINFO\x1b[0m[0001] RUN make\n"));
            out.extend(frame(1, b"make: \x1b]0;title\x07no rule\n"));
            let _ = stream.write_all(&out);
            true
        }
        ("GET", ["containers", _, "archive"]) => {
            let Some((kind, bytes)) = st.ws.result.clone() else {
                return ok(stream, "404 Not Found", &error("Could not find the file"));
            };
            let mut tar = Vec::new();
            let _ = append_file(&mut tar, "image.tar", 0o644, &bytes);
            tar[156] = kind;
            tar.resize(tar.len() + 1024, 0);
            // Read while the same client sends the load on another connection.
            if let Ok(mut stream) = stream.try_clone() {
                std::thread::spawn(move || respond(&mut stream, "200 OK", &tar, false));
            }
            true
        }
        ("DELETE", ["images", ..]) => {
            let name = bare.trim_start_matches("/images/");
            let before = st.ws.built.len();
            st.ws.built.retain(|(n, _)| n != name);
            if st.ws.built.len() == before {
                return false;
            }
            ok(stream, "200 OK", &json!([{ "Untagged": name }]))
        }
        ("DELETE", ["containers", key]) if fault == "the gateway cannot be removed" => {
            let c = st.find(key).map(|c| c.name.clone()).unwrap_or_default();
            if !body_of(st, &c).is_some_and(is_gateway) {
                return false;
            }
            ok(
                stream,
                "500 Internal Server Error",
                &error("removal failed"),
            )
        }
        ("POST", ["images", "create"]) => {
            let repo = query(path, "fromImage")
                .unwrap_or_default()
                .replace("%2F", "/");
            let tag = query(path, "tag").unwrap_or_default().replace("%3A", ":");
            let by = if tag.starts_with("sha256:") { '@' } else { ':' };
            st.ws.images.push(format!("{repo}{by}{tag}"));
            false
        }
        ("GET", ["images", .., "json"]) => {
            let name = bare
                .trim_start_matches("/images/")
                .trim_end_matches("/json");
            if let Some((_, v)) = st.ws.built.iter().find(|(n, _)| n == name) {
                return ok(stream, "200 OK", &v.clone());
            }
            if !st.ws.images.iter().any(|i| i == name) {
                return false;
            }
            let program = if name.contains("kaniko") && fault != "the builder is another program" {
                "/kaniko/executor"
            } else {
                "/usr/bin/ferris-idea-serve"
            };
            ok(
                stream,
                "200 OK",
                &json!({"Id": "sha256:cc", "Config": {
                    "Entrypoint": [program], "User": ""
                }}),
            )
        }
        ("POST", ["exec", id, "start"]) => {
            let Some(at) = st.execs.iter().position(|e| e.0 == *id) else {
                return false;
            };
            let cmd = st.execs[at].1.clone();
            let (text, code) = if cmd.iter().any(|a| a == "--check") {
                let silent = fault == "the gateway does not answer";
                (
                    "the gateway does not answer\n".to_owned(),
                    i64::from(silent),
                )
            } else if cmd.get(2).is_some_and(|s| s == HOME_SCRIPT) {
                let mode = if fault == "the home is open" {
                    "755"
                } else {
                    "700"
                };
                (format!("{} {mode}\n", cmd[5]), 0)
            } else if cmd == [BACKEND, "--version"] {
                match fault {
                    "the backend is another version" => ("ferris-idea-serve 0.0.1\n".into(), 0),
                    "the backend does not run" => ("exec: no such file or directory\n".into(), 127),
                    _ => ("ferris-idea-serve 9.9.9 (test)\n".to_owned(), 0),
                }
            } else if cmd.get(2).is_some_and(|s| s == PROBE_SCRIPT) {
                let file = outside(st, &cmd[4]).unwrap_or_default();
                let made = match fault {
                    "the probe is a link" => std::os::unix::fs::symlink("/etc/hosts", file).is_ok(),
                    "the probe is elsewhere" => true,
                    _ => std::fs::write(&file, "").is_ok_and(|()| {
                        // An engine as root leaves the file to the user it belongs to.
                        let folder = std::path::Path::new(&file).parent();
                        let of = folder.and_then(|f| std::fs::metadata(f).ok());
                        let uid = of.map(|m| std::os::unix::fs::MetadataExt::uid(&m));
                        std::os::unix::fs::chown(&file, uid, None).is_ok()
                    }),
                };
                (String::new(), i64::from(!made))
            } else if cmd.get(2).is_some_and(|s| s == WRITE_SCRIPT) {
                let _ = stream.write_all(
                    b"HTTP/1.1 101 UPGRADED\r\nConnection: Upgrade\r\nUpgrade: tcp\r\n\r\n",
                );
                let mut value = vec![0u8; cmd[7].parse().unwrap_or(0)];
                let _ = stream.read_exact(&mut value);
                let path = format!("{}/{}/{}", cmd[4], cmd[5], cmd[6]).replace("//", "/");
                let short = usize::from(fault == "a secret arrives cut off");
                let line = format!("0:{} 440 {}\n", cmd[8], value.len() - short);
                st.ws.secrets.push((path, value));
                let _ = stream.write_all(&frame(1, line.as_bytes()));
                st.execs[at].3 = Some(0);
                return true;
            } else {
                return false;
            };
            let mut out = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
            out.extend(frame(1, text.as_bytes()));
            let _ = stream.write_all(&out);
            st.execs[at].3 = Some(code);
            true
        }
        _ => false,
    }
}
