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

/// How long one of the steps here may take.
const STEP: Duration = Duration::from_secs(20);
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

fn hash(file: &Path) -> std::io::Result<String> {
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
fn free_space(path: &Path) -> Option<u64> {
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
    fn verify(&self) -> Result<(), UpError> {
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

/// What the server hands over for the session inside the workspace.
#[derive(Debug, Clone)]
pub struct Inner {
    /// The server's build.
    pub backend: Backend,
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
    /// Refuses, before anything is made, what cannot hold a session (behaviours 49, 53, 57).
    pub(super) fn check_plan(&self, plan: &Plan) -> Result<(), UpError> {
        if self.owner.0 == 0 {
            return Err(refuse("the server runs as root"));
        }
        let sizes = (1..=64).contains(&self.vcpus)
            && (512..=1_048_576).contains(&self.memory_mib)
            && (1..=8760).contains(&self.max_hours);
        if !sizes {
            return Err(refuse("its size or longest runtime is out of range"));
        }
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

    fn memory(&self) -> u64 {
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
        let command = [BACKEND, "--version"].map(str::to_owned);
        let out = host.exec(id, &command, &as_user(&own), STEP)?;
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
        let since = std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default();
        let name = format!(".ferris-idea-probe-{:x}", since.as_nanos());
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
        let owner = |m: &std::fs::Metadata| mode_and_owner(m).map(|(_, uid)| uid);
        let own = seen.is_ok_and(|m| m.is_file() && owner(&m) == Some(self.owner.0));
        if !own || removed.is_err() {
            return Err(refuse(
                "a file the workspace writes to the project does not belong to the server's user",
            ));
        }
        Ok(())
    }
}

/// `vars` with the workspace's home, whatever they say about one.
pub(super) fn at_home(vars: Vec<String>) -> Vec<String> {
    let others = vars.into_iter().filter(|v| !v.starts_with("HOME="));
    others.chain([format!("HOME={HOME}")]).collect()
}

fn as_user(user: &str) -> ExecOptions {
    ExecOptions {
        workdir: Some("/".into()),
        env: vec![format!("HOME={HOME}")],
        user: Some(user.to_owned()),
    }
}

/// The start of a program's output for a message.
fn short(output: &str) -> String {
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
