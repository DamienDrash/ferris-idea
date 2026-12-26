//! Finding the file a program's name stands for (`SPEC-0047` v8 behaviour 19, ADR-0036 rule 3.4).
//!
//! On Unix the name is the file. On Windows it is not: `cargo` is `cargo.exe` and `npm` is
//! `npm.cmd`, beside a file `npm` that Windows cannot start. The rules take the system as a
//! parameter, so those of Windows are tested on every build.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::verbatim::{for_program, for_program_windows};

/// What Windows starts as a program of its own. `PATHEXT` may name more (`.JS`, `.VBS`); those are
/// documents another program opens and are left out.
const STARTABLE: [&str; 4] = ["com", "exe", "bat", "cmd"];

/// How a system finds programs.
#[derive(Debug, Clone)]
pub struct Rules {
    windows: bool,
    /// Extensions in the order they are tried, without the dot; empty on Unix.
    extensions: Vec<String>,
}

impl Rules {
    /// Those of this system, with its `PATHEXT`.
    pub fn here() -> Self {
        Self::new(cfg!(windows), std::env::var_os("PATHEXT").as_deref())
    }

    /// Those of Windows or of Unix, with the value of `PATHEXT`.
    pub fn new(windows: bool, pathext: Option<&OsStr>) -> Self {
        let mut extensions = Vec::new();
        if windows {
            let named = pathext.map(|p| p.to_string_lossy().to_lowercase());
            extensions = named
                .iter()
                .flat_map(|p| p.split(';'))
                .filter_map(|e| e.trim().strip_prefix('.'))
                .filter(|e| STARTABLE.contains(e))
                .map(str::to_owned)
                .collect();
            if extensions.is_empty() {
                extensions = STARTABLE.map(str::to_owned).to_vec();
            }
        }
        Self {
            windows,
            extensions,
        }
    }

    /// Whether `program` names a place and not only a program.
    fn has_folder(&self, program: &str) -> bool {
        program.contains('/') || (self.windows && program.contains(['\\', ':']))
    }

    /// The files `program` may stand for, in the order they are tried. Without an extension Windows
    /// can start, the file of just that name is none of them there.
    pub fn files(&self, program: &Path) -> Vec<PathBuf> {
        let known = |e: &OsStr| {
            STARTABLE
                .iter()
                .any(|s| e.to_string_lossy().eq_ignore_ascii_case(s))
        };
        if !self.windows || program.extension().is_some_and(known) {
            return vec![program.to_owned()];
        }
        self.extensions
            .iter()
            .map(|e| {
                let mut name = program.as_os_str().to_owned();
                name.push(".");
                name.push(e);
                PathBuf::from(name)
            })
            .collect()
    }

    /// A word of a command line as programs take it: on Windows [`for_program_windows`].
    fn word<'a>(&self, word: &'a str) -> Cow<'a, str> {
        if self.windows {
            for_program_windows(word).into()
        } else {
            word.into()
        }
    }

    /// The files `program` may be in `folders`, in the order they are tried. On Windows a relative
    /// folder is passed over: it would be looked up in the project.
    pub fn places<'a>(
        &'a self,
        folders: impl IntoIterator<Item = PathBuf> + 'a,
        program: &'a str,
    ) -> impl Iterator<Item = PathBuf> + 'a {
        folders
            .into_iter()
            .filter(|dir| !self.windows || dir.is_absolute())
            .flat_map(move |dir| self.files(&dir.join(program)))
    }

    /// The file that starts for `program` of a command run in `cwd`: the named one, seen from
    /// `cwd`, or the first in `folders` that `runnable` accepts.
    pub fn resolve(
        &self,
        program: &str,
        cwd: &Path,
        folders: impl IntoIterator<Item = PathBuf>,
        runnable: impl Fn(&Path) -> bool,
    ) -> Option<PathBuf> {
        let program = &*self.word(program);
        if self.has_folder(program) {
            let files = self.files(&cwd.join(program));
            return files.into_iter().find(|p| runnable(p));
        }
        self.places(folders, program).find(|p| runnable(p))
    }

    /// What to start for `program`. On Unix the name as given: the system finds it, and the program
    /// sees the name it was called by. On Windows the file of [`Self::resolve`], because the system
    /// finds only `.exe` files by themselves; the name as given when there is none, so the error
    /// names it.
    pub fn to_start(
        &self,
        program: &str,
        cwd: &Path,
        folders: impl IntoIterator<Item = PathBuf>,
    ) -> OsString {
        if !self.windows {
            return program.into();
        }
        let found = self.resolve(program, cwd, folders, Path::is_file);
        let file = found.map_or_else(|| program.into(), PathBuf::into_os_string);
        file.to_str()
            .map(|text| self.word(text).into_owned().into())
            .unwrap_or(file)
    }

    /// The folder to start a program in. On Windows without the prefix `\\?\` that
    /// `canonicalize` puts before every path: `cmd.exe`, and with it every `.cmd` and `.bat` file,
    /// does not take such a folder and works in the Windows folder instead. Kept where the path
    /// needs it: more than 247 characters, a part that ends with a dot or a space. A network path
    /// becomes `\\server\share`, which Git and PowerShell take.
    pub fn working_folder(&self, folder: &Path) -> PathBuf {
        let plain = folder
            .to_str()
            .map(|f| self.word(f))
            .filter(|f| f.len() <= 247);
        plain.map_or_else(|| folder.to_owned(), |f| PathBuf::from(&*f))
    }
}

