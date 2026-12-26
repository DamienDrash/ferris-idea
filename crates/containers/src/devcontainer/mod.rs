//! Workspaces from `devcontainer.json` (`SPEC-0371`): finding the file, reading the subset Ferris
//! IDEA supports into a [`Plan`] with every refusal named, and the hardened Engine API request that
//! starts it. Nothing here contacts an engine.

pub mod agent;
pub mod agent_run;
pub mod builder;
mod built_image;
pub mod context;
mod features;
pub mod guard;
pub mod install;
pub mod jsonc;
pub mod private;
pub mod session;
mod switches;
pub mod up;
pub mod usage;

pub use features::{FEATURES_FILE, Feature, check_registry, read_registries, write_registries};
pub use switches::{HARDENING_FILE, Switches, read_switches, write_switches};

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use ferris_idea_core::beneath::read_regular;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::images::ImageRef;

/// Writes `value` to the person's settings file `file`: readable by them only, replaced in one step
/// so a reader never sees half a file (behaviours 26 and 35, v7).
pub(crate) fn write_private(file: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())? + "\n";
    let tmp = file.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let written = ferris_idea_core::private_fs::open(&tmp, &mut options).and_then(|mut f| {
        std::io::Write::write_all(&mut f, text.as_bytes())?;
        f.sync_all()
    });
    written
        .and_then(|()| std::fs::rename(&tmp, file))
        .map_err(|e| format!("{} cannot be written: {e}", file.display()))
}

/// Largest `devcontainer.json` read (behaviour 2).
pub const CONFIG_LIMIT: u64 = 1 << 20;

/// Capabilities a workspace container keeps after dropping all (behaviour 17).
pub const CAPABILITIES: [&str; 7] = [
    "CHOWN",
    "DAC_OVERRIDE",
    "FOWNER",
    "FSETID",
    "KILL",
    "SETGID",
    "SETUID",
];

/// Most processes in a workspace container (behaviour 17).
pub const PIDS_LIMIT: i64 = 4096;

/// Label with the resolved project folder (behaviour 16).
pub const LABEL_FOLDER: &str = "dev.ferris-idea.workspace.folder";
/// Label with the resolved `devcontainer.json` (behaviour 16).
pub const LABEL_CONFIG: &str = "dev.ferris-idea.workspace.config";

/// Keeps the container alive until it is stopped (behaviour 14, `overrideCommand`).
const KEEP_ALIVE: &str = "trap 'exit 0' TERM; while sleep 3600 & wait $!; do :; done";

/// Properties that only concern another editor or a service provider (behaviour 4).
const IGNORED: [&str; 11] = [
    "$schema",
    "customizations",
    "portsAttributes",
    "otherPortsAttributes",
    "hostRequirements",
    "shutdownAction",
    "waitFor",
    "userEnvProbe",
    "updateRemoteUserUID",
    "secrets",
    "gpuRequirements",
];

/// Lifecycle properties in the order they run (behaviour 13).
const LIFECYCLE: [&str; 5] = [
    "onCreateCommand",
    "updateContentCommand",
    "postCreateCommand",
    "postStartCommand",
    "postAttachCommand",
];

/// The `devcontainer.json` files of `project`, in the order of behaviour 1.
pub fn find_configs(project: &Path) -> Vec<PathBuf> {
    let dir = project.join(".devcontainer");
    let mut found: Vec<PathBuf> = [
        dir.join("devcontainer.json"),
        project.join(".devcontainer.json"),
    ]
    .into_iter()
    .filter(|p| p.is_file())
    .collect();
    let mut subs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("devcontainer.json"))
        .filter(|p| p.is_file())
        .collect();
    subs.sort();
    found.extend(subs);
    found
}

/// Why a file gives no plan at all.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    /// The project folder or the file cannot be read.
    #[error("{0}: {1}")]
    Read(PathBuf, String),
    /// Larger than [`CONFIG_LIMIT`].
    #[error("{0} is larger than 1 MiB")]
    TooLarge(PathBuf),
    /// Not JSON with comments.
    #[error("{0}: {1}")]
    Syntax(PathBuf, jsonc::JsoncError),
    /// Valid JSON, but not an object.
    #[error("{0} does not hold an object")]
    NotObject(PathBuf),
}

