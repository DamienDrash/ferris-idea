//! What the tests of web IDE workspaces share: the session a server hands over (`SPEC-0386`).

#![allow(dead_code)] // each test file uses a part

use std::path::{Path, PathBuf};

use ferris_idea_containers::devcontainer::session::{Backend, Inner};

/// The version line the fake engine's workspaces answer.
pub const VERSION: &str = "ferris-idea-serve 9.9.9 (test)";

/// The id of the tests' server.
pub const SERVER: &str = "0123456789abcdef0123456789abcdef";

/// The user tests act as: this one, or an ordinary one when they run as root.
fn owner(own: &Path) -> (u32, u32) {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(own).unwrap();
    if m.uid() == 0 {
        (1000, 1000)
    } else {
        (m.uid(), m.gid())
    }
}

/// Gives a project folder to that user.
pub fn own(project: &Path) {
    let (uid, gid) = owner(project);
    std::os::unix::fs::chown(project, Some(uid), Some(gid)).unwrap();
}

/// The session of a server whose build is a small file.
pub fn inner() -> Inner {
    inner_in(&PathBuf::from(env!("CARGO_TARGET_TMPDIR")))
}

/// [`inner`] with the build kept in `tmp`, which a real engine can mount: a script that says its
/// version and else sends its input back.
pub fn inner_in(tmp: &Path) -> Inner {
    let id = (std::process::id(), std::thread::current().id());
    let program = tmp.join(format!("program-{id:?}"));
    let script =
        format!("#!/bin/sh\n[ \"$1\" = --version ] && echo '{VERSION}' && exit\nexec cat\n");
    std::fs::write(&program, script).unwrap();
    let backend = Backend::keep(&tmp.join("runtime"), &program, VERSION).unwrap();
    let owner = owner(&program);
    std::fs::remove_file(&program).unwrap();
    Inner {
        backend,
        server: SERVER.into(),
        owner,
        vcpus: 2,
        memory_mib: 4096,
        max_hours: 12,
    }
}
