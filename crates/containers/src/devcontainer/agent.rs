//! The container of one AI agent of a self-hosted server (`SPEC-0386` behaviours 67d, 67e; `SPEC-0347`
//! behaviour 1a): made beside the workspace's by the same code and under an id of its own, with less
//! than a workspace has: no capability, a read-only image, the project read-only and one worktree to
//! write. Its request has one fixed form; nothing a project or a person says is in it but the
//! worktree's checked name.

use std::path::{Path, PathBuf};

use ferris_idea_core::agent_worktree::{WORKTREES_DIR, check_name};
use ferris_idea_core::beneath::{Entry, Folder};
use ferris_idea_netguard::egress::{self, network_name};
use serde_json::{Map, Value, json};

use super::private::{
    self, Private, Ready, SERVER_LABEL, id_of, operators_image, pinned, refuse, volume_name,
};
use super::session::{HOME, PROBE_SCRIPT, STEP, as_user, owned_by, probe_name, short};
use super::up::{GVISOR, Isolation, Progress, UpError};
use super::{PIDS_LIMIT, Switches};
use crate::DockerHost;

/// Where an agent has its worktree: outside the project, since a link in there could lead the mount
/// over the agent's own programs.
pub const WORK: &str = "/agent/work";
/// The least memory of an agent's container in MiB.
const LEAST_MIB: u64 = 256;
/// The first engine API that mounts a folder of a volume without leaving the volume. An older one
/// ignores the folder and would mount the whole project, writable.
const SUBPATH_API: (u32, u32) = (1, 45);

/// What an agent's container is made for; every part is the server's own.
#[derive(Debug, Clone)]
pub struct Asked {
    /// The operator's image, by its digest.
    pub image: String,
    /// The project folder on the server.
    pub project: PathBuf,
    /// Its place in the workspace, where the agent sees it too.
    pub place: String,
    /// The name of the agent's worktree (`SPEC-0340` behaviour 27).
    pub worktree: String,
}

/// An agent's container that runs and holds nothing of the agent yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Its whole id.
    pub container: String,
    /// User and group (`uid:gid`) the agent runs as.
    pub user: String,
    /// The runtime used.
    pub runtime: String,
}

/// The name of agent `id`'s container.
fn container_name(id: &str) -> String {
    format!("ferris-idea-agent-{id}")
}

/// Refuses an engine without [`SUBPATH_API`], or one that does not say.
fn check_api(version: &str) -> Result<(), UpError> {
    let parts = version.split_once('.');
    let parts = parts.and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    if parts.is_some_and(|v: (u32, u32)| v >= SUBPATH_API) {
        return Ok(());
    }
    Err(refuse(format!(
        "an AI agent needs an engine with API 1.45 or newer (Docker Engine 26), and this one has {version:?}"
    )))
}

impl Asked {
    /// The worktree in the project.
    fn worktree(&self) -> PathBuf {
        Path::new(WORKTREES_DIR).join(&self.worktree)
    }

    /// Refuses what cannot hold before the engine is asked for anything.
    fn check(&self, private: &Private) -> Result<(), UpError> {
        let inner = &private.inner;
        inner.check_size(LEAST_MIB)?;
        inner.backend.check_disk()?;
        inner.backend.verify()?;
        pinned(&self.image)?;
        check_name(&self.worktree).map_err(refuse)?;
        let place = Path::new(&self.place);
        let own = [WORK, HOME, "/tmp", "/run", "/proc", "/sys", "/dev"].map(Path::new);
        let plain = place.is_absolute()
            && place.parent().is_some()
            && !place.components().any(|c| c.as_os_str() == "..")
            && !own
                .iter()
                .any(|o| o.starts_with(place) || place.starts_with(o));
        if !plain {
            return Err(refuse(format!(
                "the project cannot be mounted at {place:?} for an agent"
            )));
        }
        // No part of it may be a link; the engine looks again when it mounts it.
        Folder::root(&self.project)
            .and_then(|project| project.below(&self.worktree()))
            .map(|_| ())
            .map_err(|e| {
                refuse(format!(
                    "the agent's worktree is no folder of the project: {e}"
                ))
            })
    }

    /// The engine's `volumes/create` body: the project folder, which nobody inside can exchange.
    fn volume(&self, private: &Private) -> Value {
        json!({
            "Name": volume_name(&private.workspace),
            "Driver": "local",
            "DriverOpts": {"type": "none", "o": "bind",
                "device": self.project.display().to_string()},
            "Labels": {egress::LABEL: private.workspace, SERVER_LABEL: private.inner.server},
        })
    }

    /// The container's request.
    fn body(&self, ready: &Ready, runtime: &str) -> Value {
        let private = ready.private;
        let mut body = json!({
            "Image": self.image,
            "WorkingDir": "/",
            "Labels": {},
            "HostConfig": {
                "Mounts": [
                    {"Type": "bind", "Source": self.project.display().to_string(),
                        "Target": self.place, "ReadOnly": true},
                    {"Type": "volume", "Source": volume_name(&private.workspace), "Target": WORK,
                        "VolumeOptions": {"NoCopy": true,
                            "Subpath": self.worktree().display().to_string()}},
                ],
                "Init": true,
                "Privileged": false,
                "CapDrop": ["ALL"],
                "SecurityOpt": Switches::default().security_options(),
                "PidsLimit": PIDS_LIMIT,
                "Devices": [],
                "Runtime": runtime,
                "ReadonlyRootfs": true,
            },
        });
        ready.join(&mut body);
        let ((uid, gid), quarter) = (ready.user, private.inner.memory() / 4);
        let mut memory = Map::new();
        for (at, who) in [
            (HOME, format!("mode=700,uid={uid},gid={gid}")),
            ("/tmp", "mode=1777".to_owned()),
        ] {
            let options = format!("rw,nosuid,nodev,noexec,size={quarter},{who}");
            memory.insert(at.to_owned(), options.into());
        }
        body["HostConfig"]["Tmpfs"] = memory.into();
        body
    }
}

