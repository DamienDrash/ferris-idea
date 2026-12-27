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
use crate::devcontainer::session::{BACKEND, HOME_SCRIPT, KILL_SCRIPT, PROBE_SCRIPT};
use crate::devcontainer::usage::LIST_SCRIPT;
use crate::logs::rfc3339;

use super::{FakeEngine, State, frame, query, respond};

/// The entrypoint of every image but a builder's.
const GATEWAY: &str = "/usr/bin/ferris-idea-serve";

/// One end of a container, as its inspection reports it.
struct End {
    id: String,
    code: i64,
    /// It ran out of memory.
    memory: bool,
    /// When (RFC 3339).
    at: String,
}

/// What the fake keeps for workspaces; nothing of it answers before [`FakeEngine::workspaces`].
#[derive(Default)]
pub(super) struct Workspaces {
    on: bool,
    fault: Option<&'static str>,
    rootless: bool,
    /// Processor time each workspace has used, in milliseconds.
    processor: u64,
    /// Its processes beside the first one: id, parent, own time and that with its ended children's.
    processes: Vec<(u32, u32, u64, u64)>,
    /// Id and `networks/create` body.
    networks: Vec<(String, Value)>,
    /// `volumes/create` bodies.
    volumes: Vec<Value>,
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
    /// The ends of containers, oldest first.
    ended: Vec<End>,
    /// Name and inspection of each image loaded.
    built: Vec<(String, Value)>,
    /// Loads that broke off.
    cut: usize,
    /// Connections nobody reads.
    held: Vec<UnixStream>,
    /// Every process started for an exec.
    started: Vec<u32>,
}

impl FakeEngine {
    /// Answers for web IDE workspaces too.
    pub fn workspaces(&self) {
        self.with(|st| st.ws.on = true);
    }

    /// From now on a program at or below `inside` runs as a process of this machine, with `inside`
    /// replaced by `outside` at the start of each argument: only with its exec's variables, its
    /// input and output on the exec's connection. Its `HOME` is replaced the same way.
    pub fn run_locally(&self, inside: &str, outside: &str) {
        self.with(|st| st.ws.places.push((inside.to_owned(), outside.to_owned())));
    }

    /// The process ids of all programs run by [`FakeEngine::run_locally`], also the ended ones: a
    /// real engine's would be no children of the process that asks for them.
    pub fn started_locally(&self) -> Vec<u32> {
        self.with(|st| st.ws.started.clone()).unwrap_or_default()
    }

    /// The engine says it is rootless.
    pub fn rootless(&self) {
        self.with(|st| st.ws.rootless = true);
    }

    /// Every workspace has used `ms` of processor time so far, all of it by its backend.
    pub fn used_processor(&self, ms: u64) {
        self.used_by(ms, &[(11, 0, ms, ms)]);
    }

    /// Every workspace has used `whole` ms so far and has these processes: id, parent (0 for what the
    /// engine started), own time and that with its ended children's, in ms.
    pub fn used_by(&self, whole: u64, processes: &[(u32, u32, u64, u64)]) {
        self.with(|st| {
            st.ws.processor = whole;
            st.ws.processes = processes.to_vec();
        });
    }

