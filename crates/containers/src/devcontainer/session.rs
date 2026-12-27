//! What the start of a web IDE workspace adds for the session inside it (`SPEC-0386` behaviours 49,
//! 53–57, 69): the server's own backend mounted read-only, the server's user, an empty home, hard
//! size limits and a first process that ends by itself. An engine may report a limit that nothing
//! enforces (gVisor on a rootless engine, measured), so the limits are read from its running figures.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::up::UpError;
use super::{Mount, MountKind, PIDS_LIMIT, Plan};
use crate::{DockerHost, ExecOptions};

/// Where the backend is in the workspace.
pub const BACKEND: &str = "/run/ferris-idea/bin/ferris-idea-serve";
/// The home folder in the workspace.
pub const HOME: &str = "/home/ferris-idea";

/// The two set-ups in which the size limits hold (measured, `SPEC-0386` Q3), and how to choose.
pub(super) const SET_UPS: &str = "Two set-ups work; the server's operator chooses one in [workspaces]. \
     (1) isolation = \"gvisor\" with an engine that runs as root and offers runsc without \
     --ignore-cgroups, for example engine = \"/run/docker.sock\": project code does not reach the \
     host's kernel, but whoever controls the server controls the host. (2) isolation = \"container\" \
     with a rootless engine, the default of engine: nothing of the server or the engine is root on \
     the host, but project code shares the host's kernel. Take (1) when you do not trust the \
     projects' code, (2) when you do";

/// How long the programs of a workspace get to end after they were asked to (`SPEC-0386` 69a).
pub const GRACE: Duration = Duration::from_secs(10);
/// Asks every program to end and waits until none is left, at most `$2` seconds. Spared are the
/// container's own wait `$1`, with which everything would end at once, and the backend `$3`, which
/// would take each terminal's programs with it before they are done.
pub(crate) const END_SCRIPT: &str = r#"each() { n=0; for d in /proc/[0-9]*; do p=${d#/proc/}
if [ "$p" = 1 ] || [ "$p" = "$$" ]; then continue; fi; c=$(tr '\0' ' ' 2>/dev/null < "$d/cmdline")
case "$c" in ""|"$wait "|"$backend "*) continue; esac; n=$((n+1))
if [ "$1" = ask ]; then kill -TERM "$p" 2>/dev/null; fi; done; }
wait=$1; backend=$3; each ask; i=0; each; while [ "$n" -gt 0 ] && [ "$i" -lt "$2" ]; do sleep 1; i=$((i+1)); each; done"#;

/// Ends every process whose environment holds the line `$1` at once, and waits until none is left.
pub(crate) const KILL_SCRIPT: &str = r#"nl='
'; i=0; while :; do n=0; for d in /proc/[0-9]*; do
case "$nl$(tr '\0' '\n' 2>/dev/null < "$d/environ")$nl" in *"$nl$1$nl"*) n=$((n+1)); kill -KILL "${d#/proc/}" 2>/dev/null; esac
done; [ "$n" -eq 0 ] && exit 0; [ "$i" -ge 10 ] && exit 1; [ "$i" -gt 0 ] && sleep 1; i=$((i+1)); done"#;
/// The name of the mark every program of one backend inherits.
const MARK: &str = "FERRIS_IDEA_WORKSPACE_BACKEND";

/// The environment line of the backend called `name`, new for each start of a backend: with it
/// [`end_backend`] knows everything that backend started.
pub fn mark(name: &str) -> String {
    format!("{MARK}={name}")
}

/// Ends the backend with `mark` and every program it started, at once and also when it does not answer
/// (`SPEC-0386` behaviour 70). An error means that one may still run.
pub fn end_backend(host: &DockerHost, container: &str, mark: &str) -> Result<(), UpError> {
    let command = ["/bin/sh", "-c", KILL_SCRIPT, "sh", mark].map(str::to_owned);
    let done = host.exec(container, &command, &ExecOptions::default(), STEP)?;
    if done.exit_code == Some(0) {
        return Ok(());
    }
    Err(refuse("the workspace's old backend does not end"))
}

