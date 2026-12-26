//! The start of a web IDE workspace on its private network (`SPEC-0387` behaviours 31–38): its
//! egress gateway first, every step judged by what the engine answers, the secrets as files, and
//! nothing left running when a step fails. A local dev container has none of this and says so.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_netguard::egress::{
    self, check_engine, check_network, container_network, member_ip, network_create, network_name,
};
use ferris_idea_netguard::gateway::{self, Egress, UPLINK, parse_gateway_image};
use ferris_idea_netguard::secrets::{SECRETS_DIR, WRITE_SCRIPT, written};
use ferris_idea_netguard::{SecretFiles, check_env};
use serde::Serialize;
use serde_json::{Value, json};

use super::builder;
use super::context::query_value;
use super::session::{Inner, SET_UPS, at_home, rootless};
use super::up::{Isolation, STEP_TIMEOUT, UpError};
use super::{CAPABILITIES, Plan, Source, Switches};
use crate::images::ImageRef;
use crate::{ContainerAction, DockerError, DockerHost, ExecOptions, StopFlag};

/// How long a gateway may take until it answers, and a secret until it is written.
pub(super) const READY: Duration = Duration::from_secs(20);
/// What the engine must say about each namespace: `""` is the container's own.
pub(super) const NAMESPACES: [(&str, &str); 5] = [
    ("PidMode", ""),
    ("UTSMode", ""),
    ("UsernsMode", ""),
    ("IpcMode", "private"),
    ("CgroupnsMode", "private"),
];

/// The label that names the server which made a network or container, by its own random id: another
/// server on the same engine never takes it for its own (`SPEC-0386` behaviour 71).
pub const SERVER_LABEL: &str = "dev.ferris-idea.server";

/// Whether `id` can be a server's id: 32 lower-case hex digits.
pub fn is_server_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The network a workspace starts on. There is no default: only the desktop's own dev containers
/// may use the open one (behaviour 31).
#[derive(Debug)]
pub enum Network {
    /// The engine's `bridge`, as local dev containers use it: nothing is isolated.
    Open,
    /// The private network of a web IDE workspace.
    Private(Private),
}

/// Writes secrets into one workspace's container as root, over standard input (behaviour 38).
#[derive(Debug, Clone)]
pub struct SecretWriter {
    host: DockerHost,
    container: String,
    /// The group of the workspace's user, which may read them.
    gid: u32,
}

impl SecretWriter {
    /// Writes each of `secrets`, whole or not at all, in place of one with its name, and compares what
    /// the container shows with the plan. The error names a file and never a value.
    pub fn write(&self, secrets: &SecretFiles) -> Result<(), UpError> {
        let root = ExecOptions {
            user: Some("0:0".into()),
            ..ExecOptions::default()
        };
        for (path, value) in secrets.files() {
            let (folder, name) = path.split_once('/').unwrap_or(("", path));
            let command = [
                "/bin/sh",
                "-c",
                WRITE_SCRIPT,
                "sh",
                SECRETS_DIR,
                folder,
                name,
                &value.len().to_string(),
                &self.gid.to_string(),
            ]
            .map(str::to_owned);
            let out = self
                .host
                .exec_with(&self.container, &command, &root, Some(value), READY)?;
            if out.exit_code != Some(0) || out.output.trim() != written(value.len(), self.gid) {
                return Err(refuse(format!(
                    "the secret {path} did not arrive in the workspace as planned"
                )));
            }
        }
        Ok(())
    }
}

/// Makes and writes the secrets that live minutes, once the container runs; an error ends the start.
pub type WriteFresh = Arc<dyn Fn(SecretWriter) -> Result<(), String> + Send + Sync>;

/// [`WriteFresh`] of a workspace, if it has such secrets.
#[derive(Clone, Default)]
struct Fresh(Option<WriteFresh>);

impl std::fmt::Debug for Fresh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Fresh({})", self.0.is_some())
    }
}

/// What the server hands over for a workspace.
#[derive(Debug)]
pub struct Private {
    pub(super) workspace: String,
    egress: Vec<Egress>,
    gateway_image: String,
    secrets: SecretFiles,
    fresh: Fresh,
    pub(super) inner: Box<Inner>,
    /// The image that builds, by digest; without it nothing is built.
    pub(super) builder: Option<String>,
    pub(super) result_limit: u64,
    ready: Duration,
    /// How long a start may take, its build included.
    time: Duration,
    /// It is an AI agent's container, which gets less than a workspace's ([`super::agent`]).
    pub(super) agent: bool,
}

/// The private network of a started workspace (behaviour 40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrivateNetwork {
    /// Network name.
    pub network: String,
    /// Container of the egress gateway.
    pub gateway: String,
    /// Number of `egress_allow` entries; 0 lets nothing out.
    pub egress_entries: usize,
}

