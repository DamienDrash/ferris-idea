//! Starting and stopping a workspace on a Docker engine (`SPEC-0371` behaviours 18–22): always a
//! new container, the image pulled again, gVisor when the engine offers it, then the lifecycle
//! commands in order. A web IDE workspace starts on its private network (`SPEC-0387` behaviours
//! 31–40, [`super::private`]); a local dev container on the engine's `bridge`, isolated by nothing.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use super::builder::Build;
use super::context::{ContextError, build_context, query_value};
use super::install::{Https, Transport, feature_context, fetch};
use super::private::{self, Network, PrivateNetwork, Ready};
use super::{LABEL_CONFIG, LABEL_FOLDER, Plan, Refusal, Run, Source, create_body};
use crate::stream::read_lines;
use crate::{DockerError, DockerHost, ExecOptions, StopFlag};

/// The gVisor runtime (behaviour 18).
pub const GVISOR: &str = "runsc";

/// Longest a lifecycle command may run.
pub const STEP_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Output kept from a failing lifecycle command (behaviour 20).
pub const OUTPUT_TAIL: usize = 64 * 1024;

/// What a start says about the users a project names.
const OTHER_USER: &str = "containerUser and remoteUser are not followed: everything in the \
     workspace runs as the server's user, so its files stay the server's";

/// Which isolation a start asks for (behaviour 18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Isolation {
    /// gVisor when the engine offers it, else the engine's default runtime.
    #[default]
    Prefer,
    /// gVisor or no start.
    Gvisor,
    /// The engine's default runtime, also when gVisor is offered: `workspaces.isolation =
    /// "container"`, a loosening only the operator chooses (`SPEC-0386` behaviour 8).
    Container,
}

/// What a start does now, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// It makes the private network and its gateway.
    Network,
    /// It fetches or builds the image.
    Image,
    /// It makes, starts and checks the container.
    Container,
    /// The lifecycle commands run.
    Commands,
}

impl Progress {
    /// Its name in `container.status` (`SPEC-0386` behaviour 52).
    pub fn name(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::Image => "image",
            Self::Container => "container",
            Self::Commands => "commands",
        }
    }
}

/// A lifecycle command that ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StepRun {
    /// Property it comes from.
    pub stage: &'static str,
    /// Name inside an object form.
    pub name: Option<String>,
    /// Exit code (`None` when it was cut off).
    pub exit_code: Option<i64>,
    /// The last [`OUTPUT_TAIL`] bytes of its output.
    pub output: String,
}

/// A started workspace (behaviour 21).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Started {
    /// Container id.
    pub container: String,
    /// Container name.
    pub name: String,
    /// Runtime used.
    pub runtime: String,
    /// Runtime the build ran in: the engine's default, for a web IDE workspace its own; `None` for a start from an image
    /// (`SPEC-0371` v8 behaviour 49).
    pub build_runtime: Option<String>,
    /// Published ports as `127.0.0.1:<host port> → <container port>`.
    pub ports: Vec<String>,
    /// Loosened hardening (behaviour 28).
    pub loosened: Vec<String>,
    /// Lifecycle commands that ran, in order.
    pub steps: Vec<StepRun>,
    /// What installing the features did (behaviours 38–41); never a token.
    pub features: Vec<String>,
    /// What of the configuration was not followed (`SPEC-0386` behaviour 57).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Whether the engine's answers showed the workspace on its private network behind its egress
    /// gateway (`SPEC-0387` behaviour 40); always false for a local dev container.
    pub network_isolated: bool,
    /// That network and gateway.
    pub private_network: Option<PrivateNetwork>,
}