/// Where the image comes from (behaviour 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Pulled by reference.
    Image(String),
    /// Built from a Dockerfile.
    Build {
        /// Resolved Dockerfile.
        dockerfile: PathBuf,
        /// Resolved build context.
        context: PathBuf,
        /// Build arguments.
        args: BTreeMap<String, String>,
        /// Build stage.
        target: Option<String>,
    },
}

/// Kind of a mount (behaviour 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MountKind {
    /// A folder inside the project.
    Bind,
    /// A named volume.
    Volume,
    /// Memory only.
    Tmpfs,
}

/// A mount of the container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mount {
    /// Kind.
    pub kind: MountKind,
    /// Resolved folder for a bind mount, volume name, `None` for tmpfs.
    pub source: Option<String>,
    /// Absolute path in the container.
    pub target: String,
    /// Read-only.
    pub readonly: bool,
}

/// A published port, always on `127.0.0.1` (behaviour 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Port {
    /// Port in the container.
    pub container: u16,
    /// Asked-for port on `127.0.0.1`; `None` lets the engine choose.
    pub host: Option<u16>,
}

/// How a lifecycle command runs (behaviour 13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Run {
    /// Through `/bin/sh -c`.
    Shell(String),
    /// Directly.
    Exec(Vec<String>),
}

/// One lifecycle command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    /// Property it comes from, e.g. `postCreateCommand`.
    pub stage: &'static str,
    /// Name inside an object form.
    pub name: Option<String>,
    /// What runs.
    pub run: Run,
}

/// A property that stops the start, with its reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    /// Property, e.g. `mounts[1]`.
    pub property: String,
    /// Why.
    pub reason: String,
}

/// What a start would do (behaviour 15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// Resolved project folder.
    pub project: PathBuf,
    /// Resolved file used.
    pub config: PathBuf,
    /// The SHA-256 in hex of the bytes this plan was read from; `None` for a project without a file. The
    /// file itself may say something else by the time somebody asks (`SPEC-0386` behaviour 73).
    #[serde(skip)]
    pub config_sha256: Option<String>,
    /// `name`.
    pub name: Option<String>,
    /// Image or build; `None` when refused.
    pub source: Option<Source>,
    /// Folder in the container where the project is.
    pub workspace_folder: String,
    /// Mounts, the workspace mount first.
    pub mounts: Vec<Mount>,
    /// `containerEnv`.
    pub container_env: BTreeMap<String, String>,
    /// `remoteEnv`.
    pub remote_env: BTreeMap<String, String>,
    /// `containerUser`.
    pub container_user: Option<String>,
    /// User of the lifecycle commands (`remoteUser`, else `containerUser`).
    pub remote_user: Option<String>,
    /// Published ports.
    pub ports: Vec<Port>,
    /// Lifecycle commands in order.
    pub steps: Vec<Step>,
    /// `init`.
    pub init: bool,
    /// `overrideCommand`.
    pub override_command: bool,
    /// Ignored properties (behaviour 4).
    pub ignored: Vec<String>,
    /// Unknown properties, ignored.
    pub unknown: Vec<String>,
    /// Refused properties; a plan with any cannot start.
    pub refused: Vec<Refusal>,
    /// The person's switches for this project (behaviour 25), off unless [`Plan::with_switches`].
    pub switches: Switches,
    /// Each loosened hardening with its switch and effect (behaviour 28).
    pub loosened: Vec<String>,
    /// Features in the file's order (behaviour 33).
    pub features: Vec<Feature>,
}

impl Plan {
    /// Whether nothing was refused.
    pub fn can_start(&self) -> bool {
        self.refused.is_empty() && self.source.is_some()
    }

    /// The plan with the person's switches for its project (behaviours 25 and 28).
    pub fn with_switches(mut self, switches: Switches) -> Self {
        self.loosened = switches.loosened();
        self.switches = switches;
        self
    }