pub(super) fn refuse(e: impl ToString) -> UpError {
    UpError::Network(e.to_string())
}

impl Private {
    /// The settings of workspace `workspace` (8 to 40 of `[a-z0-9]`). Without a gateway image there
    /// is no workspace: `workspaces.gateway_image` of `SPEC-0386` behaviour 8a.
    pub fn new(
        workspace: &str,
        egress: Vec<Egress>,
        gateway_image: Option<&str>,
        secrets: SecretFiles,
        inner: Inner,
    ) -> Result<Self, UpError> {
        network_name(workspace).map_err(refuse)?;
        let image = gateway_image.ok_or_else(|| {
            refuse("workspaces.gateway_image is not set, so no workspace can start")
        })?;
        Ok(Self {
            workspace: workspace.to_owned(),
            egress,
            gateway_image: parse_gateway_image(image).map_err(refuse)?,
            secrets,
            fresh: Fresh::default(),
            inner: Box::new(inner),
            builder: None,
            result_limit: builder::RESULT_LIMIT,
            ready: READY,
            time: STEP_TIMEOUT,
            agent: false,
        })
    }

    /// The settings of an AI agent's container under an id of its own (`SPEC-0386` behaviour 67d): `hosts` is all it may
    /// reach, and it gets no secret.
    pub fn for_agent(
        id: &str,
        hosts: Vec<Egress>,
        gateway_image: Option<&str>,
        inner: Inner,
    ) -> Result<Self, UpError> {
        let made = Self::new(id, hosts, gateway_image, SecretFiles::default(), inner)?;
        Ok(Self {
            agent: true,
            ..made
        })
    }

    /// Lets this workspace build its image with the operator's builder `image`
    /// (`workspaces.builder_image`), named by its digest. Without it a plan that needs a build is
    /// refused (behaviours 36, 36b).
    pub fn with_builder(mut self, image: &str) -> Result<Self, UpError> {
        let r = pinned(image).map_err(|_| {
            refuse(format!(
                "workspaces.builder_image {image:?} must be pinned by its digest: \
                 <image>@sha256:<64 hex digits>"
            ))
        })?;
        self.builder = Some(r.full());
        Ok(self)
    }

    /// Has `write` make and write the secrets that live minutes when the others are written: a build
    /// before may take longer than they live (behaviour 25). It keeps the writer to write new ones.
    pub fn with_fresh(mut self, write: WriteFresh) -> Self {
        self.fresh = Fresh(Some(write));
        self
    }

    /// The largest packed image a build may leave, [`builder::RESULT_LIMIT`] unless said otherwise.
    pub fn with_result_limit(mut self, bytes: u64) -> Self {
        self.result_limit = bytes;
        self
    }

    /// How long a start may take, [`STEP_TIMEOUT`] unless said otherwise.
    pub fn start_within(mut self, time: Duration) -> Self {
        self.time = time;
        self
    }

    /// How long the gateway may take until it answers, 20 seconds unless said otherwise.
    pub fn ready_within(mut self, time: Duration) -> Self {
        self.ready = time;
        self
    }

    /// Refuses what a workspace may not have before anything is touched (behaviours 23, 32a, 36).
    pub(super) fn check_plan(&self, plan: &Plan) -> Result<(), UpError> {
        self.inner.backend.check_disk()?;
        let env = plan.container_env.iter().chain(&plan.remote_env);
        check_env(env.map(|(k, v)| (k.as_str(), v.as_str()))).map_err(refuse)?;
        // Nothing of the project may lie over the secrets, beside them or above them.
        let taken = plan.mounts.iter().find(|m| {
            let t = Path::new(&m.target);
            t.starts_with("/run/ferris-idea")
                || Path::new(SECRETS_DIR).starts_with(t)
                || t.components().any(|c| c.as_os_str() == "..")
        });
        if let Some(m) = taken {
            return Err(refuse(format!("a mount at {} is not possible", m.target)));
        }
        // The person's switches add SYS_PTRACE or leave out `no-new-privileges`; with either the
        // workspace has more than the fixed set, and `sudo` could change the secrets.
        if plan.switches != Switches::default() {
            let on = plan.switches.loosened().join(", ");
            return Err(refuse(format!(
                "its hardening cannot be loosened under the network lock ({on})"
            )));
        }
        // The engine's own build is not contained (behaviour 36): a finished image pinned by its digest
        // starts, or one the operator's builder makes. The message does not mention the isolation.
        if !plan.features.is_empty() {
            return Err(no_build("features, which are installed in a build,"));
        }
        match &plan.source {
            Some(Source::Image(image)) => {
                project_image(image)?;
            }
            Some(Source::Build { args, .. }) if self.builder.is_some() => {
                // They are in the engine's inspection of the builder and may stay in the image.
                check_env(args.iter().map(|(k, v)| (k.as_str(), v.as_str())))
                    .map_err(|e| refuse(format!("build.args: {e}")))?;
            }
            _ => return Err(no_builder()),
        }
        self.inner.check_plan(plan)
    }

