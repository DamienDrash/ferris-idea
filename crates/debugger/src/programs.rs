//! How this crate finds and starts programs of its own accord (`SPEC-0039` v11 behaviour 6a): the
//! search for adapters, the adapters themselves and the system's tools. The debugged program is
//! not one of them: it starts in the folder its launch names.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A folder without project content, as language servers get it in safe mode (`SPEC-0278`
/// behaviour 9a).
fn neutral_folder() -> PathBuf {
    if cfg!(windows) {
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from)
    } else {
        PathBuf::from("/")
    }
}

/// Where the system keeps the tools this crate asks for by name (`ps`, `xcrun`).
const SYSTEM: [&str; 4] = ["/bin", "/usr/bin", "/usr/sbin", "/sbin"];

/// Where programs may come from.
#[derive(Debug, Clone, Default)]
pub struct Programs {
    /// A project whose own programs are left out.
    without: Option<PathBuf>,
}

impl Programs {
    /// The programs of the search path; those inside `project` only when it is trusted.
    pub fn for_project(project: &Path) -> Self {
        if ferris_idea_core::trust::allows_project_code(project) {
            Self::default()
        } else {
            Self::without(project)
        }
    }

    /// The programs of the search path outside `project`.
    pub fn without(project: &Path) -> Self {
        Self {
            without: Some(project.to_owned()),
        }
    }

    /// Whether `path` may be used: named in full and not of the project left out.
    fn allows(&self, path: &Path) -> bool {
        path.is_absolute()
            && self.without.as_ref().is_none_or(|project| {
                let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
                !path.starts_with(project) && !real(path).starts_with(real(project))
            })
    }

    /// `program` on the search path. An empty or relative entry means the current folder and is
    /// passed over.
    pub fn find(&self, program: &str) -> Option<PathBuf> {
        let folders: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH")?)
            .filter(|dir| self.allows(dir))
            .collect();
        ferris_idea_core::program_path::Rules::here()
            .places(folders, program)
            .find(|file| startable(file) && self.allows(file))
    }

    /// `program`, a name or a path, ready to start in a folder without project content.
    pub fn command(&self, program: &str) -> io::Result<Command> {
        let named = program.contains('/') || (cfg!(windows) && program.contains(['\\', ':']));
        let file = if named {
            std::path::absolute(program)?
        } else {
            self.find(program).ok_or(io::ErrorKind::NotFound)?
        };
        let mut command = ferris_idea_core::program_path::command(file, &neutral_folder());
        // What the program starts or imports by name follows the same rule.
        if self.without.is_some() {
            for name in ["PATH", "PYTHONPATH"] {
                match std::env::var_os(name).map(|list| self.allowed(&list)) {
                    Some(list) if list.is_empty() => command.env_remove(name),
                    Some(list) => command.env(name, list),
                    None => &mut command,
                };
            }
        }
        Ok(command)
    }

    /// The entries of the path list `list` that may be used.
    fn allowed(&self, list: &OsStr) -> OsString {
        std::env::join_paths(std::env::split_paths(list).filter(|dir| self.allows(dir)))
            .unwrap_or_default()
    }
}

/// A tool of the system: from the system's own folders, else from the search path.
pub(crate) fn system(tool: &str) -> io::Result<Command> {
    let own = SYSTEM.iter().map(|dir| Path::new(dir).join(tool));
    match own.into_iter().find(|file| cfg!(unix) && startable(file)) {
        Some(file) => Programs::default().command(&file.to_string_lossy()),
        None => Programs::default().command(tool),
    }
}

/// Makes `command` look up names in the system's folders before the search path.
pub(crate) fn system_first(command: &mut Command) {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let all = SYSTEM
        .iter()
        .map(PathBuf::from)
        .chain(std::env::split_paths(&path).filter(|dir| dir.is_absolute()));
    if let Ok(all) = std::env::join_paths(all) {
        command.env("PATH", all);
    }
    command.current_dir(neutral_folder());
}

/// Whether the system starts `file`. A Windows app alias can be started but not opened, so there
/// its entry is enough.
fn startable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        std::fs::symlink_metadata(file).is_ok_and(|m| !m.is_dir())
    }
}