    /// The plan checked against the person's allow list of feature registries (behaviour 35):
    /// each feature outside it is refused, and only those.
    pub fn with_registries(mut self, allowed: &[String]) -> Self {
        self.refused.retain(|r| r.reason != features::NOT_ALLOWED);
        for f in &self.features {
            if !f.allowed_by(allowed) {
                self.refused.push(Refusal {
                    property: format!("features.{}", f.reference),
                    reason: features::NOT_ALLOWED.to_owned(),
                });
            }
        }
        self
    }
}

/// Reads `config` of `project` into a plan (behaviours 2–15).
pub fn plan(project: &Path, config: &Path) -> Result<Plan, PlanError> {
    let read = |p: &Path, e: std::io::Error| PlanError::Read(p.to_owned(), e.to_string());
    let project = project.canonicalize().map_err(|e| read(project, e))?;
    let config = config.canonicalize().map_err(|e| read(config, e))?;
    let bytes = read_regular(&config, CONFIG_LIMIT).map_err(|e| match e.kind() {
        std::io::ErrorKind::FileTooLarge => PlanError::TooLarge(config.clone()),
        _ => read(&config, e),
    })?;
    let sha256 = session::hex_of(&bytes);
    let text = String::from_utf8(bytes)
        .map_err(|_| PlanError::Read(config.clone(), "is not UTF-8 text".into()))?;
    let value = jsonc::parse(&text).map_err(|e| PlanError::Syntax(config.clone(), e))?;
    let Value::Object(obj) = value else {
        return Err(PlanError::NotObject(config));
    };
    let mut plan = Reader::new(project, config).read(&obj);
    plan.config_sha256 = Some(sha256);
    Ok(plan)
}

/// The plan of a project that has no `devcontainer.json`: `image` and nothing else
/// (`workspaces.default_image`, `SPEC-0386` behaviour 49).
pub fn plan_of_image(project: &Path, image: &str) -> Result<Plan, PlanError> {
    let read = |e: std::io::Error| PlanError::Read(project.to_owned(), e.to_string());
    let project = project.canonicalize().map_err(read)?;
    let mut obj = Map::new();
    obj.insert("image".into(), image.into());
    let config = project.join(".devcontainer.json");
    Ok(Reader::new(project, config).read(&obj))
}

struct Reader {
    plan: Plan,
    base: PathBuf,
}