    fn lists(&self, host: &str, port: u16) -> bool {
        self.egress
            .iter()
            .any(|e| e.port == port && e.host.eq_ignore_ascii_case(host))
    }
}

pub(super) fn no_build(what: &str) -> UpError {
    UpError::NoBuildUnderIsolation(format!(
        "this workspace runs under a network lock, which does not contain {what} yet. Build the \
         image elsewhere, push it to a registry listed in workspaces.egress_allow, and name it in \
         devcontainer.json by its @sha256: digest"
    ))
}

/// A Dockerfile without a builder.
pub(super) fn no_builder() -> UpError {
    let UpError::NoBuildUnderIsolation(why) = no_build("a Dockerfile build (build.dockerfile)")
    else {
        return refuse("no build");
    };
    UpError::NoBuildUnderIsolation(format!(
        "{why}; or the server's operator names a builder in workspaces.builder_image"
    ))
}

/// [`pinned`] for a name a project gives: never an image that was built for some workspace.
fn project_image(image: &str) -> Result<ImageRef, UpError> {
    let r = pinned(image)?;
    if r.repository.eq_ignore_ascii_case(builder::BUILT) {
        return Err(refuse(format!(
            "image {image:?} was built for a workspace, and no project may name one of those"
        )));
    }
    Ok(r)
}

/// Reads an image reference that names a whole SHA-256 digest; any other is refused, since what a
/// tag names can change (behaviour 36).
pub(super) fn pinned(image: &str) -> Result<ImageRef, UpError> {
    let whole = |d: &str| {
        let hex = d.strip_prefix("sha256:").unwrap_or_default();
        hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    };
    ImageRef::parse(image)
        .filter(|r| r.digest.as_deref().is_some_and(whole))
        .ok_or_else(|| {
            refuse(format!(
                "image {image:?} is not pinned by its digest; name it as <image>@sha256:<64 hex digits>"
            ))
        })
}

/// Checks the rights the engine gave the workspace's container (behaviour 35): not privileged,
/// every capability dropped and only [`CAPABILITIES`] added, no device, no namespace of the host or
/// of another container; for an `agent` no capability at all and an image it cannot write
/// (`SPEC-0386` behaviour 67d). An answer that is missing or that this does not know counts as wrong.
pub(super) fn check_rights(container: &Value, agent: bool) -> Result<(), UpError> {
    let host = &container["HostConfig"];
    let whose = if agent { "agent" } else { "workspace" };
    let wrong = |what: String| Err(refuse(format!("the {whose}'s container {what}")));
    if host["Privileged"] != false {
        return wrong("is privileged".into());
    }
    let names = |field: &str| -> Option<Vec<String>> {
        let list = host[field].as_array()?.iter().map(|c| {
            let c = c.as_str()?.to_ascii_uppercase();
            Some(c.strip_prefix("CAP_").unwrap_or(&c).to_owned())
        });
        list.collect()
    };
    if names("CapDrop").is_none_or(|d| !d.iter().any(|c| c == "ALL")) {
        return wrong("does not drop all capabilities".into());
    }
    // The engine leaves an empty list out.
    let none = agent && host.get("CapAdd").is_some_and(Value::is_null);
    let Some(added) = names("CapAdd").or(none.then(Vec::new)) else {
        return wrong("does not say which capabilities were added".into());
    };
    let may = |c: &str| !agent && CAPABILITIES.contains(&c);
    if let Some(c) = added.iter().find(|c| !may(c)) {
        return wrong(format!("has the added capability {c}"));
    }
    if host["SecurityOpt"] != json!(["no-new-privileges:true"]) {
        return wrong("may gain privileges".into());
    }
    if agent && host["ReadonlyRootfs"] != true {
        return wrong("has an image it can write".into());
    }
    let empty = |v: &Value| v.is_null() || v.as_array().is_some_and(Vec::is_empty);
    for field in ["Devices", "DeviceRequests", "DeviceCgroupRules"] {
        if !empty(&host[field]) {
            return wrong(format!("has a device ({field})"));
        }
    }
    for field in ["Binds", "VolumesFrom"] {
        if !empty(&host[field]) {
            return wrong(format!("has mounts nobody planned ({field})"));
        }
    }
    for (field, own) in NAMESPACES {
        if host[field] != own {
            return wrong(format!("may share a namespace of the host ({field})"));
        }
    }
    Ok(())
}