/// Checks what a container's inspection says beyond a workspace's: the mounts it was made with, the
/// folder of the volume included, and none the image asked for.
fn check_mounts(asked: &Value, made: &Value) -> Result<(), UpError> {
    let wrong = |what: &str| {
        Err(refuse(format!(
            "the engine made another {what} for the agent"
        )))
    };
    let (want, got) = (&asked["HostConfig"], &made["HostConfig"]);
    if got["Tmpfs"] != want["Tmpfs"] {
        return wrong("folder in memory");
    }
    if got["Mounts"] != want["Mounts"] {
        return wrong("list of mounts");
    }
    let volumes = made["Mounts"].as_array().into_iter().flatten();
    let mut volumes = volumes.filter(|m| m["Type"] == "volume");
    let ours = |m: &Value| m["Destination"] == WORK && m["RW"] == true && m["Driver"] == "local";
    if volumes.next().is_none_or(|m| !ours(m)) || volumes.next().is_some() {
        return wrong("volume");
    }
    Ok(())
}

/// Makes the volume and checks it: the engine answers with the old one where the name is taken.
fn make_volume(host: &DockerHost, body: &Value) -> Result<(), UpError> {
    let made = host.call_json("POST", "/volumes/create", body)?;
    let same = made["Name"] == body["Name"]
        && made["Driver"] == body["Driver"]
        && made["Options"] == body["DriverOpts"]
        && made["Labels"] == body["Labels"];
    if same {
        return Ok(());
    }
    Err(refuse("the engine made another volume than the agent's"))
}

/// Starts agent `private`'s container (`SPEC-0386` behaviours 67d, 67e) and leaves nothing behind when
/// that fails. `on` hears each step before it begins and can end the start there; nothing is on the engine
/// before [`Progress::Network`].
pub fn start(
    host: &DockerHost,
    private: &Private,
    asked: &Asked,
    isolation: Isolation,
    on: &dyn Fn(Progress) -> Result<(), UpError>,
) -> Result<Made, UpError> {
    if !private.agent {
        return Err(refuse("these are the settings of a workspace"));
    }
    network_name(&private.workspace).map_err(refuse)?;
    asked.check(private)?;
    check_api(&host.info()?.api_version)?;
    let info = host.json("/info")?;
    let gvisor = info.pointer(&format!("/Runtimes/{GVISOR}")).is_some();
    private::check_isolation(&info, isolation, gvisor)?;
    let runtime = match isolation {
        Isolation::Container => info["DefaultRuntime"].as_str().unwrap_or("runc"),
        _ => GVISOR,
    };
    on(Progress::Image)?;
    let image = operators_image(host, &asked.image)?;
    let own = &image["Config"]["Volumes"];
    if own.as_object().is_some_and(|v| !v.is_empty()) {
        return Err(refuse(format!(
            "the agent's image {} declares volumes of its own, which an agent does not get",
            asked.image
        )));
    }
    on(Progress::Network)?;
    let ready = private::open(host, private, &info)?;
    let made = on(Progress::Container).and_then(|()| make(&ready, asked, runtime));
    made.map_err(|e| ready.abandon(e))
}

fn make(ready: &Ready, asked: &Asked, runtime: &str) -> Result<Made, UpError> {
    let (host, private) = (ready.host, ready.private);
    make_volume(host, &asked.volume(private))?;
    let body = asked.body(ready, runtime);
    let name = container_name(&private.workspace);
    let id = id_of(&host.call_json("POST", &format!("/containers/create?name={name}"), &body)?)?;
    let check = |started: bool| {
        ready.check(&id, &body, started)?;
        check_mounts(&body, &host.json(&format!("/containers/{id}/json"))?)
    };
    check(false)?;
    host.call("POST", &format!("/containers/{id}/start"))?;
    check(true)?;
    let user = format!("{}:{}", ready.user.0, ready.user.1);
    private.inner.check_limits(host, &id)?;
    private.inner.check_version(host, &id, &user)?;
    probe(host, asked, &id, (&user, private.inner.owner.0))?;
    Ok(Made {
        container: id,
        user,
        runtime: runtime.to_owned(),
    })
}

/// Has the agent's user create one file in [`WORK`] and finds it in the worktree on the server, so that
/// it is that folder and not another. Nothing on the way is followed as a link.
fn probe(
    host: &DockerHost,
    asked: &Asked,
    id: &str,
    (user, owner): (&str, u32),
) -> Result<(), UpError> {
    let name = probe_name();
    let command = [
        "/bin/sh",
        "-c",
        PROBE_SCRIPT,
        "sh",
        &format!("{WORK}/{name}"),
    ];
    let out = host.exec(id, &command.map(str::to_owned), &as_user(user), STEP)?;
    if out.exit_code != Some(0) {
        return Err(refuse(format!(
            "the agent cannot write to its worktree: {}",
            short(&out.output)
        )));
    }
    let there = || {
        let file = Entry::inside(&asked.project, &asked.worktree().join(&name), false)?;
        let own = file.open()?.metadata()?;
        file.remove()?;
        std::io::Result::Ok(own)
    };
    match there() {
        Ok(m) if owned_by(&m, owner) => Ok(()),
        _ => Err(refuse(
            "what the agent writes does not arrive in its worktree as the server's user",
        )),
    }
}