impl Reader {
    fn new(project: PathBuf, config: PathBuf) -> Self {
        let base = config.parent().unwrap_or(&project).to_owned();
        let basename = project
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            plan: Plan {
                workspace_folder: format!("/workspaces/{basename}"),
                project,
                config,
                config_sha256: None,
                name: None,
                source: None,
                mounts: Vec::new(),
                container_env: BTreeMap::new(),
                remote_env: BTreeMap::new(),
                container_user: None,
                remote_user: None,
                ports: Vec::new(),
                steps: Vec::new(),
                init: false,
                override_command: true,
                ignored: Vec::new(),
                unknown: Vec::new(),
                refused: Vec::new(),
                switches: Switches::default(),
                loosened: Vec::new(),
                features: Vec::new(),
            },
            base,
        }
    }

    fn features(&mut self, v: &Value) {
        let Some(all) = v.as_object() else {
            return self.refuse("features", "must be an object");
        };
        for (reference, options) in all {
            let property = format!("features.{reference}");
            let parsed = features::parse_reference(reference).map_err(|e| (String::new(), e));
            match parsed.and_then(|r| Ok((r, features::parse_options(options)?))) {
                Ok(((registry, repository, digest), options)) => self.plan.features.push(Feature {
                    reference: reference.clone(),
                    registry,
                    repository,
                    digest,
                    options,
                }),
                Err((option, reason)) => self.refuse(format!("{property}{option}"), reason),
            }
        }
        // Nothing is allowed until the person's list is applied (`Plan::with_registries`).
        for i in 0..self.plan.features.len() {
            let property = format!("features.{}", self.plan.features[i].reference);
            self.refuse(property, features::NOT_ALLOWED);
        }
    }

    fn refuse(&mut self, property: impl Into<String>, reason: impl Into<String>) {
        self.plan.refused.push(Refusal {
            property: property.into(),
            reason: reason.into(),
        });
    }

    fn read(mut self, obj: &Map<String, Value>) -> Plan {
        if let Some(f) = obj.get("workspaceFolder") {
            match f.as_str().and_then(|f| self.container_path(f)) {
                Some(f) => self.plan.workspace_folder = f,
                None => self.refuse(
                    "workspaceFolder",
                    "must be an absolute path in the container",
                ),
            }
        }
        for (key, v) in obj {
            match key.as_str() {
                "name" => self.plan.name = v.as_str().map(str::to_owned),
                "image" => self.image(v),
                "build" => self.build(v),
                "workspaceFolder" | "workspaceMount" => {}
                "mounts" => {
                    for (i, m) in v.as_array().into_iter().flatten().enumerate() {
                        if let Some(m) = self.mount(&format!("mounts[{i}]"), m) {
                            self.plan.mounts.push(m);
                        }
                    }
                }
                "containerEnv" | "remoteEnv" => self.env(key, v),
                "containerUser" => self.plan.container_user = v.as_str().map(str::to_owned),
                "remoteUser" => self.plan.remote_user = v.as_str().map(str::to_owned),
                "forwardPorts" | "appPort" => self.ports(key, v),
                "init" => self.plan.init = v.as_bool().unwrap_or(false),
                "overrideCommand" => self.plan.override_command = v.as_bool().unwrap_or(true),
                "features" => self.features(v),
                "dockerComposeFile" | "service" | "runServices" => {
                    self.refuse(key, "Compose-based dev containers are not supported yet");
                }
                "initializeCommand" => {
                    self.refuse(key, "runs on this machine, outside the container");
                }
                "privileged" if v != &Value::Bool(true) => {}
                "privileged" => self.refuse(key, "a privileged container can take over the host"),
                "capAdd" | "securityOpt" | "runArgs" if v.as_array().is_some_and(Vec::is_empty) => {
                }
                "capAdd" => self.refuse(key, "added capabilities loosen the fixed hardening"),
                "securityOpt" => self.refuse(key, "security options loosen the fixed hardening"),
                "runArgs" => self.refuse(key, "raw docker arguments could loosen the hardening"),
                k if LIFECYCLE.contains(&k) => {
                    let stage = LIFECYCLE.into_iter().find(|s| *s == k).unwrap_or_default();
                    self.lifecycle(stage, v);
                }
                k if IGNORED.contains(&k) => self.plan.ignored.push(k.to_owned()),
                k => self.plan.unknown.push(k.to_owned()),
            }
        }
        let workspace = match obj.get("workspaceMount") {
            None => Some(Mount {
                kind: MountKind::Bind,
                source: Some(self.plan.project.display().to_string()),
                target: self.plan.workspace_folder.clone(),
                readonly: false,
            }),
            Some(_) if !obj.contains_key("workspaceFolder") => {
                self.refuse("workspaceMount", "needs workspaceFolder");
                None
            }
            Some(m) => self
                .mount("workspaceMount", m)
                .filter(|m| m.kind == MountKind::Bind)
                .or_else(|| {
                    self.refuse("workspaceMount", "must bind a folder of the project");
                    None
                }),
        };
        if let Some(w) = workspace {
            self.plan.mounts.insert(0, w);
        }
        match (obj.contains_key("image"), obj.contains_key("build")) {
            (true, true) => self.refuse("image", "give either image or build, not both"),
            (false, false) if !obj.contains_key("dockerComposeFile") => {
                self.refuse("image", "neither image nor build.dockerfile is given");
            }
            _ => {}
        }
        // Behaviour 13: the stages run in their fixed order, whatever order the file has.
        self.plan
            .steps
            .sort_by_key(|s| LIFECYCLE.iter().position(|l| *l == s.stage));
        if self.plan.remote_user.is_none() {
            self.plan.remote_user.clone_from(&self.plan.container_user);
        }
        self.plan
    }

    fn image(&mut self, v: &Value) {
        match v.as_str().filter(|s| ImageRef::parse(s).is_some()) {
            Some(s) => self.plan.source = Some(Source::Image(s.to_owned())),
            None => self.refuse("image", "not an image reference"),
        }
    }

    fn build(&mut self, v: &Value) {
        let Some(b) = v.as_object() else {
            return self.refuse("build", "must be an object");
        };
        let mut args = BTreeMap::new();
        for (k, a) in b
            .get("args")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            // Build arguments follow behaviour 10: no `${localEnv:…}` into the image.
            match a.as_str().map(|a| self.substitute(a, false)) {
                Some(Ok(a)) => drop(args.insert(k.clone(), a)),
                Some(Err(reason)) => self.refuse(format!("build.args.{k}"), reason),
                None => self.refuse(format!("build.args.{k}"), "must be a string"),
            }
        }
        for k in b.keys() {
            match k.as_str() {
                "dockerfile" | "context" | "args" | "target" => {}
                "options" => self.refuse("build.options", "raw docker arguments are not taken"),
                "cacheFrom" => self.plan.ignored.push("build.cacheFrom".into()),
                k => self.plan.unknown.push(format!("build.{k}")),
            }
        }
        let context = b.get("context").and_then(Value::as_str).unwrap_or(".");
        let context = self.inside("build.context", context);
        let Some(file) = b.get("dockerfile").and_then(Value::as_str) else {
            return self.refuse("build.dockerfile", "is missing");
        };
        let dockerfile = self.inside("build.dockerfile", file);
        if let (Some(dockerfile), Some(context)) = (dockerfile, context) {
            self.plan.source = Some(Source::Build {
                dockerfile,
                context,
                args,
                target: b.get("target").and_then(Value::as_str).map(str::to_owned),
            });
        }
    }

    /// `rel` against the folder of the file, refused unless it exists inside the project.
    fn inside(&mut self, property: &str, rel: &str) -> Option<PathBuf> {
        let p = self.base.join(rel).canonicalize().ok();
        let p = p.filter(|p| p.starts_with(&self.plan.project));
        if p.is_none() {
            self.refuse(
                property,
                "must be an existing path inside the project folder",
            );
        }
        p
    }

    fn container_path(&self, path: &str) -> Option<String> {
        let p = self.substitute(path, false).ok()?;
        let ok = p.starts_with('/')
            && !Path::new(&p)
                .components()
                .any(|c| c == Component::ParentDir);
        ok.then_some(p)
    }

    /// Replaces the variables of behaviour 10.
    fn substitute(&self, s: &str, local_folder: bool) -> Result<String, String> {
        let base = |p: &str| p.rsplit('/').next().unwrap_or_default().to_owned();
        let mut out = String::new();
        let mut rest = s;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            let Some(end) = rest[start..].find('}') else {
                return Err("variable not closed".into());
            };
            let name = &rest[start + 2..start + end];
            let project = self.plan.project.display().to_string();
            out.push_str(&match name {
                "localWorkspaceFolderBasename" => base(&project),
                "containerWorkspaceFolder" => self.plan.workspace_folder.clone(),
                "containerWorkspaceFolderBasename" => base(&self.plan.workspace_folder),
                "localWorkspaceFolder" if local_folder => project,
                n if n.starts_with("localEnv:") => {
                    return Err("${localEnv:…} would copy this machine's environment".into());
                }
                n => return Err(format!("variable ${{{n}}} is not supported")),
            });
            rest = &rest[start + end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn env(&mut self, key: &str, v: &Value) {
        for (k, val) in v.as_object().into_iter().flatten() {
            let property = format!("{key}.{k}");
            let value = match val.as_str() {
                _ if k.is_empty() || k.contains('=') => Err("not a variable name".into()),
                Some(s) => self.substitute(s, false),
                None => Err("must be a string".into()),
            };
            match value {
                Ok(s) if key == "containerEnv" => {
                    drop(self.plan.container_env.insert(k.clone(), s))
                }
                Ok(s) => drop(self.plan.remote_env.insert(k.clone(), s)),
                Err(reason) => self.refuse(property, reason),
            }
        }
    }

    fn ports(&mut self, key: &str, v: &Value) {
        let list = match v {
            Value::Array(a) => a.clone(),
            other => vec![other.clone()],
        };
        let number = |s: &str| s.parse::<u16>().ok().filter(|&p| p > 0);
        for (i, p) in list.iter().enumerate() {
            let free = |c: u16| Port {
                container: c,
                host: None,
            };
            let port = match p {
                Value::Number(n) => n
                    .as_u64()
                    .and_then(|n| u16::try_from(n).ok())
                    .filter(|&n| n > 0)
                    .map(free),
                Value::String(s) if s.bytes().all(|b| b.is_ascii_digit()) => number(s).map(free),
                Value::String(s) if key == "appPort" => s.split_once(':').and_then(|(h, c)| {
                    Some(Port {
                        container: number(c)?,
                        host: Some(number(h)?),
                    })
                }),
                _ => None,
            };
            match port {
                Some(port) => self.plan.ports.push(port),
                None => self.refuse(format!("{key}[{i}]"), "must be a port number 1-65535"),
            }
        }
    }

    fn lifecycle(&mut self, stage: &'static str, v: &Value) {
        let one = |v: &Value| match v {
            Value::String(s) => Some(Run::Shell(s.clone())),
            Value::Array(a) if !a.is_empty() => a
                .iter()
                .map(|x| x.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .map(Run::Exec),
            _ => None,
        };
        let steps: Option<Vec<Step>> = match v {
            Value::Object(o) => {
                let mut named: Vec<_> = o.iter().collect();
                named.sort_by(|a, b| a.0.cmp(b.0));
                named
                    .into_iter()
                    .map(|(n, c)| {
                        one(c).map(|run| Step {
                            stage,
                            name: Some(n.clone()),
                            run,
                        })
                    })
                    .collect()
            }
            v => one(v).map(|run| {
                vec![Step {
                    stage,
                    name: None,
                    run,
                }]
            }),
        };
        match steps {
            Some(s) => self.plan.steps.extend(s),
            None => self.refuse(
                stage,
                "must be a string, a list of strings or an object of them",
            ),
        }
    }

    /// A `mounts` entry or `workspaceMount` (behaviours 8 and 9).
    fn mount(&mut self, property: &str, v: &Value) -> Option<Mount> {
        let mut fields: BTreeMap<String, String> = BTreeMap::new();
        match v {
            Value::String(s) => {
                for part in s.split(',').filter(|p| !p.is_empty()) {
                    let (k, val) = part.split_once('=').unwrap_or((part, "true"));
                    fields.insert(k.trim().to_owned(), val.trim().to_owned());
                }
            }
            Value::Object(o) => {
                for (k, val) in o {
                    let val = match val {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    fields.insert(k.clone(), val);
                }
            }
            _ => {
                self.refuse(property, "must be a string or an object");
                return None;
            }
        }
        let get = |names: &[&str]| names.iter().find_map(|n| fields.get(*n).cloned());
        if let Some(k) = fields.keys().find(|k| {
            ![
                "type",
                "source",
                "src",
                "target",
                "dst",
                "destination",
                "readonly",
                "ro",
                "consistency",
            ]
            .contains(&k.as_str())
        }) {
            self.refuse(property, format!("option {k} is not taken"));
            return None;
        }
        let readonly = get(&["readonly", "ro"]).is_some_and(|r| r != "false" && r != "0");
        let Some(target) = get(&["target", "dst", "destination"])
            .and_then(|t| self.container_path(&t))
            .filter(|t| {
                let t = Path::new(t);
                t != Path::new("/") && !["/proc", "/sys", "/dev"].iter().any(|d| t.starts_with(d))
            })
        else {
            self.refuse(
                property,
                "needs an absolute target other than /, /proc, /sys or /dev",
            );
            return None;
        };
        let source = get(&["source", "src"]);
        let kind = match get(&["type"]).as_deref().unwrap_or("bind") {
            "bind" => MountKind::Bind,
            "volume" => MountKind::Volume,
            "tmpfs" => MountKind::Tmpfs,
            other => {
                self.refuse(property, format!("type {other} is not taken"));
                return None;
            }
        };
        let source = match (kind, source) {
            (MountKind::Tmpfs, _) => None,
            (MountKind::Volume, Some(name))
                if name
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphanumeric())
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)) =>
            {
                Some(name)
            }
            (MountKind::Volume, _) => {
                self.refuse(property, "a volume needs a plain volume name");
                return None;
            }
            (MountKind::Bind, src) => {
                let resolved = src
                    .ok_or_else(|| "a bind mount needs a source".to_owned())
                    .and_then(|s| self.substitute(&s, true))
                    .and_then(|s| bind_source(&self.base, &self.plan.project, &s));
                match resolved {
                    Ok(p) => Some(p),
                    Err(reason) => {
                        self.refuse(property, reason);
                        return None;
                    }
                }
            }
        };
        Some(Mount {
            kind,
            source,
            target,
            readonly,
        })
    }
}

