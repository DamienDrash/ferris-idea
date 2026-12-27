//! `usage/running.json`, the list of workspaces that run (SPEC-0386 behaviour 71): written before a
//! container starts and read when the server starts again. A list that cannot be read is an error with
//! its reason, never an empty list: what ran is then unknown, not nothing.

use std::{collections::BTreeSet, fs, io, path::Path};

use serde::{Deserialize, Serialize};

/// The largest list read; the server runs at most 16 workspaces with 8 agents each.
const MAX_BYTES: u64 = 256 * 1024;
const VERSION: u32 = 1;

/// One workspace whose container exists or may exist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The random id its container, gateway and network carry.
    pub id: String,
    /// The project's name.
    pub project: String,
    /// The person who started it, to whom its use is charged.
    pub starter: String,
    /// The server's build that started it.
    pub build: String,
    /// Allocated vCPUs.
    pub vcpus: u64,
    /// Allocated memory in MiB.
    pub memory_mib: u64,
    /// When it was started, in Unix seconds.
    pub started: u64,
    /// Up to when its use is charged.
    pub charged: u64,
    /// The socket of the engine it was made on; empty in a list of a version that did not say it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub engine: String,
}

/// One AI agent's container that exists or may exist (behaviour 67i).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentEntry {
    /// The random id its container, gateway, network and volume carry.
    pub id: String,
    /// The project whose workspace it belongs to.
    pub project: String,
    /// Its definition in the server's file.
    pub agent: String,
    /// The person who started it, to whom its use is charged.
    pub starter: String,
    /// Allocated vCPUs.
    pub vcpus: u64,
    /// Allocated memory in MiB.
    pub memory_mib: u64,
    /// When it was started, in Unix seconds.
    pub started: u64,
    /// Up to when its use is charged.
    pub charged: u64,
}

/// What the list holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// The workspaces.
    pub workspaces: Vec<Entry>,
    /// Their agents.
    pub agents: Vec<AgentEntry>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    version: u32,
    workspaces: Vec<Entry>,
    /// Left out where there is none, as the version before this one wrote it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    agents: Vec<AgentEntry>,
}

/// Reads the list. No file is an empty list, as at the first start; anything unreadable, open to
/// others, incomplete or impossible at `now` is an error.
pub fn load(path: &Path, now: u64) -> Result<Running, String> {
    let Some(bytes) = read(path, MAX_BYTES)? else {
        return Ok(Running::default());
    };
    // The parser's own message could repeat what the file holds; the place is enough.
    let list: List = serde_json::from_slice(&bytes)
        .map_err(|e| format!("is damaged at line {}, column {}", e.line(), e.column()))?;
    if list.version != VERSION {
        return Err(format!("has the unknown version {}", list.version));
    }
    let (mut ids, mut projects) = (BTreeSet::new(), BTreeSet::new());
    for e in &list.workspaces {
        let named = [&e.id, &e.project, &e.starter, &e.build]
            .iter()
            .all(|s| !s.is_empty());
        let possible = e.vcpus > 0 && e.memory_mib > 0 && e.started > 0;
        if !named || !possible || e.charged < e.started || e.charged > now {
            return Err("holds an impossible entry".into());
        }
        if !ids.insert(&e.id) || !projects.insert(&e.project) {
            return Err("names a workspace twice".into());
        }
    }
    for a in &list.agents {
        let named = [&a.id, &a.agent, &a.starter].iter().all(|s| !s.is_empty());
        let possible = a.vcpus > 0 && a.memory_mib > 0 && a.started > 0;
        if !named || !possible || a.charged < a.started || a.charged > now {
            return Err("holds an impossible entry".into());
        }
        if !projects.contains(&a.project) {
            return Err("names an agent without its workspace".into());
        }
        if !ids.insert(&a.id) {
            return Err("names an agent twice".into());
        }
    }
    Ok(Running {
        workspaces: list.workspaces,
        agents: list.agents,
    })
}

/// Replaces the list in one step, owner-only. After an error the old list is still there, whole.
pub fn save(path: &Path, workspaces: &[&Entry], agents: &[AgentEntry]) -> Result<(), String> {
    let list = List {
        version: VERSION,
        workspaces: workspaces.iter().map(|e| (*e).clone()).collect(),
        agents: agents.to_vec(),
    };
    replace(
        path,
        &serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?,
    )
}

/// The bytes of an owner-only file of at most `max` bytes; `None` when there is none.
pub(crate) fn read(path: &Path, max: u64) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot be read: {}", e.kind())),
        Ok(meta) if !meta.is_file() => return Err("is not a regular file".into()),
        Ok(meta) if meta.len() > max => {
            return Err(format!("is larger than {} KiB", max >> 10));
        }
        Ok(_) => crate::selfhost::owner_only_file(path)?,
    }
    let bytes = fs::read(path).map_err(|e| format!("cannot be read: {}", e.kind()))?;
    Ok(Some(bytes))
}

/// Replaces `path` in one step, owner-only. After an error the old file is still there, whole.
pub(crate) fn replace(path: &Path, text: &[u8]) -> Result<(), String> {
    let new = path.with_extension("json.new");
    let written = write_new(&new, text).and_then(|()| {
        fs::rename(&new, path)?;
        // The new name itself must survive a power cut.
        fs::File::open(path.parent().unwrap_or(Path::new(".")))?.sync_all()
    });
    written.map_err(|e| format!("cannot be written: {}", e.kind()))
}