/// The registry the engine asks for `r`, and its port.
fn registry(r: &ImageRef) -> (String, u16) {
    let first = r.repository.split_once('/').map(|(h, _)| h);
    // The engine takes the first part for a host also when it has a capital letter.
    let host = |h: &&str| {
        h.contains(['.', ':']) || *h == "localhost" || h.bytes().any(|b| b.is_ascii_uppercase())
    };
    match first.filter(host) {
        None | Some("docker.io" | "index.docker.io") => ("registry-1.docker.io".into(), 443),
        Some(h) => match h.rsplit_once(':').map(|(n, p)| (n, p.parse())) {
            Some((name, Ok(port))) => (name.to_owned(), port),
            _ => (h.to_owned(), 443),
        },
    }
}

fn missing(host: &str, port: u16) -> String {
    format!(
        "{host} is not on the organisation's allowlist; add \"{host}:{port}\" to \
         workspaces.egress_allow"
    )
}

/// A workspace's network with its gateway running.
pub(super) struct Ready<'a> {
    pub(super) host: &'a DockerHost,
    pub(super) private: &'a Private,
    network_id: String,
    uplink_id: String,
    gateway_id: String,
    /// The part of the container's request that joins it, and its proxy variables.
    pub(super) container: Value,
    /// User and group everything of the workspace runs as (`SPEC-0386` behaviour 57).
    pub(super) user: (u32, u32),
    /// When the start began; it ends after [`Private::start_within`] (`SPEC-0386` behaviour 54).
    since: Instant,
}

/// The name of agent `id`'s volume.
pub(super) fn volume_name(id: &str) -> String {
    format!("ferris-idea-agent-{id}-work")
}

/// Removes the volume of `id` if there is one; what it shows is the project's and stays.
fn remove_volume(host: &DockerHost, id: &str) -> Result<(), UpError> {
    let name = volume_name(id);
    let found = match host.json(&format!("/volumes/{name}")) {
        Err(DockerError::Http(404, _)) => return Ok(()),
        other => other?,
    };
    if found["Labels"][egress::LABEL] != id {
        return Err(UpError::Foreign(name));
    }
    match host.call("DELETE", &format!("/volumes/{name}")) {
        Ok(_) | Err(DockerError::Http(404, _)) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Removes what belongs to `workspace` by its label: its containers, then the gateway, then the
/// network. `keep` is a stopped container left for inspection.
pub(super) fn close(host: &DockerHost, workspace: &str, keep: Option<&str>) -> Result<(), UpError> {
    let network = network_name(workspace).map_err(refuse)?;
    let filter = json!({"label": [format!("{}={workspace}", egress::LABEL)]}).to_string();
    let list = host.json(&format!(
        "/containers/json?all=1&filters={}",
        query_value(&filter)
    ))?;
    let mut mine: Vec<(bool, &str)> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((gateway::is_gateway(&c["Labels"]), c["Id"].as_str()?)))
        .filter(|(_, id)| Some(*id) != keep)
        .collect();
    mine.sort_unstable();
    // One that cannot be removed does not keep the others running.
    let mut failed = None;
    for (_, id) in mine {
        match host.call("DELETE", &format!("/containers/{id}?force=1&v=1")) {
            Ok(_) | Err(DockerError::Http(404, _)) => {}
            Err(e) => failed = failed.or(Some(e)),
        }
    }
    // The image built for it goes with it, once no container uses it.
    if let Err(e) = builder::remove_image(host, workspace) {
        failed = failed.or(Some(e));
    }
    if let Some(e) = failed {
        return Err(e.into());
    }
    remove_volume(host, workspace)?;
    let found = match host.json(&format!("/networks/{network}")) {
        Ok(v) => v,
        Err(DockerError::Http(404, _)) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if found["Labels"][egress::LABEL] != workspace {
        return Err(UpError::Foreign(network));
    }
    host.call("DELETE", &format!("/networks/{network}"))?;
    Ok(())
}

/// Removes everything of workspace `workspace` (the id given to [`Private::new`]): its containers,
/// gateway and network, also those of a start that is under way, which then fails. Nothing there is
/// no error.
pub fn remove(host: &DockerHost, workspace: &str) -> Result<(), UpError> {
    close(host, workspace, None)
}

/// The ids of all workspaces of `server` of which the engine has a container, a network or a volume, sorted.
/// Those of another server on the engine are not among them.
pub fn found(host: &DockerHost, server: &str) -> Result<Vec<String>, UpError> {
    if !is_server_id(server) {
        return Err(refuse("the server has no id of its own"));
    }
    let labels = [egress::LABEL, &format!("{SERVER_LABEL}={server}")];
    let filter = query_value(&json!({ "label": labels }).to_string());
    let mut ids = std::collections::BTreeSet::new();
    for path in ["/containers/json?all=1&", "/networks?", "/volumes?"] {
        let mut list = host.json(&format!("{path}filters={filter}"))?;
        // The engine names no list at all when it has no volume.
        if let Some(volumes) = list.get_mut("Volumes").map(Value::take) {
            list = if volumes.is_null() {
                json!([])
            } else {
                volumes
            };
        }
        let list = list
            .as_array()
            .ok_or_else(|| refuse("the engine's list of workspaces is no list"))?;
        // Asked again: an engine that ignores the filter must not cost another server its own.
        let label = |v: &Value| {
            let labels = &v["Labels"];
            let id = labels[egress::LABEL].as_str()?;
            (labels[SERVER_LABEL] == server).then(|| id.to_owned())
        };
        ids.extend(list.iter().filter_map(label));
    }
    Ok(ids.into_iter().collect())
}

/// The container of workspace `workspace` beside its gateway, whether it runs or not.
pub fn container_of(host: &DockerHost, workspace: &str) -> Result<Option<String>, UpError> {
    network_name(workspace).map_err(refuse)?;
    let filter = json!({"label": [format!("{}={workspace}", egress::LABEL)]}).to_string();
    let list = host.json(&format!(
        "/containers/json?all=1&filters={}",
        query_value(&filter)
    ))?;
    let mut all = list.as_array().into_iter().flatten();
    let own = all.find(|c| !gateway::is_gateway(&c["Labels"]));
    Ok(own.and_then(|c| c["Id"].as_str()).map(str::to_owned))
}

/// The workspace a container of [`super::up::container_name`] was started for, from its label.
pub(super) fn workspace_of(inspect: &Value) -> Option<String> {
    let labels = inspect.pointer("/Config/Labels")?;
    labels.get(egress::LABEL)?.as_str().map(str::to_owned)
}

/// Refuses, before anything is made, an isolation in which this engine starts no workspace
/// (`SPEC-0386` behaviours 8, 53): gVisor where it is missing, and gVisor on a rootless engine, which
/// starts nothing with size limits. Nothing else is taken in its place.
pub(super) fn check_isolation(
    info: &Value,
    isolation: Isolation,
    gvisor: bool,
) -> Result<(), UpError> {
    match isolation {
        Isolation::Container => return Ok(()),
        Isolation::Gvisor => {}
        // It would fall back to a looser isolation without saying so.
        Isolation::Prefer => {
            return Err(refuse("a web IDE workspace needs its isolation named"));
        }
    }
    let why = if rootless(info)? {
        "gVisor cannot limit a workspace's size on a rootless engine, which this one is"
    } else if !gvisor {
        "gVisor (runsc) was asked for, but this engine does not offer it"
    } else {
        return Ok(());
    };
    Err(refuse(format!("{why}. {SET_UPS}")))
}

/// Makes the network and starts the gateway (behaviours 32c, 32d); on a failure removes both.
/// `info` is the engine's `/info`.
pub(super) fn open<'a>(
    host: &'a DockerHost,
    private: &'a Private,
    info: &Value,
) -> Result<Ready<'a>, UpError> {
    let user = private.inner.user(info)?;
    check_engine(&host.info()?.version).map_err(refuse)?;
    close(host, &private.workspace, None)?;
    open_inner(host, private, user).map_err(|why| take_back(host, private, None, why))
}