/// Why a start did not finish.
#[derive(Debug, thiserror::Error)]
pub enum UpError {
    /// The plan refuses properties (behaviour 15).
    #[error("the dev container cannot start: {}", list(.0))]
    Refused(Vec<Refusal>),
    /// gVisor was asked for and the engine lacks it.
    #[error("gVisor (runsc) was asked for, but this engine does not offer it")]
    NoGvisor,
    /// gVisor was asked for, but the build would run in the engine's default runtime, named here
    /// (`SPEC-0371` v8 behaviour 50).
    #[error(
        "gVisor (runsc) was asked for, but this start builds an image and the engine builds in its default runtime {0}; make runsc the engine's default runtime or start with isolation prefer"
    )]
    BuildOutsideGvisor(String),
    /// The build context cannot be made (behaviours 29–31).
    #[error(transparent)]
    Context(#[from] ContextError),
    /// The build failed; the reason and the last of its output (behaviour 32), which is the project's
    /// own text: shown as text, never followed.
    #[error("the image build failed: {message}")]
    Build {
        /// The engine's error, or why a contained build has no result.
        message: String,
        /// The last [`OUTPUT_TAIL`] bytes of the build output.
        output: String,
    },
    /// A feature could not be fetched, checked or built (behaviours 37–43).
    #[error("a feature cannot be installed: {0}")]
    Feature(String),
    /// A web IDE workspace's network, gateway, images or secrets are not as planned, so nothing
    /// of it runs (`SPEC-0387` behaviour 31).
    #[error("the workspace cannot start: {0}")]
    Network(String),
    /// Under the network lock the engine's own build is not contained, so without a builder of the
    /// operator's only a pinned image starts (`SPEC-0387` behaviours 36, 36b).
    #[error("{0}")]
    NoBuildUnderIsolation(String),
    /// A container or network of the workspace's name belongs to something else.
    #[error("{0} exists but is not this workspace's; remove or rename it")]
    Foreign(String),
    /// The engine refused or could not be reached.
    #[error(transparent)]
    Docker(#[from] DockerError),
    /// A lifecycle command failed; the container stays for inspection (behaviour 20).
    #[error("{} failed with exit code {:?}", .step.stage, .step.exit_code)]
    Step {
        /// The failing command.
        step: StepRun,
        /// Container id.
        container: String,
    },
}

fn list(refused: &[Refusal]) -> String {
    let parts: Vec<String> = refused
        .iter()
        .map(|r| format!("{} ({})", r.property, r.reason))
        .collect();
    parts.join("; ")
}

/// Name of the workspace's container: `ferris-idea-ws-` and the FNV-1a hash of project folder and
/// file, so the same workspace always finds its container (behaviour 19).
pub fn container_name(plan: &Plan) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let key = format!("{}\0{}", plan.project.display(), plan.config.display());
    for b in key.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("ferris-idea-ws-{h:016x}")
}