/// How long one of the steps here may take.
pub(super) const STEP: Duration = Duration::from_secs(20);
/// What must be free on the data folder's disk for a start (`SPEC-0386` behaviour 53).
const MIN_FREE: u64 = 2 << 30;
/// Makes the home folder `$1` for `$2` (`uid:gid`) and says what it made; no link is followed.
pub(crate) const HOME_SCRIPT: &str = r#"set -eu; umask 022; [ ! -L /home ]; mkdir -p /home
[ ! -L "$1" ]; rm -rf "$1"; mkdir -m 700 "$1"; chown "$2" "$1"; stat -c '%u:%g %a' "$1""#;
/// Creates the empty file `$1`, which must not exist.
pub(crate) const PROBE_SCRIPT: &str = r#"set -eu; umask 077; set -C; : > "$1""#;

fn refuse(e: impl ToString) -> UpError {
    UpError::Network(e.to_string())
}

/// The server's own build, kept for its workspaces (behaviour 55).
#[derive(Debug, Clone)]
pub struct Backend {
    path: PathBuf,
    sha256: String,
    version: String,
}

/// The SHA-256 of a file's content in hex.
pub fn hash(file: &Path) -> std::io::Result<String> {
    let mut from = std::fs::File::open(file)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        match from.read(&mut buf)? {
            0 => break,
            n => hasher.update(&buf[..n]),
        }
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// The SHA-256 of `bytes` in hex.
pub(super) fn hex_of(bytes: &[u8]) -> String {
    let sum = Sha256::digest(bytes);
    sum.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether the file belongs to user `uid`.
pub(super) fn owned_by(m: &std::fs::Metadata, uid: u32) -> bool {
    mode_and_owner(m).is_some_and(|(_, of)| of == uid)
}

/// Mode and owner of a file; `None` on a system without them, where no workspace starts.
fn mode_and_owner(m: &std::fs::Metadata) -> Option<(u32, u32)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some((m.mode() & 0o7777, m.uid()))
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        None
    }
}

/// The bytes the server's user may still write on the disk of `path`; `None` when nobody knows.
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        let disk = rustix::fs::statvfs(path).ok()?;
        Some(disk.f_bavail.saturating_mul(disk.f_frsize))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// Refuses a disk with less than [`MIN_FREE`] left, or one that does not say.
fn check_free(free: Option<u64>) -> Result<(), UpError> {
    let room = "at least 2 GiB must be free on the disk of the server's data folder";
    match free {
        Some(n) if n >= MIN_FREE => Ok(()),
        Some(n) => Err(refuse(format!("{room}; {} MiB are", n >> 20))),
        None => Err(refuse(format!(
            "{room}; the system does not say how much is"
        ))),
    }
}

/// Readable and executable for everybody, writable for nobody.
fn seal(path: &Path) -> std::io::Result<()> {
    set_mode(path, 0o555)
}

fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

impl Backend {
    /// Copies `program` to `<runtime>/<sha256>/ferris-idea-serve` unless it is there. `version` is
    /// the line its `--version` prints.
    pub fn keep(runtime: &Path, program: &Path, version: &str) -> Result<Self, UpError> {
        let failed = |e: std::io::Error| refuse(format!("the backend cannot be kept: {e}"));
        std::fs::create_dir_all(runtime).map_err(failed)?;
        let runtime = std::fs::canonicalize(runtime).map_err(failed)?;
        static COPIES: AtomicU64 = AtomicU64::new(0);
        let copy = COPIES.fetch_add(1, Ordering::Relaxed);
        let new = runtime.join(format!(".new-{}-{copy}", std::process::id()));
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir(&new).map_err(failed)?;
        let copy = new.join("ferris-idea-serve");
        let made = std::fs::copy(program, &copy).and_then(|_| {
            // Hashed is the copy, so a program that changes meanwhile keeps no wrong name.
            seal(&copy)?;
            let sha256 = hash(&copy)?;
            let folder = runtime.join(&sha256);
            if !folder.exists() {
                match std::fs::rename(&new, &folder) {
                    // Another start of the server's kept it at the same moment.
                    Err(_) if folder.exists() => {}
                    moved => moved.and_then(|()| seal(&folder))?,
                }
            }
            Ok((folder, sha256))
        });
        let _ = std::fs::remove_dir_all(&new);
        let (folder, sha256) = made.map_err(failed)?;
        let backend = Self {
            path: folder.join("ferris-idea-serve"),
            sha256,
            version: version.trim().to_owned(),
        };
        backend.verify()?;
        Ok(backend)
    }

