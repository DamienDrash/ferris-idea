//! Starting and stopping a workspace on a Docker engine (`SPEC-0371` behaviours 18–22): always a
//! new container, the image pulled again, gVisor when the engine offers it, then the lifecycle
//! commands in order.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use super::context::{ContextError, build_context, query_value};
use super::install::{Https, Transport, feature_context, fetch};
use super::{LABEL_CONFIG, LABEL_FOLDER, Plan, Refusal, Run, Source, create_body};
use crate::stream::read_lines;
use crate::{DockerError, DockerHost, ExecOptions, StopFlag};

/// The gVisor runtime (behaviour 18).
pub const GVISOR: &str = "runsc";

/// Longest a lifecycle command may run.
pub const STEP_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Output kept from a failing lifecycle command (behaviour 20).
pub const OUTPUT_TAIL: usize = 64 * 1024;

/// Which isolation a start asks for (behaviour 18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Isolation {
    /// gVisor when the engine offers it, else the engine's default runtime.
    #[default]
    Prefer,
    /// gVisor or no start.
    Gvisor,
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
    /// Runtime the build ran in, the engine's default; `None` for a start from an image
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
    /// The engine's build failed; its message and the last of its output (behaviour 32).
    #[error("the image build failed: {message}")]
    Build {
        /// The engine's error.
        message: String,
        /// The last [`OUTPUT_TAIL`] bytes of the build output.
        output: String,
    },
    /// A feature could not be fetched, checked or built (behaviours 37–43).
    #[error("a feature cannot be installed: {0}")]
    Feature(String),
    /// A container of the workspace's name belongs to something else.
    #[error("container {0} exists but is not this workspace's; remove or rename it")]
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
    Ok(true)
}

/// Starts the workspace of `plan` fresh (behaviours 18–21), fetching features over HTTPS.
pub fn up(host: &DockerHost, plan: &Plan, isolation: Isolation) -> Result<Started, UpError> {
    up_with(host, plan, isolation, &Https)
}

/// [`up`] with the transport that fetches features (behaviour 38).
pub fn up_with(
    host: &DockerHost,
    plan: &Plan,
    isolation: Isolation,
    transport: &dyn Transport,
) -> Result<Started, UpError> {
    if !plan.can_start() {
        return Err(UpError::Refused(plan.refused.clone()));
    }
    let Some(source) = &plan.source else {
        return Err(UpError::Refused(plan.refused.clone()));
    };
    let info = host.json("/info")?;
    let gvisor = info.pointer(&format!("/Runtimes/{GVISOR}")).is_some();
    if isolation == Isolation::Gvisor && !gvisor {
        return Err(UpError::NoGvisor);
    }
    let default = info
        .get("DefaultRuntime")
        .and_then(Value::as_str)
        .unwrap_or("runc")
        .to_owned();
    let builds = matches!(source, Source::Build { .. }) || !plan.features.is_empty();
    if builds && isolation == Isolation::Gvisor && default != GVISOR {
        return Err(UpError::BuildOutsideGvisor(default));
    }
    let build_runtime = builds.then(|| default.clone());
    let runtime = if gvisor { GVISOR.to_owned() } else { default };
    let name = container_name(plan);
    remove_old(host, plan, &name)?;
    let image = match source {
        Source::Image(image) => {
            host.pull(image, &StopFlag::default(), |_| {})?;
            image.clone()
        }
        Source::Build {
            dockerfile,
            context,
            args,
            target,
        } => build(host, plan, dockerfile, context, args, target.as_deref())?,
    };
    let mut features = Vec::new();
    let image = if plan.features.is_empty() {
        image
    } else {
        install(host, plan, &image, transport, &mut features)?
    };
    let body = create_body(plan, &image, gvisor.then_some(GVISOR));
    let created = host.call_json("POST", &format!("/containers/create?name={name}"), &body)?;
    let id = created
        .get("Id")
        .and_then(Value::as_str)
        .ok_or_else(|| DockerError::Parse("no container id".into()))?
        .to_owned();
    host.call("POST", &format!("/containers/{id}/start"))?;
    let options = ExecOptions {
        workdir: Some(plan.workspace_folder.clone()),
        env: plan
            .remote_env
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect(),
        user: plan.remote_user.clone(),
    };
    let mut steps = Vec::new();
    for step in &plan.steps {
        let command = match &step.run {
            Run::Shell(s) => vec!["/bin/sh".to_owned(), "-c".to_owned(), s.clone()],
            Run::Exec(v) => v.clone(),
        };
        let out = host.exec(&id, &command, &options, STEP_TIMEOUT)?;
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
    Ok(Started {
        container: id,
        name,
        runtime,
        build_runtime,
        ports,
        loosened: plan.loosened.clone(),
        steps,
        features,
    })
}

/// The last [`OUTPUT_TAIL`] bytes of `s`, cut at a character boundary.
fn tail(s: &str) -> String {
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