    /// The workspaces' containers end at `at` (RFC 3339), for lack of memory or by themselves.
    pub fn workspaces_end(&self, at: &str, memory: bool) {
        self.with(|st| {
            let made = st.created.iter();
            let made = made.filter(|(_, b)| !is_gateway(b) && !is_builder(b));
            let names: Vec<String> = made.map(|(n, _)| n.clone()).collect();
            for name in names {
                let Some(id) = st.find(&name).filter(|c| c.running).map(|c| c.id.clone()) else {
                    continue;
                };
                st.set_running(&name, false, false);
                let code = if memory { 137 } else { 0 };
                st.ws.end(&id, code, memory, at.to_owned());
            }
        });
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

    /// Names of the volumes made and not removed.
    pub fn volumes_made(&self) -> Vec<String> {
        self.with(|st| {
            let names = st.ws.volumes.iter().filter_map(|b| b["Name"].as_str());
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
        ("POST", ["containers", container, "exec"]) => {
            let id = format!("e{}", st.execs.len() + 1);
            let mut body = body.clone();
            // An exec has the container's variables too, and its own ones win.
            let known = st.containers.iter().find(|c| c.id == *container);
            let name = known.map_or(*container, |c| c.name.as_str());
            let made = st.created.iter().rfind(|(n, _)| n == name);
            let vars = |b: Option<&Value>| b.and_then(|b| b["Env"].as_array().cloned());
            let mut env = vars(made.map(|(_, b)| b)).unwrap_or_default();
            env.extend(vars(Some(&body)).unwrap_or_default());
            body["Env"] = env.into();
            st.ws.execs.push((id, body));
            None
        }
        ("POST", ["exec", id, "start"]) => {
            let mut body = st.ws.execs.iter().rfind(|(e, _)| e == id)?.1.clone();
            let below = |a: &str| {
                // The closest one, whatever was said first.
                let places = st
                    .ws
                    .places
                    .iter()
                    .filter(|(i, _)| a.starts_with(i.as_str()));
                let (inside, outside) = places.max_by_key(|(i, _)| i.len())?;
                Some(format!("{outside}{}", &a[inside.len()..]))
            };
            let arguments: Vec<String> = serde_json::from_value(body["Cmd"].clone()).ok()?;
            // It ends only what holds its own mark, and does nothing where there is no `/proc`.
            let ends = arguments.get(2).is_some_and(|a| a == KILL_SCRIPT);
            if !ends {
                below(arguments.first()?)?;
            }
            let command = arguments.into_iter().map(|a| below(&a).unwrap_or(a));
            for v in body["Env"].as_array_mut().into_iter().flatten() {
                let home = v.as_str().and_then(|v| v.strip_prefix("HOME="));
                if let Some(home) = home.and_then(below) {
                    *v = format!("HOME={home}").into();
                }
            }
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
    // Under the lock, so that nobody sees the process before its id is noted.
    let noted = state.lock();
    let child = Command::new(&run.command[0])
        .args(&run.command[1..])
        .env_clear()
        .envs(vars.iter().filter_map(|v| v.split_once('=')))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    if let (Ok(mut st), Ok(child)) = (noted, &child) {
        st.ws.started.push(child.id());
    }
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

impl Workspaces {
    /// Container `id` ended at `at` (RFC 3339).
    pub(super) fn end(&mut self, id: &str, code: i64, memory: bool, at: String) {
        self.ended.push(End {
            id: id.to_owned(),
            code,
            memory,
            at,
        });
    }
}

/// Ends the builder `id`.
fn end(st: &mut State, id: &str, code: i64, memory: bool) {
    let at = rfc3339(st.tick());
    st.ws.end(id, code, memory, at);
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
        let from = if fault == Some("the gateway has another address") {
            40
        } else {
            2
        };
        let ip = format!("172.20.0.{}/16", n + from);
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
    if host.get("CapAdd").is_none() {
        // As the engine answers where none was asked for (29.10.2, measured).
        host["CapAdd"] = Value::Null;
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
            Some("the image can be written") => host["ReadonlyRootfs"] = json!(false),
            Some("the whole volume is mounted") => {
                for m in host["Mounts"].as_array_mut().into_iter().flatten() {
                    if m["Type"] == "volume" {
                        m["VolumeOptions"] = json!({"NoCopy": true});
                    }
                }
            }
            Some("the memory folders are left out") => host["Tmpfs"] = json!(null),
            Some("the size was left out") => host["MemorySwap"] = json!(-1),
            _ => {}
        }
    }
    if gateway && fault == Some("the gateway has more rights") {
        host["CapAdd"] = json!(["NET_ADMIN"]);
    }
    let running = running && !(gateway && fault == Some("the gateway ends at once"));
    // A start clears the code and the memory mark; the time of the last end stays.
    let ended = st.ws.ended.iter().rfind(|e| e.id == id);
    let (code, memory) = ended
        .filter(|_| !running)
        .map_or((0, false), |e| (e.code, e.memory));
    let at = ended.map_or("0001-01-01T00:00:00Z", |e| e.at.as_str());
    let other = !gateway && !is_builder(body) && fault == Some("another image was started");
    let image = if other {
        json!("sha256:00")
    } else {
        body["Image"].clone()
    };
    // The image's own, where the request names none.
    let program = match &body["Entrypoint"] {
        Value::Null if gateway => json!([GATEWAY]),
        own => own.clone(),
    };
    Some(json!({
        "Id": id, "Name": format!("/{name}"), "Image": image,
        "State": {"Running": running, "ExitCode": code, "OOMKilled": memory, "FinishedAt": at},
        "Config": {"User": body["User"], "Env": body["Env"], "Labels": body["Labels"],
            "Image": body["Image"], "Cmd": body["Cmd"], "Entrypoint": program},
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
            let mut made =
                json!({"Type": m["Type"], "Source": m["Source"], "Destination": m["Target"], "RW": rw});
            if m["Type"] == "volume" {
                // One without a name gets a random one of the engine.
                made["Driver"] = json!("local");
                made["Name"] = m["Source"].as_str().map_or(json!("d".repeat(64)), Value::from);
            }
            made
        })
        .collect();
    if fault == Some("a volume of somebody else is mounted") {
        list.push(
            json!({"Type": "volume", "Name": "other-app-data", "Destination": "/other",
            "Source": "/var/lib/docker/volumes/other-app-data/_data", "RW": true}),
        );
    }
    if fault == Some("the image has a volume of its own") {
        list.push(
            json!({"Type": "volume", "Name": "e".repeat(64), "Destination": "/var/cache",
            "Source": "/var/lib/docker/volumes/e/_data", "RW": true}),
        );
    }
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

/// The labels a request's `filters` name, each `<name>` or `<name>=<value>`.
fn wanted_labels(path: &str) -> Vec<String> {
    let mut text = Vec::new();
    let mut raw = query(path, "filters")
        .unwrap_or_default()
        .as_bytes()
        .to_vec();
    raw.reverse();
    while let Some(b) = raw.pop() {
        let two = raw.len().checked_sub(2).map(|n| [raw[n + 1], raw[n]]);
        let byte = two.filter(|_| b == b'%').and_then(|t| {
            let digits = std::str::from_utf8(&t).ok()?;
            u8::from_str_radix(digits, 16).ok()
        });
        if byte.is_some() {
            raw.truncate(raw.len() - 2);
        }
        text.push(byte.unwrap_or(b));
    }
    let filters: Value = serde_json::from_slice(&text).unwrap_or_default();
    serde_json::from_value(filters["label"].clone()).unwrap_or_default()
}

/// As the engine filters: every wanted label is there.
fn has_labels(labels: &Value, wanted: &[String]) -> bool {
    wanted.iter().all(|w| match w.split_once('=') {
        Some((name, value)) => labels[name] == value,
        None => !labels[w.as_str()].is_null(),
    })
}

/// The file on this machine that a path in container `id` stands for.
fn outside(st: &State, inside: &str) -> Option<String> {
    let (_, body) = st.created.last()?;
    let mut mounts = body["HostConfig"]["Mounts"].as_array()?.iter();
    mounts.find_map(|m| {
        let rest = inside.strip_prefix(m["Target"].as_str()?)?;
        let source = m["Source"].as_str()?;
        let Some(sub) = m["VolumeOptions"]["Subpath"].as_str() else {
            return Some(format!("{source}{rest}"));
        };
        let volume = st.ws.volumes.iter().find(|v| v["Name"] == source)?;
        let device = volume["DriverOpts"]["device"].as_str()?;
        Some(format!("{device}/{sub}{rest}"))
    })
}

/// A volume as the engine describes it.
fn volume_json(b: &Value) -> Value {
    json!({"Name": b["Name"], "Driver": b["Driver"], "Options": b["DriverOpts"],
        "Labels": b["Labels"], "Scope": "local"})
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
        ("POST", ["volumes", "create"]) => {
            let taken = st.ws.volumes.iter().find(|v| v["Name"] == body["Name"]);
            let mut made = volume_json(taken.unwrap_or(body));
            if taken.is_none() {
                st.ws.volumes.push(body.clone());
            }
            if fault == "the volume shows another folder" {
                made["Options"]["device"] = json!("/");
            }
            ok(stream, "201 Created", &made)
        }
        ("GET", ["volumes"]) => {
            let wanted = wanted_labels(path);
            let all = st.ws.volumes.iter();
            let list: Vec<Value> = all
                .filter(|v| has_labels(&v["Labels"], &wanted))
                .map(volume_json)
                .collect();
            // As the engine says that it has none.
            let list = if list.is_empty() {
                Value::Null
            } else {
                json!(list)
            };
            ok(
                stream,
                "200 OK",
                &json!({"Volumes": list, "Warnings": null}),
            )
        }
        (_, ["volumes", name]) => {
            let Some(at) = st.ws.volumes.iter().position(|v| v["Name"] == *name) else {
                return ok(stream, "404 Not Found", &error("no such volume"));
            };
            if method == "GET" {
                let v = volume_json(&st.ws.volumes[at]);
                return ok(stream, "200 OK", &v);
            }
            let used = st.containers.iter().any(|c| {
                let body = body_of(st, &c.name);
                let mounts = body.and_then(|b| b["HostConfig"]["Mounts"].as_array());
                mounts.is_some_and(|m| m.iter().any(|m| m["Source"] == *name))
            });
            if used {
                return ok(stream, "409 Conflict", &error("volume is in use"));
            }
            st.ws.volumes.remove(at);
            respond(stream, "204 No Content", b"", false);
            true
        }
        ("GET", ["version"]) if fault == "the engine knows no folder of a volume" => ok(
            stream,
            "200 OK",
            &json!({"Version": "25.0.6", "ApiVersion": "1.44"}),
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
            let Some(mut v) = body_of(st, &name).map(|b| stats_json(b, fault)) else {
                return false;
            };
            v["cpu_stats"]["cpu_usage"] = json!({"total_usage": st.ws.processor * 1_000_000});
            ok(stream, "200 OK", &v)
        }
        ("GET", ["containers", _, "top"]) if path.contains("bsdtime%20--cumulative") => {
            if fault == "the host has no ps" {
                return ok(stream, "500 Internal Server Error", &error("no ps"));
            }
            // As the host sees them: other ids, and what the engine started has a parent of its own.
            let row = |&(pid, parent, _, all): &(u32, u32, u64, u64)| {
                let parent = if parent == 0 { 40_000 } else { 50_000 + parent };
                let time = format!("{:3}:{:02}", all / 60_000, all / 1000 % 60);
                json!([(50_000 + pid).to_string(), parent.to_string(), time])
            };
            let first = (1, 0, 0, 0);
            let rows: Vec<Value> = std::iter::once(&first)
                .chain(&st.ws.processes)
                .map(row)
                .collect();
            ok(
                stream,
                "200 OK",
                &json!({"Titles": ["PID", "PPID", "TIME"], "Processes": rows}),
            )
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
            let wanted = wanted_labels(path);
            let mine: Vec<Value> = st
                .containers
                .iter()
                .filter_map(|c| {
                    let labels = &body_of(st, &c.name)?["Labels"];
                    has_labels(labels, &wanted).then(|| json!({"Id": c.id, "Labels": labels}))
                })
                .collect();
            ok(stream, "200 OK", &json!(mine))
        }
        ("GET", ["networks"]) if path.contains("filters=") => {
            let wanted = wanted_labels(path);
            let made = st.ws.networks.iter();
            let list: Vec<Value> = made
                .filter(|(_, b)| has_labels(&b["Labels"], &wanted))
                .map(|(id, b)| json!({"Id": id, "Name": b["Name"], "Labels": b["Labels"]}))
                .collect();
            ok(stream, "200 OK", &json!(list))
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
                GATEWAY
            };
            ok(
                stream,
                "200 OK",
                &json!({"Id": "sha256:cc", "Config": {
                    "Entrypoint": [program], "User": "",
                    "Volumes": if name.contains("with-volume") { json!({"/data": {}}) } else { json!(null) }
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
            } else if cmd.get(2).is_some_and(|s| s == LIST_SCRIPT) {
                let line = |&(pid, parent, own, all): &(u32, u32, u64, u64)| {
                    let (own, ended) = (own / 10, (all - own) / 10);
                    format!(
                        "{pid} (a) b) S {parent} 1 1 0 -1 0 0 0 0 0 {own} 0 {ended} 0 20 0 1 0 5\n"
                    )
                };
                let first = (1, 0, 0, 0);
                let all = std::iter::once(&first).chain(&st.ws.processes);
                let code = i64::from(fault == "the sandbox gives no list");
                (all.map(line).collect(), code)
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