    /// The SHA-256 of the build in hex, which also names its folder.
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// The kept file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Removes every other build kept beside this one, and what an interrupted copy left; answers how
    /// many. For the server's start, after the workspaces of other builds were stopped (behaviour 72).
    /// Anything that is not named like a build stays, and no link is followed.
    pub fn remove_others(&self) -> Result<usize, UpError> {
        let failed = |e: std::io::Error| refuse(format!("an old backend cannot be removed: {e}"));
        let Some(runtime) = self.path.parent().and_then(Path::parent) else {
            return Ok(0);
        };
        // A copy this server is just making.
        let own = format!(".new-{}-", std::process::id());
        let (mut removed, mut first) = (0, None);
        for entry in std::fs::read_dir(runtime).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let build = name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit());
            let unfinished = name.starts_with(".new-") && !name.starts_with(&own);
            let folder = entry.file_type().is_ok_and(|t| t.is_dir());
            if !folder || !(build || unfinished) || *name == *self.sha256 {
                continue;
            }
            match set_mode(&entry.path(), 0o755)
                .and_then(|()| std::fs::remove_dir_all(entry.path()))
            {
                Ok(()) => removed += 1,
                // One that cannot be removed does not keep the others.
                Err(e) => first = first.or(Some(e)),
            }
        }
        first.map_or(Ok(removed), |e| Err(failed(e)))
    }

    /// Checks that the disk with the data folder has room for a start (behaviour 53).
    pub(super) fn check_disk(&self) -> Result<(), UpError> {
        check_free(free_space(&self.path))
    }

    /// Checks at every start that the kept file is still the build it was.
    pub(super) fn verify(&self) -> Result<(), UpError> {
        let same = std::fs::symlink_metadata(&self.path).is_ok_and(|m| {
            m.is_file() && mode_and_owner(&m).is_some_and(|(mode, _)| mode == 0o555)
        }) && hash(&self.path).is_ok_and(|h| h == self.sha256);
        if same && !self.version.is_empty() {
            return Ok(());
        }
        Err(refuse(format!(
            "the backend {} was changed; remove its folder and start the server again",
            self.path.display()
        )))
    }
}

/// Asks the programs of a workspace's container to end, as its own user, and waits for them at most
/// [`GRACE`] (behaviour 69a). The caller removes the workspace afterwards, whatever this answers.
pub fn end_programs(host: &DockerHost, container: &str, max_hours: u64) -> Result<(), UpError> {
    let wait = format!("sleep {}", max_hours * 3600);
    let seconds = GRACE.as_secs().to_string();
    let command = ["/bin/sh", "-c", END_SCRIPT, "sh", &wait, &seconds, BACKEND].map(str::to_owned);
    host.exec(
        container,
        &command,
        &ExecOptions::default(),
        GRACE + STEP / 4,
    )?;
    Ok(())
}

/// How the container of a workspace ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// The engine's reason in words.
    pub why: String,
    /// The engine's time of the end (RFC 3339).
    pub at: String,
}

/// Whether container `id` ended by itself and how, by the engine's word; `None` while it runs
/// (`SPEC-0386` behaviours 70, 71).
pub fn ended(host: &DockerHost, id: &str) -> Result<Option<Ended>, UpError> {
    let state = &host.json(&format!("/containers/{id}/json"))?["State"];
    match state["Running"].as_bool() {
        Some(true) => return Ok(None),
        Some(false) => {}
        None => return Err(refuse("the engine does not say whether the workspace runs")),
    }
    let why = if state["OOMKilled"] == true {
        "it ran out of memory (workspaces.memory_mib)".to_owned()
    } else {
        let code = state["ExitCode"].as_i64().unwrap_or(-1);
        format!("its container ended by itself (exit code {code})")
    };
    let at = state["FinishedAt"].as_str().unwrap_or_default().to_owned();
    Ok(Some(Ended { why, at }))
}

/// What the server hands over for the session inside the workspace.
#[derive(Debug, Clone)]
pub struct Inner {
    /// The server's build.
    pub backend: Backend,
    /// The server's own id, which everything it makes carries ([`super::private::SERVER_LABEL`]).
    pub server: String,
    /// User and group the server runs as; never root.
    pub owner: (u32, u32),
    /// Processors the workspace gets (`workspaces.vcpus`).
    pub vcpus: u32,
    /// Its memory in MiB (`workspaces.memory_mib`), without swap.
    pub memory_mib: u64,
    /// Hours after which the container ends by itself (`workspaces.max_hours`).
    pub max_hours: u32,
}