#[cfg(unix)]
fn write_new(new: &Path, text: &[u8]) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    // What a server that died here left behind, or a link: never written through.
    match fs::remove_file(new) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(new)?;
    file.write_all(text)?;
    file.sync_all()
}

#[cfg(not(unix))]
fn write_new(_: &Path, _: &[u8]) -> io::Result<()> {
    Err(io::Error::other("self-hosting needs a Unix host"))
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    fn entry(id: &str, project: &str) -> Entry {
        Entry {
            id: id.into(),
            project: project.into(),
            starter: "ada".into(),
            build: "1.0".into(),
            vcpus: 2,
            memory_mib: 4096,
            started: 100,
            charged: 160,
            engine: "/run/docker.sock".into(),
        }
    }

    /// SPEC-0386 AK-28 (list): written owner-only in one step, over what a dead server left.
    #[test]
    fn the_list_is_replaced_in_one_step_and_owner_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("running.json");
        assert_eq!(load(&path, 200), Ok(Running::default()), "the first start");
        let outside = dir.path().join("outside");
        fs::write(&outside, "keep").unwrap();
        symlink(&outside, dir.path().join("running.json.new")).unwrap();
        let (a, b) = (entry("1", "a"), entry("2", "b"));
        save(&path, &[&a, &b], &[]).unwrap();
        assert_eq!(load(&path, 160).unwrap().workspaces, [a.clone(), b]);
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(fs::read_to_string(&outside).unwrap(), "keep");
        assert!(!dir.path().join("running.json.new").exists());
        // A write that fails leaves the old list whole.
        fs::create_dir(dir.path().join("running.json.new")).unwrap();
        assert!(save(&path, &[], &[]).is_err());
        assert_eq!(load(&path, 200).unwrap().workspaces.len(), 2);
    }

    /// SPEC-0386 AK-28 (list): a damaged list is an error with its reason, never "nothing runs".
    #[test]
    fn a_damaged_list_is_never_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("running.json");
        save(&path, &[&entry("1", "a")], &[]).unwrap();
        let good = fs::read_to_string(&path).unwrap();
        for (bad, why) in [
            (String::new(), "is damaged"),
            (good[..good.len() / 2].to_owned(), "is damaged"),
            ("{}".into(), "is damaged"),
            (good.replace("\"starter\"", "\"owner\""), "is damaged"),
            (
                good.replace("\"version\": 1", "\"version\": 2"),
                "version 2",
            ),
            (good.replace("\"ada\"", "\"\""), "impossible"),
            (good.replace("\"vcpus\": 2", "\"vcpus\": 0"), "impossible"),
            (good.replace("160", "99"), "impossible"),
            (good.replace("160", "201"), "impossible"),
        ] {
            assert_ne!(bad, good);
            fs::write(&path, &bad).unwrap();
            let e = load(&path, 200).expect_err(why);
            assert!(e.contains(why) && !e.contains("ada"), "{e}");
        }
        for twice in [entry("1", "b"), entry("2", "a")] {
            save(&path, &[&entry("1", "a"), &twice], &[]).unwrap();
            assert!(load(&path, 200).unwrap_err().contains("twice"));
        }
        fs::write(&path, " ".repeat(MAX_BYTES as usize + 1)).unwrap();
        assert!(load(&path, 200).unwrap_err().contains("larger"));
        save(&path, &[], &[]).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        assert!(load(&path, 200).unwrap_err().contains("owner-only"));
        fs::rename(&path, dir.path().join("real")).unwrap();
        symlink(dir.path().join("real"), &path).unwrap();
        assert!(load(&path, 200).unwrap_err().contains("regular"));
    }

    /// SPEC-0386 AK-35 (behaviour 67i): the list names each agent with its workspace, and one without
    /// it, twice or impossible is a damaged list.
    #[test]
    fn an_agent_is_listed_with_its_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("running.json");
        let one = AgentEntry {
            id: "7".into(),
            project: "a".into(),
            agent: "claude".into(),
            starter: "ada".into(),
            vcpus: 1,
            memory_mib: 1024,
            started: 100,
            charged: 160,
        };
        let a = entry("1", "a");
        save(&path, &[&a], std::slice::from_ref(&one)).unwrap();
        let read = load(&path, 160).unwrap();
        assert_eq!(
            (read.workspaces, read.agents),
            (vec![a.clone()], vec![one.clone()])
        );
        let change = |f: &dyn Fn(&mut AgentEntry)| {
            let mut bad = one.clone();
            f(&mut bad);
            bad
        };
        for (bad, why) in [
            (vec![change(&|b| b.project = "b".into())], "without"),
            (vec![change(&|b| b.id = "1".into())], "twice"),
            (vec![one.clone(), one.clone()], "twice"),
            (vec![change(&|b| b.starter = String::new())], "impossible"),
            (vec![change(&|b| b.memory_mib = 0)], "impossible"),
            (vec![change(&|b| b.charged = 99)], "impossible"),
            (vec![change(&|b| b.charged = 161)], "impossible"),
        ] {
            save(&path, &[&a], &bad).unwrap();
            let e = load(&path, 160).expect_err(why);
            assert!(e.contains(why), "{e}");
        }
    }
}