/// Removes what a failed start made; when that fails too, the reason says so.
fn take_back(host: &DockerHost, private: &Private, keep: Option<&str>, why: UpError) -> UpError {
    match close(host, &private.workspace, keep) {
        Ok(()) => why,
        Err(e) => refuse(format!(
            "{why}. What was already started could not be removed: {e}"
        )),
    }
}

pub(super) fn id_of(v: &Value) -> Result<String, UpError> {
    let id = v.get("Id").and_then(Value::as_str).unwrap_or_default();
    if id.is_empty() {
        return Err(DockerError::Parse("no id".into()).into());
    }
    Ok(id.to_owned())
}

/// The id of the outside network, made when it is missing.
fn uplink(host: &DockerHost) -> Result<String, UpError> {
    let path = format!("/networks/{UPLINK}");
    let found = match host.json(&path) {
        Err(DockerError::Http(404, _)) => {
            // Another workspace may make it at the same moment.
            match host.call_json("POST", "/networks/create", &gateway::uplink_create()) {
                Ok(_) | Err(DockerError::Http(409, _)) => {}
                Err(e) => return Err(e.into()),
            }
            host.json(&path)?
        }
        other => other?,
    };
    gateway::check_uplink(&found).map_err(refuse)
}

fn open_inner<'a>(
    host: &'a DockerHost,
    private: &'a Private,
    user: (u32, u32),
) -> Result<Ready<'a>, UpError> {
    let since = Instant::now();
    let ws = private.workspace.as_str();
    let server = json!(private.inner.server);
    let mut body = network_create(ws).map_err(refuse)?;
    body["Labels"][SERVER_LABEL] = server.clone();
    let network_id = id_of(&host.call_json("POST", "/networks/create", &body)?)?;
    let network = host.json(&format!("/networks/{network_id}"))?;
    check_network(ws, &network, &[]).map_err(refuse)?;
    let range = gateway::subnet(&network)
        .ok_or_else(|| refuse("the engine names no private IPv4 range"))?;
    let uplink_id = uplink(host)?;

    let image = &private.gateway_image;
    let inspect = operators_image(host, image)?;
    let entrypoint: Vec<String> = inspect
        .pointer("/Config/Entrypoint")
        .and_then(|e| serde_json::from_value(e.clone()).ok())
        .filter(|e: &Vec<String>| !e.is_empty())
        .ok_or_else(|| {
            refuse(format!(
                "{image} has no entrypoint, so it is not the server's"
            ))
        })?;

    let mut body = gateway::container_create(ws, image, &range, &private.egress).map_err(refuse)?;
    body["Labels"][SERVER_LABEL] = server;
    let name = gateway::container_name(ws).map_err(refuse)?;
    let gateway_id =
        id_of(&host.call_json("POST", &format!("/containers/create?name={name}"), &body)?)?;
    host.call_body(
        &format!("/networks/{uplink_id}/connect"),
        &json!({"Container": gateway_id}),
    )?;
    host.call("POST", &format!("/containers/{gateway_id}/start"))?;
    let ready = Ready {
        host,
        private,
        network_id,
        uplink_id,
        gateway_id,
        container: Value::Null,
        user,
        since,
    };
    let network = ready.check_gateway(&[])?;

    let check: Vec<String> = entrypoint
        .into_iter()
        .chain(gateway::check_command(&range))
        .collect();
    let started = Instant::now();
    loop {
        let out = host.exec(&ready.gateway_id, &check, &ExecOptions::default(), READY)?;
        if out.exit_code == Some(0) {
            break;
        }
        ready.check_gateway(&[])?;
        if started.elapsed() > private.ready {
            let why = out.output.trim();
            return Err(refuse(format!("the egress gateway is not ready: {why}")));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let ip = member_ip(&network, &ready.gateway_id)
        .ok_or_else(|| refuse("the engine names no address of the egress gateway"))?;
    let container = container_network(ws, (ip, gateway::PORT).into()).map_err(refuse)?;
    Ok(Ready { container, ..ready })
}

/// What the engine says about `image`, which the operator named by its digest; pulled when it is missing.
pub(super) fn operators_image(host: &DockerHost, image: &str) -> Result<Value, UpError> {
    if let Some(v) = image_of(host, image)? {
        return Ok(v);
    }
    host.pull(image, &StopFlag::default(), |_| {})?;
    image_of(host, image)?.ok_or_else(|| refuse(format!("{image} was not pulled")))
}

pub(super) fn image_of(host: &DockerHost, reference: &str) -> Result<Option<Value>, UpError> {
    let r = ImageRef::parse(reference)
        .ok_or_else(|| refuse(format!("{reference:?} is no image reference")))?;
    match host.json(&format!("/images/{}/json", r.full())) {
        Ok(v) => Ok(Some(v)),
        Err(DockerError::Http(404, _)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Ready<'_> {
    /// Checks the gateway and that the network holds it and `others` only; answers the network.
    fn check_gateway(&self, others: &[&str]) -> Result<Value, UpError> {
        let ws = &self.private.workspace;
        let gateway = self
            .host
            .json(&format!("/containers/{}/json", self.gateway_id))?;
        gateway::check_container(ws, &self.network_id, &self.uplink_id, &gateway)
            .map_err(refuse)?;
        let network = self.host.json(&format!("/networks/{}", self.network_id))?;
        let members: Vec<&str> = std::iter::once(self.gateway_id.as_str())
            .chain(others.iter().copied())
            .collect();
        check_network(ws, &network, &members).map_err(refuse)?;
        Ok(network)
    }

    /// Checks what the engine made of the request `asked`, the workspace's container `id`, before
    /// and after its start (behaviour 35).
    pub(super) fn check(&self, id: &str, asked: &Value, started: bool) -> Result<(), UpError> {
        let inspect = self.host.json(&format!("/containers/{id}/json"))?;
        egress::check_container(&self.private.workspace, &self.network_id, &inspect)
            .map_err(refuse)?;
        check_rights(&inspect, self.private.agent)?;
        self.private.inner.check_made(asked, &inspect)?;
        // An image that was built is named by its id, which the engine then repeats.
        let built = asked["Image"]
            .as_str()
            .is_some_and(|i| i.starts_with("sha256:"));
        if built && inspect["Image"] != asked["Image"] {
            return Err(refuse(
                "the engine started another image than the one built",
            ));
        }
        let own = [id];
        self.check_gateway(if started { &own } else { &[] })?;
        Ok(())
    }

    /// Fetches the pinned image a project names, or uses the one the engine has (behaviour 36a);
    /// answers its reference by digest.
    pub(super) fn fetch(&self, reference: &str) -> Result<String, UpError> {
        let r = project_image(reference)?;
        let (name, port) = registry(&r);
        let full = r.full();
        if self.private.lists(&name, port) {
            self.host.pull(&full, &StopFlag::default(), |_| {})?;
        } else if image_of(self.host, &full)?.is_none() {
            return Err(refuse(format!("image {full}: {}", missing(&name, port))));
        }
        Ok(full)
    }

    /// The gateway's proxy variables, in place of whatever `vars` says about a proxy.
    pub(super) fn proxied(&self, vars: Vec<String>) -> Vec<String> {
        let own = self.container["Env"].as_array().into_iter().flatten();
        vars.into_iter()
            .filter(|v| {
                let name = v.split('=').next().unwrap_or_default().to_ascii_uppercase();
                ![
                    "HTTP_PROXY",
                    "HTTPS_PROXY",
                    "ALL_PROXY",
                    "NO_PROXY",
                    "FTP_PROXY",
                ]
                .contains(&name.as_str())
            })
            .chain(own.filter_map(Value::as_str).map(str::to_owned))
            .collect()
    }

    /// Puts the container's request on the private network: no published port, no other network,
    /// the gateway as its proxy and an empty folder for the secrets (behaviours 6, 22, 39).
    pub(super) fn join(&self, body: &mut Value) {
        let env = body["Env"].as_array().into_iter().flatten();
        let env = env.filter_map(Value::as_str).map(str::to_owned).collect();
        body["Env"] = json!(self.proxied(env));
        body["Labels"][egress::LABEL] = json!(self.private.workspace);
        body["Labels"][SERVER_LABEL] = json!(self.private.inner.server);
        body["NetworkingConfig"] = self.container["NetworkingConfig"].clone();
        let host = &mut body["HostConfig"];
        host["NetworkMode"] = self.container["HostConfig"]["NetworkMode"].clone();
        host["PortBindings"] = json!({});
        host["ExtraHosts"] = json!([]);
        for (field, own) in NAMESPACES {
            host[field] = json!(own);
        }
        host["Tmpfs"] = SecretFiles::tmpfs();
        self.private.inner.apply(body, self.user);
    }

    /// What follows the container's start before any program of the project: its limits hold, the
    /// secrets, its home, the backend's version and a file it writes (`SPEC-0386` behaviours 53-57).
    pub(super) fn settle(&self, plan: &Plan, id: &str) -> Result<(), UpError> {
        let inner = &self.private.inner;
        inner.check_limits(self.host, id)?;
        self.write_secrets(id)?;
        inner.prepare(self.host, id, self.user)?;
        inner.probe(self.host, plan, id, self.user)
    }

    /// How a lifecycle command runs: as the workspace's user, whatever the project names, in its
    /// home and behind the gateway.
    pub(super) fn options(&self, plan: &Plan, env: Vec<String>) -> ExecOptions {
        ExecOptions {
            workdir: Some(plan.workspace_folder.clone()),
            env: at_home(self.proxied(env)),
            user: Some(format!("{}:{}", self.user.0, self.user.1)),
        }
    }

    /// The time a start has left.
    pub(super) fn time_left(&self) -> Duration {
        self.private.time.saturating_sub(self.since.elapsed())
    }

    /// Writes the secrets into container `id` for the workspace's group (behaviour 38).
    fn write_secrets(&self, id: &str) -> Result<(), UpError> {
        let writer = SecretWriter {
            host: self.host.clone(),
            container: id.to_owned(),
            gid: self.user.1,
        };
        writer.write(&self.private.secrets)?;
        match &self.private.fresh.0 {
            Some(write) => write(writer).map_err(refuse),
            None => Ok(()),
        }
    }

    /// What the start's result says (behaviour 40).
    pub(super) fn report(&self) -> PrivateNetwork {
        let name = self.container["HostConfig"]["NetworkMode"].as_str();
        PrivateNetwork {
            network: name.unwrap_or_default().to_owned(),
            gateway: self.gateway_id.clone(),
            egress_entries: self.private.egress.len(),
        }
    }

    /// Takes a failed start back. A container whose lifecycle command failed is stopped, which
    /// ends its secrets, and stays for inspection; anything else goes (behaviour 32).
    pub(super) fn abandon(&self, why: UpError) -> UpError {
        let keep = match &why {
            UpError::Step { container, .. } => {
                let stopped = self.host.act(container, ContainerAction::Stop);
                stopped.is_ok().then(|| container.clone())
            }
            _ => None,
        };
        take_back(self.host, self.private, keep.as_deref(), why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0387 AK-14 (the workspace's rights): nothing beyond the fixed set passes, in any
    /// spelling, and neither does an answer that leaves something out.
    #[test]
    fn a_container_with_more_than_the_fixed_rights_is_refused() {
        let good = json!({"HostConfig": {
            "Privileged": false, "CapDrop": ["ALL"], "CapAdd": ["CAP_CHOWN", "kill"],
            "SecurityOpt": ["no-new-privileges:true"], "Devices": [], "DeviceRequests": null,
            "PidMode": "", "UTSMode": "", "UsernsMode": "", "IpcMode": "private",
            "CgroupnsMode": "private"
        }});
        assert!(check_rights(&good, false).is_ok());
        for (field, value) in [
            ("Privileged", json!(true)),
            ("CapDrop", json!([])),
            ("CapAdd", json!(["CHOWN", "NET_RAW"])),
            ("CapAdd", json!(["cap_net_admin"])),
            ("CapAdd", json!(["ALL"])),
            ("CapAdd", json!(["SYS_PTRACE"])),
            ("CapAdd", json!(["MKNOD"])),
            ("CapAdd", json!([7])),
            ("SecurityOpt", json!([])),
            (
                "SecurityOpt",
                json!(["no-new-privileges:true", "seccomp=unconfined"]),
            ),
            ("Devices", json!([{"PathOnHost": "/dev/kvm"}])),
            ("DeviceRequests", json!([{"Driver": "nvidia"}])),
            ("DeviceCgroupRules", json!(["c 1:3 mr"])),
            ("Binds", json!(["/:/host"])),
            ("VolumesFrom", json!(["other"])),
            ("PidMode", json!("host")),
            ("PidMode", json!("container:aa")),
            ("UTSMode", json!("host")),
            ("UsernsMode", json!("host")),
            ("IpcMode", json!("host")),
            ("CgroupnsMode", json!("host")),
        ] {
            let mut bad = good.clone();
            bad["HostConfig"][field] = value.clone();
            assert!(check_rights(&bad, false).is_err(), "{field} = {value}");
        }
        for field in ["Privileged", "CapDrop", "CapAdd", "SecurityOpt", "PidMode"] {
            let mut bad = good.clone();
            bad["HostConfig"].as_object_mut().unwrap().remove(field);
            assert!(check_rights(&bad, false).is_err(), "{field} missing");
        }
        assert!(check_rights(&json!({}), false).is_err());
    }

    /// SPEC-0386 AK-35 (behaviour 67d): an agent has no capability, not even a workspace's, and an image it cannot write.
    #[test]
    fn an_agents_container_with_any_right_is_refused() {
        let good = json!({"HostConfig": {
            "Privileged": false, "CapDrop": ["ALL"], "CapAdd": null, "ReadonlyRootfs": true,
            "SecurityOpt": ["no-new-privileges:true"], "PidMode": "", "UTSMode": "",
            "UsernsMode": "", "IpcMode": "private", "CgroupnsMode": "private"
        }});
        assert!(check_rights(&good, true).is_ok());
        for (field, value) in [
            ("CapAdd", json!(["CHOWN"])),
            ("CapAdd", json!("CHOWN")),
            ("ReadonlyRootfs", json!(false)),
            ("ReadonlyRootfs", json!(null)),
            ("Privileged", json!(true)),
        ] {
            let mut bad = good.clone();
            bad["HostConfig"][field] = value.clone();
            assert!(check_rights(&bad, true).is_err(), "{field} = {value}");
        }
        let mut silent = good.clone();
        silent["HostConfig"]
            .as_object_mut()
            .unwrap()
            .remove("CapAdd");
        assert!(check_rights(&silent, true).is_err(), "nothing said");
        assert!(
            check_rights(&good, false).is_err(),
            "null counts for an agent only"
        );
    }

    /// SPEC-0387 AK-19: the host the engine asks for an image, also where a name only looks like a
    /// part of Docker Hub's.
    #[test]
    fn the_registry_is_the_one_the_engine_asks() {
        for (image, host, port) in [
            ("alpine", "registry-1.docker.io", 443),
            ("docker.io/library/alpine", "registry-1.docker.io", 443),
            ("acme/ide", "registry-1.docker.io", 443),
            ("ghcr.io/acme/ide:1", "ghcr.io", 443),
            ("localhost:5000/ide", "localhost", 5000),
            ("localhost/ide", "localhost", 443),
            ("INTERNAL/ide", "INTERNAL", 443),
        ] {
            let r = ImageRef::parse(image).unwrap();
            assert_eq!(registry(&r), (host.to_owned(), port), "{image}");
        }
        let (hex, short) = ("a".repeat(64), "a".repeat(40));
        assert!(pinned(&format!("quay.io/a/b:1@sha256:{hex}")).is_ok());
        for bad in [
            "quay.io/a/b:1".to_owned(),
            format!("a@sha256:{short}"),
            format!("a@md5:{hex}"),
        ] {
            assert!(pinned(&bad).is_err(), "{bad}");
        }
    }
}