/// Whether the engine runs without root, from its `/info`.
pub(super) fn rootless(info: &Value) -> Result<bool, UpError> {
    let options = info["SecurityOptions"]
        .as_array()
        .ok_or_else(|| refuse("the engine does not say whether it is rootless"))?;
    Ok(options
        .iter()
        .filter_map(Value::as_str)
        .any(|o| o.split(',').any(|p| p == "name=rootless")))
}

fn overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// The plan's mount of the project folder that the server and the workspace share.
fn project_mount(plan: &Plan) -> Option<&Mount> {
    let project = plan.project.display().to_string();
    plan.mounts.iter().find(|m| {
        m.kind == MountKind::Bind
            && !m.readonly
            && m.source.as_ref() == Some(&project)
            && Path::new(&plan.workspace_folder).starts_with(&m.target)
    })
}

impl Inner {
    /// Refuses a server without an id or as root, and a size out of range or with less memory than `least_mib`.
    pub(super) fn check_size(&self, least_mib: u64) -> Result<(), UpError> {
        if self.owner.0 == 0 {
            return Err(refuse("the server runs as root"));
        }
        if !super::private::is_server_id(&self.server) {
            return Err(refuse("the server has no id of its own"));
        }
        let sizes = (1..=64).contains(&self.vcpus)
            && (least_mib..=1_048_576).contains(&self.memory_mib)
            && (1..=8760).contains(&self.max_hours);
        if !sizes {
            return Err(refuse("its size or longest runtime is out of range"));
        }
        Ok(())
    }

    /// Refuses, before anything is made, what cannot hold a session (behaviours 49, 53, 57).
    pub(super) fn check_plan(&self, plan: &Plan) -> Result<(), UpError> {
        self.check_size(512)?;
        if !plan.override_command {
            return Err(refuse(
                "overrideCommand: false is not possible, since the workspace's first process ends \
                 it after workspaces.max_hours",
            ));
        }
        let home = |m: &&Mount| overlap(Path::new(&m.target), Path::new(HOME));
        if let Some(m) = plan.mounts.iter().find(home) {
            return Err(refuse(format!(
                "a mount at {} is not possible, since the home folder {HOME} is new at each start",
                m.target
            )));
        }
        // A name says nothing about whose it is: on the server's engine it may be that of another project or
        // of another application, and the engine mounts it for whoever asks.
        if let Some(m) = plan.mounts.iter().find(|m| m.kind == MountKind::Volume) {
            return Err(refuse(format!(
                "the volume {} at {} is not possible, since a volume's name would reach the data of any \
                 other project or application on the server's engine; keep in the project folder what \
                 must stay, and mount a tmpfs for the rest",
                m.source.as_deref().unwrap_or("without a name"),
                m.target
            )));
        }
        if project_mount(plan).is_none() {
            return Err(refuse(
                "the workspace folder is not the project folder the server opens",
            ));
        }
        self.backend.verify()
    }

    /// The user everything in the workspace runs as (behaviour 57), after the engine's `/info`
    /// said that it enforces each limit (behaviour 53).
    pub(super) fn user(&self, info: &Value) -> Result<(u32, u32), UpError> {
        for field in ["MemoryLimit", "SwapLimit", "CpuCfsQuota", "PidsLimit"] {
            if info[field] != true {
                return Err(refuse(format!(
                    "the engine does not say that it enforces the size limits ({field})"
                )));
            }
        }
        // Such a limit bounds nothing, and the running figures repeat the machine's memory instead.
        if let Some(all) = info["MemTotal"].as_u64().filter(|m| *m < self.memory()) {
            return Err(refuse(format!(
                "workspaces.memory_mib is {}, but the engine's machine has only {} MiB; set a \
                 smaller size",
                self.memory_mib,
                all >> 20
            )));
        }
        let rootless = rootless(info)?;
        // User 0 of a rootless engine is the server's user outside.
        Ok(if rootless { (0, 0) } else { self.owner })
    }

    pub(super) fn memory(&self) -> u64 {
        self.memory_mib << 20
    }