/// A bind source: inside the project after resolving links, never an engine socket (behaviour 9).
fn bind_source(base: &Path, project: &Path, source: &str) -> Result<String, String> {
    let sockets = ["docker.sock", "podman.sock", "containerd.sock"];
    if sockets.iter().any(|s| source.ends_with(s)) {
        return Err("an engine socket is never mounted".into());
    }
    let p = base
        .join(source)
        .canonicalize()
        .map_err(|_| "the source must exist".to_owned())?;
    if !p.starts_with(project) {
        return Err("the source must lie inside the project folder".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if std::fs::metadata(&p).is_ok_and(|m| m.file_type().is_socket()) {
            return Err("a socket is never mounted".into());
        }
    }
    Ok(p.display().to_string())
}

/// The Engine API `containers/create` body of a plan (behaviours 16 and 17).
pub fn create_body(plan: &Plan, image: &str, runtime: Option<&str>) -> Value {
    let mounts: Vec<Value> = plan
        .mounts
        .iter()
        .map(|m| {
            let kind = match m.kind {
                MountKind::Bind => "bind",
                MountKind::Volume => "volume",
                MountKind::Tmpfs => "tmpfs",
            };
            let mut v = json!({"Type": kind, "Target": m.target, "ReadOnly": m.readonly});
            if let Some(s) = &m.source {
                v["Source"] = json!(s);
            }
            v
        })
        .collect();
    let mut exposed = Map::new();
    let mut bindings = Map::new();
    for p in &plan.ports {
        let key = format!("{}/tcp", p.container);
        exposed.insert(key.clone(), json!({}));
        let host = p.host.map(|h| h.to_string()).unwrap_or_default();
        bindings.insert(key, json!([{"HostIp": "127.0.0.1", "HostPort": host}]));
    }
    let env: Vec<String> = plan
        .container_env
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    let mut host = json!({
        "Mounts": mounts,
        "PortBindings": bindings,
        "Init": plan.init,
        "Privileged": false,
        "CapDrop": ["ALL"],
        "CapAdd": plan.switches.capabilities(),
        "SecurityOpt": plan.switches.security_options(),
        "PidsLimit": PIDS_LIMIT,
        "NetworkMode": "bridge",
        "Devices": [],
    });
    if let Some(r) = runtime {
        host["Runtime"] = json!(r);
    }
    let mut body = json!({
        "Image": image,
        "Env": env,
        "WorkingDir": plan.workspace_folder,
        "ExposedPorts": exposed,
        "Labels": {
            LABEL_FOLDER: plan.project.display().to_string(),
            LABEL_CONFIG: plan.config.display().to_string(),
        },
        "HostConfig": host,
    });
    if let Some(u) = &plan.container_user {
        body["User"] = json!(u);
    }
    if plan.override_command {
        body["Entrypoint"] = json!(["/bin/sh", "-c", KEEP_ALIVE]);
        body["Cmd"] = json!([]);
    }
    body
}

#[cfg(test)]
mod tests;