/// Removes the workspace's container if there is one; `Foreign` when the name belongs to another.
fn remove_old(host: &DockerHost, plan: &Plan, name: &str) -> Result<bool, UpError> {
    let inspect = match host.json(&format!("/containers/{name}/json")) {
        Ok(v) => v,
        Err(DockerError::Http(404, _)) => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let label = |k: &str| inspect.pointer(&format!("/Config/Labels/{k}")).cloned();
    let mine = label(LABEL_FOLDER) == Some(Value::from(plan.project.display().to_string()))
        && label(LABEL_CONFIG) == Some(Value::from(plan.config.display().to_string()));
    if !mine {
        return Err(UpError::Foreign(name.to_owned()));
    }
    host.call("DELETE", &format!("/containers/{name}?force=1&v=1"))?;
    // The network and gateway it was started with go too, whatever its workspace is called now.
    if let Some(workspace) = private::workspace_of(&inspect) {
        private::close(host, &workspace, None)?;
    }
    Ok(true)
}

/// Starts the workspace of `plan` fresh (behaviours 18–21), fetching features over HTTPS.
pub fn up(
    host: &DockerHost,
    plan: &Plan,
    isolation: Isolation,
    network: &Network,
) -> Result<Started, UpError> {
    up_with(host, plan, isolation, network, &Https)
}

/// [`up`] that says what it does now.
pub fn up_told(
    host: &DockerHost,
    plan: &Plan,
    isolation: Isolation,
    network: &Network,
    told: &dyn Fn(Progress),
) -> Result<Started, UpError> {
    up_all(host, plan, isolation, network, (&Https, told))
}

/// [`up`] with the transport that fetches features (behaviour 38).
pub fn up_with(
    host: &DockerHost,
    plan: &Plan,
    isolation: Isolation,
    network: &Network,
    transport: &dyn Transport,
) -> Result<Started, UpError> {
    up_all(host, plan, isolation, network, (transport, &|_| {}))
}

fn up_all(
    host: &DockerHost,
    plan: &Plan,
    isolation: Isolation,
    network: &Network,
    (transport, told): (&dyn Transport, &dyn Fn(Progress)),
) -> Result<Started, UpError> {
    if !plan.can_start() {
        return Err(UpError::Refused(plan.refused.clone()));
    }
    let Some(source) = &plan.source else {
        return Err(UpError::Refused(plan.refused.clone()));
    };
    if let Network::Private(p) = network {
        p.check_plan(plan)?;
    }
    let info = host.json("/info")?;
    let gvisor = info.pointer(&format!("/Runtimes/{GVISOR}")).is_some();
    if matches!(network, Network::Private(_)) {
        private::check_isolation(&info, isolation, gvisor)?;
    }
    if isolation == Isolation::Gvisor && !gvisor {
        return Err(UpError::NoGvisor);
    }
    let default = info
        .get("DefaultRuntime")
        .and_then(Value::as_str)
        .unwrap_or("runc")
        .to_owned();
    let builds = matches!(source, Source::Build { .. }) || !plan.features.is_empty();
    // The builder of a web IDE workspace runs in the workspace's runtime, not in the engine's default.
    let own_builder = matches!(network, Network::Private(_));
    if builds && !own_builder && isolation == Isolation::Gvisor && default != GVISOR {
        return Err(UpError::BuildOutsideGvisor(default));
    }
    // A web IDE workspace names its runtime, so that the engine's inspection must repeat it; a local
    // dev container without gVisor leaves the choice to the engine.
    let asked = match isolation {
        Isolation::Container => Some(default.clone()),
        _ => gvisor.then(|| GVISOR.to_owned()),
    };
    let build_runtime = builds.then(|| match &asked {
        Some(r) if own_builder => r.clone(),
        _ => default.clone(),
    });
    let runtime = asked.clone().unwrap_or(default);
    let name = container_name(plan);
    remove_old(host, plan, &name)?;
    let mut notes = Vec::new();
    let mut user_notes = Vec::new();
    let mut started = |ready: Option<&Ready>| {
        told(Progress::Image);
        let image = image(host, plan, source, transport, (ready, &runtime), &mut notes)?;
        told(Progress::Container);
        start(host, plan, &image, (asked.as_deref(), told), ready)
    };
    let ((container, steps, ports), private_network) = match network {
        Network::Open => (started(None)?, None),
        Network::Private(p) => {
            if plan.container_user.is_some() || plan.remote_user.is_some() {
                user_notes.push(OTHER_USER.to_owned());
            }
            told(Progress::Network);
            let ready = private::open(host, p, &info)?;
            let done = started(Some(&ready));
            (done.map_err(|e| ready.abandon(e))?, Some(ready.report()))
        }
    };
    Ok(Started {
        container,
        name,
        runtime,
        build_runtime,
        ports,
        loosened: plan.loosened.clone(),
        steps,
        features: notes,
        notes: user_notes,
        network_isolated: private_network.is_some(),
        private_network,
    })
}

/// The image the container starts from: pulled again or built, with the features installed.
fn image(
    host: &DockerHost,
    plan: &Plan,
    source: &Source,
    transport: &dyn Transport,
    (ready, runtime): (Option<&Ready>, &str),
    notes: &mut Vec<String>,
) -> Result<String, UpError> {
    // `check_plan` refused it already; here too, so no change of order opens such a build.
    if ready.is_some() && !plan.features.is_empty() {
        return Err(private::no_build("features"));
    }
    let image = match (source, ready) {
        // A web IDE workspace runs only from a pinned image; its registry must be allowlisted.
        (Source::Image(image), Some(r)) => {
            return r.fetch(image);
        }
        (Source::Image(image), None) => {
            host.pull(image, &StopFlag::default(), |_| {})?;
            image.clone()
        }
        (
            Source::Build {
                dockerfile,
                context,
                args,
                target,
            },
            ready,
        ) => {
            let target = target.as_deref();
            let Some(r) = ready else {
                let tag = build(host, plan, dockerfile, context, args, target)?;
                return with_features(host, plan, tag, transport, notes);
            };
            let build = Build {
                dockerfile,
                context,
                args,
                target,
            };
            return r.build(&build, runtime);
        }
    };
    with_features(host, plan, image, transport, notes)
}

/// `image`, or the image built from it with the features.
fn with_features(
    host: &DockerHost,
    plan: &Plan,
    image: String,
    transport: &dyn Transport,
    notes: &mut Vec<String>,
) -> Result<String, UpError> {
    if plan.features.is_empty() {
        Ok(image)
    } else {
        install(host, plan, &image, transport, notes)
    }
}

/// Container id, what the lifecycle commands did, and the published ports.
type Running = (String, Vec<StepRun>, Vec<String>);

/// Creates and starts the container and runs the lifecycle commands (behaviours 16–21). On a
/// private network it runs only after the engine showed it there alone with its gateway.
fn start(
    host: &DockerHost,
    plan: &Plan,
    image: &str,
    (runtime, told): (Option<&str>, &dyn Fn(Progress)),
    ready: Option<&Ready>,
) -> Result<Running, UpError> {
    let name = container_name(plan);
    let mut body = create_body(plan, image, runtime);
    if let Some(r) = ready {
        r.join(&mut body);
    }
    let created = host.call_json("POST", &format!("/containers/create?name={name}"), &body)?;
    let id = created
        .get("Id")
        .and_then(Value::as_str)
        .ok_or_else(|| DockerError::Parse("no container id".into()))?
        .to_owned();
    if let Some(r) = ready {
        r.check(&id, &body, false)?;
    }
    host.call("POST", &format!("/containers/{id}/start"))?;
    if let Some(r) = ready {
        r.check(&id, &body, true)?;
        r.settle(plan, &id)?;
    }
    let env = plan.remote_env.iter().map(|(k, v)| format!("{k}={v}"));
    let env: Vec<String> = env.collect();
    let options = match ready {
        Some(r) => r.options(plan, env),
        None => ExecOptions {
            workdir: Some(plan.workspace_folder.clone()),
            env,
            user: plan.remote_user.clone(),
        },
    };
    let mut steps = Vec::new();
    if !plan.steps.is_empty() {
        told(Progress::Commands);
    }
    for step in &plan.steps {
        let command = match &step.run {
            Run::Shell(s) => vec!["/bin/sh".to_owned(), "-c".to_owned(), s.clone()],
            Run::Exec(v) => v.clone(),
        };
        let time = ready.map_or(STEP_TIMEOUT, Ready::time_left);
        let out = host.exec(&id, &command, &options, time)?;
        let run = StepRun {
            stage: step.stage,
            name: step.name.clone(),
            exit_code: out.exit_code,
            output: tail(&out.output),
        };
        if run.exit_code != Some(0) {
            return Err(UpError::Step {
                step: run,
                container: id,
            });
        }
        steps.push(run);
    }
    let inspect = host.json(&format!("/containers/{id}/json"))?;
    let mut ports = Vec::new();
    for (key, list) in inspect
        .pointer("/NetworkSettings/Ports")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        for b in list.as_array().into_iter().flatten() {
            let ip = b.get("HostIp").and_then(Value::as_str).unwrap_or("");
            let port = b.get("HostPort").and_then(Value::as_str).unwrap_or("");
            let container = key.trim_end_matches("/tcp");
            ports.push(format!("{ip}:{port} → {container}"));
        }
    }
    Ok((id, steps, ports))
}