    /// Adds the mount, the user, the size and the first process to the container's request.
    pub(super) fn apply(&self, body: &mut Value, user: (u32, u32)) {
        let env = body["Env"].as_array().into_iter().flatten();
        let env = env.filter_map(Value::as_str).map(str::to_owned).collect();
        body["Env"] = json!(at_home(env));
        body["User"] = json!(format!("{}:{}", user.0, user.1));
        let seconds = u64::from(self.max_hours) * 3600;
        let wait = format!("trap 'exit 0' TERM; sleep {seconds} & wait $!");
        body["Entrypoint"] = json!(["/bin/sh", "-c", wait]);
        body["Cmd"] = json!([]);
        let host = &mut body["HostConfig"];
        self.limit(host);
        let backend = json!({"Type": "bind", "Source": self.backend.path.display().to_string(),
            "Target": BACKEND, "ReadOnly": true});
        if let Some(mounts) = host["Mounts"].as_array_mut() {
            mounts.push(backend);
        }
    }

    /// Adds the size to a container's `HostConfig`, which names its processes itself.
    pub(super) fn limit(&self, host: &mut Value) {
        host["Memory"] = json!(self.memory());
        host["MemorySwap"] = json!(self.memory());
        host["NanoCpus"] = json!(u64::from(self.vcpus) * 1_000_000_000);
    }

