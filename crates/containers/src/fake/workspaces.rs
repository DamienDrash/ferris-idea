//! The fake engine's part for web IDE workspaces (`SPEC-0387` AK-14): networks that are made and
//! inspected, containers on more than one of them, images by digest and execs with input. Its
//! answers are shaped after Docker Engine 29.5.2's; [`FakeEngine::misbehave`] changes one of them.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

use ferris_idea_netguard::secrets::WRITE_SCRIPT;
use serde_json::{Value, json};

use super::{FakeEngine, State, frame, query, respond};

/// What the fake keeps for workspaces; nothing of it answers before [`FakeEngine::workspaces`].
#[derive(Default)]
pub(super) struct Workspaces {
    on: bool,
    fault: Option<&'static str>,
    /// Id and `networks/create` body.
    networks: Vec<(String, Value)>,
    /// Container id and network id joined after the create.
    joined: Vec<(String, String)>,
    /// References the engine has.
    images: Vec<String>,
    /// Path and value of each secret written.
    secrets: Vec<(String, Vec<u8>)>,
    /// Every JSON body received.
    bodies: Vec<String>,
}

impl FakeEngine {
    /// Answers for web IDE workspaces too.
    pub fn workspaces(&self) {
        self.with(|st| st.ws.on = true);
    }

    /// Gives one wrong answer from now on, `""` none.
    pub fn misbehave(&self, fault: &'static str) {
        self.with(|st| st.ws.fault = Some(fault).filter(|f| !f.is_empty()));
    }

    /// The engine has image `reference` already.
    pub fn has_image(&self, reference: &str) {
        self.with(|st| st.ws.images.push(reference.to_owned()));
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

/// The body container `name` was last created with.
fn body_of<'a>(st: &'a State, name: &str) -> Option<&'a Value> {
    st.created.iter().rfind(|(n, _)| n == name).map(|(_, b)| b)
}

fn is_gateway(body: &Value) -> bool {
    body["Labels"]["dev.ferris-idea.role"] == "gateway"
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
            Some("the workspace may trace processes") => host["CapAdd"] = json!(["CAP_SYS_PTRACE"]),
            Some("the workspace is privileged") => host["Privileged"] = json!(true),
            Some("the workspace has a device") => {
                host["Devices"] =
                    json!([{"PathOnHost": "/dev/kvm", "PathInContainer": "/dev/kvm"}]);
            }
            Some("the workspace shares the host network stack") => {
                host["PidMode"] = json!("host");
            }
            _ => {}
        }
    }
    if gateway && fault == Some("the gateway has more rights") {
        host["CapAdd"] = json!(["NET_ADMIN"]);
    }
    let running = running && !(gateway && fault == Some("the gateway ends at once"));
    Some(json!({
        "Id": id, "Name": format!("/{name}"), "State": {"Running": running},
        "Config": {"User": body["User"], "Env": body["Env"], "Labels": body["Labels"]},
        "Mounts": [], "HostConfig": host,
        "NetworkSettings": {"Networks": networks, "Ports": {}}
    }))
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
            if !st.ws.images.iter().any(|i| i == name) {
                return false;
            }
            ok(
                stream,
                "200 OK",
                &json!({"Id": "sha256:cc", "Config": {
                    "Entrypoint": ["/usr/bin/ferris-idea-serve"], "User": ""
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
            } else if cmd == ["id", "-g"] {
                ("1000\n".to_owned(), 0)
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