/// The last [`OUTPUT_TAIL`] bytes of `s`, cut at a character boundary.
pub(super) fn tail(s: &str) -> String {
    let start = s.len().saturating_sub(OUTPUT_TAIL);
    let start = (start..s.len())
        .find(|&i| s.is_char_boundary(i))
        .unwrap_or(s.len());
    s[start..].to_owned()
}

/// Builds the image of a `build` plan with the base image pulled again, tagged with the
/// workspace's name (behaviours 19, 29–32); returns the tag.
fn build(
    host: &DockerHost,
    plan: &Plan,
    dockerfile: &std::path::Path,
    context: &std::path::Path,
    args: &std::collections::BTreeMap<String, String>,
    target: Option<&str>,
) -> Result<String, UpError> {
    let ctx = build_context(context, dockerfile)?;
    let tag = container_name(plan);
    let mut path = format!(
        "/build?dockerfile={}&t={tag}&pull=1&rm=1&forcerm=1",
        query_value(&ctx.dockerfile)
    );
    if let Some(t) = target {
        path.push_str(&format!("&target={}", query_value(t)));
    }
    if !args.is_empty() {
        let json = serde_json::to_string(args).unwrap_or_default();
        path.push_str(&format!("&buildargs={}", query_value(&json)));
    }
    send_build(host, &path, &ctx.tar)?;
    Ok(tag)
}