    /// Checks that the engine made the container as `asked`: its user, runtime, first process and
    /// size, and from this machine only the mounts asked for.
    pub(super) fn check_made(&self, asked: &Value, made: &Value) -> Result<(), UpError> {
        let wrong = |what: &str| Err(refuse(format!("the engine made another {what}")));
        for field in ["User", "Entrypoint"] {
            if made["Config"][field] != asked[field] {
                return wrong(field);
            }
        }
        let (want, got) = (&asked["HostConfig"], &made["HostConfig"]);
        for field in ["Memory", "MemorySwap", "NanoCpus", "PidsLimit", "Runtime"] {
            if got[field] != want[field] || want[field].is_null() {
                return wrong(field);
            }
        }
        let Some(have) = made["Mounts"].as_array() else {
            return wrong("list of mounts");
        };
        // An image may ask for volumes of its own. The engine names those itself, for this container alone.
        let named = |m: &&Value| {
            let name = m["Name"].as_str().unwrap_or_default();
            let mut asked = want["Mounts"].as_array().into_iter().flatten();
            let planned = asked.any(|a| {
                a["Type"] == "volume" && a["Source"] == name && a["Target"] == m["Destination"]
            });
            m["Type"] == "volume"
                && !planned
                && !(name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        if let Some(m) = have.iter().find(named) {
            return wrong(&format!("volume at {}, which has a name", m["Destination"]));
        }
        let mut have: Vec<(&Value, &Value, bool)> = have
            .iter()
            .filter(|m| m["Type"] != "volume" && m["Type"] != "tmpfs")
            // Without a clear answer it counts as writable.
            .map(|m| (&m["Source"], &m["Destination"], m["RW"] != false))
            .collect();
        let binds = want["Mounts"].as_array().into_iter().flatten();
        for m in binds.filter(|m| m["Type"] == "bind") {
            let planned = (&m["Source"], &m["Target"], m["ReadOnly"] != true);
            let Some(at) = have.iter().position(|h| *h == planned) else {
                return wrong(&format!("mount at {}", m["Target"]));
            };
            have.swap_remove(at);
        }
        if let Some((_, at, _)) = have.first() {
            return wrong(&format!("mount at {at}, which nobody planned"));
        }
        Ok(())
    }

    /// Checks by the running container's figures that its limits hold. The inspection repeats
    /// what was asked for, also where nothing enforces it.
    pub(super) fn check_limits(&self, host: &DockerHost, id: &str) -> Result<(), UpError> {
        let started = Instant::now();
        loop {
            let v = host.json(&format!(
                "/containers/{id}/stats?stream=false&one-shot=true"
            ))?;
            let memory = v["memory_stats"]["limit"].as_u64();
            let programs = v["pids_stats"]["limit"].as_u64();
            // The kernel counts periods only for a group with a processor limit.
            let periods = v["cpu_stats"]["throttling_data"]["periods"].as_u64();
            let missing = if memory != Some(self.memory()) {
                "memory"
            } else if programs != u64::try_from(PIDS_LIMIT).ok() {
                "number of processes"
            } else if periods.unwrap_or(0) == 0 {
                "processor time"
            } else {
                return Ok(());
            };
            if started.elapsed() > STEP / 4 {
                return Err(refuse(format!(
                    "the engine does not enforce the limit of its {missing}, although its \
                     inspection says so. {SET_UPS}"
                )));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Makes the home folder (step g1), then has the mounted backend say its version (step g2).
    pub(super) fn prepare(
        &self,
        host: &DockerHost,
        id: &str,
        user: (u32, u32),
    ) -> Result<(), UpError> {
        let own = format!("{}:{}", user.0, user.1);
        let command = ["/bin/sh", "-c", HOME_SCRIPT, "sh", HOME, &own].map(str::to_owned);
        let out = host.exec(id, &command, &as_user("0:0"), STEP)?;
        if out.exit_code != Some(0) || out.output.trim() != format!("{own} 700") {
            return Err(refuse(format!(
                "its home folder could not be made: {}",
                short(&out.output)
            )));
        }
        self.check_version(host, id, &own)
    }

    /// Has the mounted backend say its version (step g2) as the user `own`.
    pub(super) fn check_version(
        &self,
        host: &DockerHost,
        id: &str,
        own: &str,
    ) -> Result<(), UpError> {
        let command = [BACKEND, "--version"].map(str::to_owned);
        let out = host.exec(id, &command, &as_user(own), STEP)?;
        if out.exit_code != Some(0) {
            return Err(refuse(format!(
                "the backend does not run in this image, which may have no matching C library \
                 (glibc): {}",
                short(&out.output)
            )));
        }
        if out.output.trim() != self.backend.version {
            return Err(refuse(format!(
                "the backend in the workspace is {:?}, the server is {:?}",
                short(&out.output),
                self.backend.version
            )));
        }
        Ok(())
    }

    /// Has the workspace's user create one file in the project and checks that the server sees it
    /// as its own (behaviour 57). It is removed again.
    pub(super) fn probe(
        &self,
        host: &DockerHost,
        plan: &Plan,
        id: &str,
        user: (u32, u32),
    ) -> Result<(), UpError> {
        let mount = project_mount(plan).ok_or_else(|| refuse("the project is not mounted"))?;
        let name = probe_name();
        let inside = format!("{}/{name}", mount.target.trim_end_matches('/'));
        let command = ["/bin/sh", "-c", PROBE_SCRIPT, "sh", &inside].map(str::to_owned);
        let own = format!("{}:{}", user.0, user.1);
        let out = host.exec(id, &command, &as_user(&own), STEP)?;
        let file = plan.project.join(&name);
        let seen = std::fs::symlink_metadata(&file);
        let removed = std::fs::remove_file(&file);
        if out.exit_code != Some(0) {
            return Err(refuse(format!(
                "the workspace's user cannot write to the project: {}",
                short(&out.output)
            )));
        }
        let own = seen.is_ok_and(|m| m.is_file() && owned_by(&m, self.owner.0));
        if !own || removed.is_err() {
            return Err(refuse(
                "a file the workspace writes to the project does not belong to the server's user",
            ));
        }
        Ok(())
    }
}

/// A name no file has yet.
pub(super) fn probe_name() -> String {
    let since = std::time::SystemTime::UNIX_EPOCH.elapsed();
    let since = since.unwrap_or_default().as_nanos();
    format!(".ferris-idea-probe-{since:x}")
}

/// `vars` with the workspace's home, whatever they say about one.
pub(super) fn at_home(vars: Vec<String>) -> Vec<String> {
    let others = vars.into_iter().filter(|v| !v.starts_with("HOME="));
    others.chain([format!("HOME={HOME}")]).collect()
}

pub(super) fn as_user(user: &str) -> ExecOptions {
    ExecOptions {
        workdir: Some("/".into()),
        env: vec![format!("HOME={HOME}")],
        user: Some(user.to_owned()),
    }
}

/// The start of a program's output for a message.
pub(super) fn short(output: &str) -> String {
    output.trim().chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0386 AK-20 (behaviour 53): the room a start needs, and a disk that does not say.
    #[test]
    fn a_full_disk_starts_nothing() {
        assert!(check_free(Some(2 << 30)).is_ok());
        let e = check_free(Some((2 << 30) - 1)).unwrap_err().to_string();
        assert!(e.contains("2 GiB") && e.contains("2047 MiB"), "{e}");
        assert!(check_free(None).is_err());
        assert!(free_space(Path::new("/")).is_some_and(|n| n > 0));
        assert!(free_space(Path::new("/no/such/folder")).is_none());
    }
}