/// `program` ready to start in `folder`: the one way a program, with its name and its folder as
/// paths of this process, is handed to the system. A bare name is looked up by the system.
pub fn command(program: impl AsRef<OsStr>, folder: &Path) -> Command {
    let mut command = Command::new(for_program(Path::new(program.as_ref())));
    command.current_dir(Rules::here().working_folder(folder));
    command
}

/// `program` in the folders of `paths` (a `PATH` value), by the rules of this system.
pub fn find_in(paths: &OsStr, program: &str) -> Option<PathBuf> {
    Rules::here()
        .places(std::env::split_paths(paths), program)
        .find(|p| p.is_file())
}

/// `program` in the folders of this process's `PATH`, by the rules of this system.
pub fn find(program: &str) -> Option<PathBuf> {
    find_in(&std::env::var_os("PATH")?, program)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> Rules {
        Rules::new(true, Some(OsStr::new(".COM;.EXE;.BAT;.CMD;.VBS;.JS")))
    }

    fn names(files: &[PathBuf]) -> Vec<String> {
        files.iter().map(|p| p.display().to_string()).collect()
    }

    /// SPEC-0047 AK-18: names get the extensions Windows starts, in the order of `PATHEXT`.
    #[test]
    fn windows_tries_the_extensions_it_can_start() {
        let r = windows();
        let all = ["npm.com", "npm.exe", "npm.bat", "npm.cmd"];
        assert_eq!(names(&r.files(Path::new("npm"))), all);
        assert_eq!(names(&r.files(Path::new("Tool.EXE"))), ["Tool.EXE"]);
        // A dot in the name is no extension of a program.
        assert_eq!(
            r.files(Path::new("python3.12"))[1],
            Path::new("python3.12.exe")
        );
        let own = Rules::new(true, Some(OsStr::new(".CMD;.PY; .EXE")));
        assert_eq!(names(&own.files(Path::new("x"))), ["x.cmd", "x.exe"]);
        for nothing in [None, Some(OsStr::new("")), Some(OsStr::new(".VBS"))] {
            assert_eq!(
                names(&Rules::new(true, nothing).files(Path::new("npm"))),
                all
            );
        }
        let unix = Rules::new(false, Some(OsStr::new(".EXE")));
        assert_eq!(names(&unix.files(Path::new("npm"))), ["npm"]);
    }

    /// SPEC-0047 AK-18: the shell script beside `npm.cmd` is not taken, a wrapper named with its
    /// folder is found, a relative folder of `PATH` is not searched, and the check before a start
    /// and the start name the same file.
    #[test]
    fn windows_finds_what_it_can_start() {
        let base = std::env::temp_dir().join(format!("ferris-idea-program-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for f in [
            "bin/npm",
            "bin/npm.cmd",
            "bin/cargo.exe",
            "gradlew",
            "gradlew.bat",
            "only",
        ] {
            std::fs::write(base.join(f), "").unwrap();
        }
        let r = windows();
        let find = |p: &str| r.resolve(p, &base, [bin.clone()], Path::is_file);
        assert_eq!(find("npm"), Some(bin.join("npm.cmd")));
        assert_eq!(find("cargo"), Some(bin.join("cargo.exe")));
        assert_eq!(find("./gradlew"), Some(base.join("./gradlew.bat")));
        assert_eq!(find("./only"), None);
        assert_eq!(find("gradlew"), None, "the project folder is not searched");
        assert_eq!(r.places([PathBuf::from("bin")], "npm").count(), 0);
        assert_eq!(r.to_start("npm", &base, [bin.clone()]), bin.join("npm.cmd"));
        assert_eq!(r.to_start("gone", &base, [bin.clone()]), "gone");
        // An environment named with `${workspace}/…` below a folder with the prefix.
        let mixed = |p: &str| {
            r.resolve(p, &base, [], |f| {
                f.ends_with(r"C:\proj\.venv\Scripts\python.exe")
            })
        };
        assert!(mixed(r"\\?\C:\proj/.venv\Scripts\python.exe").is_some());
        assert_eq!(
            r.to_start(r"\\?\C:\proj/.venv\gone.exe", &base, []),
            r"C:\proj\.venv\gone.exe"
        );
        // Unix: the name stays the name, and the file of that name is the program.
        let unix = Rules::new(false, None);
        assert_eq!(unix.to_start("npm", &base, [bin.clone()]), "npm");
        let found = unix.resolve("npm", &base, [bin.clone()], Path::is_file);
        assert_eq!(found, Some(bin.join("npm")));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// SPEC-0047 AK-18: a program does not start in a folder `cmd.exe` refuses.
    #[test]
    fn windows_starts_programs_in_a_plain_folder() {
        let r = windows();
        let plain = |s: &str| r.working_folder(Path::new(s)).display().to_string();
        assert_eq!(plain(r"\\?\C:\work\shop"), r"C:\work\shop");
        assert_eq!(plain(r"\\?\C:\"), r"C:\");
        assert_eq!(plain(r"\\?\C:\work/shop"), r"C:\work\shop");
        assert_eq!(plain(r"\\?\UNC\server\share"), r"\\server\share");
        let long = format!(r"\\?\C:\{}", "a".repeat(250));
        for kept in [r"C:\work", r"\\?\C:\odd.\x", long.as_str()] {
            assert_eq!(plain(kept), kept);
        }
        let unix = Rules::new(false, None);
        let odd = Path::new(r"\\?\C:\work");
        assert_eq!(unix.working_folder(odd), odd);
    }
}