/// Fetches and checks every feature, then builds them on top of `base` under the workspace's
/// name (behaviours 37–43); returns the tag.
fn install(
    host: &DockerHost,
    plan: &Plan,
    base: &str,
    transport: &dyn Transport,
    notes: &mut Vec<String>,
) -> Result<String, UpError> {
    let mut fetched = Vec::new();
    for f in &plan.features {
        let got = fetch(transport, f, &mut |line| notes.push(line));
        fetched.push(got.map_err(|e| UpError::Feature(format!("{}: {e}", f.reference)))?);
    }
    let image = host.json(&format!("/images/{base}/json"))?;
    let user = image.pointer("/Config/User").and_then(Value::as_str);
    let user = user.unwrap_or_default().to_owned();
    let fallback = if user.is_empty() { "root" } else { &user };
    let container = plan.container_user.as_deref().unwrap_or(fallback);
    let remote = plan.remote_user.as_deref().unwrap_or(container);
    let tar =
        feature_context(base, &user, &fetched, remote, container).map_err(UpError::Feature)?;
    let tag = container_name(plan);
    let path = format!("/build?dockerfile=Dockerfile&t={tag}&pull=0&rm=1&forcerm=1");
    send_build(host, &path, &tar)?;
    notes.push(format!("{} feature(s) installed", fetched.len()));
    Ok(tag)
}

/// Sends a build and reads its output; the engine's error with the output's tail (behaviour 32).
fn send_build(host: &DockerHost, path: &str, tar: &[u8]) -> Result<(), UpError> {
    let stream = host.open_stream_with("POST", path, Some(("application/x-tar", tar)))?;
    let mut output = String::new();
    let mut failure = None;
    read_lines(stream, &StopFlag::default(), |line| {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if let Some(e) = v
            .pointer("/errorDetail/message")
            .or_else(|| v.get("error"))
            .and_then(Value::as_str)
        {
            failure = Some(e.to_owned());
        }
        if let Some(text) = v.get("stream").and_then(Value::as_str) {
            output.push_str(text);
            if output.len() > 2 * OUTPUT_TAIL {
                output = tail(&output);
            }
        }
    })
    .map_err(|e| DockerError::Connect(host.to_string(), e.to_string()))?;
    match failure {
        Some(message) => Err(UpError::Build {
            message,
            output: tail(&output),
        }),
        None => Ok(()),
    }
}

/// Removes the workspace's container (behaviour 22); `false` when there was none.
pub fn down(host: &DockerHost, plan: &Plan) -> Result<bool, UpError> {
    remove_old(host, plan, &container_name(plan))
}
