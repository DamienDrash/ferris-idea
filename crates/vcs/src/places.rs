//! What a repository's settings name as its own beside `.git` (`SPEC-0386` v3.18 behaviour 63).

use std::path::{Component, Path, PathBuf};

use ferris_idea_core::beneath;

/// A settings file of a repository is not larger.
const MAX_CONFIG: u64 = 1 << 20;
/// Settings files that include each other, as deep as Git follows them.
const DEEP: usize = 10;

/// For the working tree `dir`: its Git folder and common folder when they lie elsewhere, the folder of its
/// hooks, and the settings files it includes. An absolute path in the settings may have been written where the
/// project has another place (a container), so the end of it counts below `dir` as well. What cannot be read
/// could name anything: then it is `dir` itself.
pub fn own_places(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if collect(dir, &mut found).is_none() {
        found.push(dir.to_owned());
    }
    let real: Vec<_> = found.iter().filter_map(|p| p.canonicalize().ok()).collect();
    found.extend(real);
    found
}

fn collect(dir: &Path, found: &mut Vec<PathBuf>) -> Option<()> {
    let git = dir.join(".git");
    let mut folders = vec![git.clone()];
    if git.is_file() {
        let text = read(&git)??;
        let named = text.strip_prefix("gitdir:")?.trim();
        folders = places(dir, dir, named);
        found.extend(folders.iter().cloned());
    }
    for folder in folders.clone() {
        if let Some(common) = read(&folder.join("commondir"))? {
            let common = places(dir, &folder, common.trim());
            found.extend(common.iter().cloned());
            folders.extend(common);
        }
    }
    for folder in folders {
        for name in ["config", "config.worktree"] {
            settings(dir, &folder.join(name), 0, found)?;
        }
    }
    Some(())
}

fn settings(dir: &Path, file: &Path, depth: usize, found: &mut Vec<PathBuf>) -> Option<()> {
    let Some(text) = read(file)? else {
        return Some(());
    };
    if depth > DEEP {
        return None;
    }
    let config = gix::config::File::from_bytes_no_includes(
        text.as_bytes(),
        gix::config::file::Metadata::api(),
        gix::config::file::init::Options::default(),
    )
    .ok()?;
    for hooks in config.raw_values("core.hooksPath").unwrap_or_default() {
        found.extend(places(dir, dir, &hooks.to_string()));
    }
    let from = file.parent()?;
    for section in ["include", "includeIf"] {
        for s in config.sections_by_name(section).into_iter().flatten() {
            for path in s.body().values("path") {
                for file in places(dir, from, &path.to_string()) {
                    found.push(file.clone());
                    settings(dir, &file, depth + 1, found)?;
                }
            }
        }
    }
    Some(())
}

/// The text of `file`, `Some(None)` when there is none; `None` when it is there and cannot be read.
fn read(file: &Path) -> Option<Option<String>> {
    match beneath::read_regular(file, MAX_CONFIG) {
        Ok(bytes) => Some(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(_) if file.symlink_metadata().is_err() => Some(None),
        Err(_) => None,
    }
}

/// Where `path`, written relative to `from`, may lie; a path of the person's home folder is none of the project.
fn places(dir: &Path, from: &Path, path: &str) -> Vec<PathBuf> {
    if path.is_empty() || path.starts_with('~') {
        return Vec::new();
    }
    let path = Path::new(path);
    let mut all = vec![plain(&from.join(path))];
    if path.is_absolute() && !path.starts_with(dir) {
        let parts: Vec<_> = path.components().skip(1).collect();
        all.extend(
            (0..parts.len()).map(|i| plain(&dir.join(parts[i..].iter().collect::<PathBuf>()))),
        );
    }
    all
}

/// `path` without `.` and `..`.
fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of the test `name`, removed at the end.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let name = format!("places-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir.canonicalize().unwrap())
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn world(name: &str, files: &[(&str, &str)]) -> (Scratch, PathBuf) {
        let dir = Scratch::new(name);
        let root = dir.0.clone();
        for (name, text) in files {
            let file = root.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        (dir, root)
    }

    #[test]
    fn hooks_and_included_settings_are_the_repositorys_own() {
        let (_dir, root) = world(
            "hooks",
            &[
                (
                    ".git/config",
                    "[core]\n\thooksPath = .husky/_\n[include]\n\tpath = ../shared.inc\n\
                 [includeIf \"gitdir:/x/\"]\n\tpath = /workspaces/demo/tools/other.inc\n",
                ),
                ("shared.inc", "[core]\n\thookspath = ./b/../hooks\n"),
            ],
        );
        let found = own_places(&root);
        for place in [".husky/_", "shared.inc", "hooks", "tools/other.inc"] {
            assert!(found.contains(&root.join(place)), "{place}: {found:?}");
        }
        assert!(!found.contains(&root));
        let (_dir, root) = world("plain", &[(".git/config", "[core]\n\tbare = false\n")]);
        assert_eq!(own_places(&root), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_folders_a_git_file_names_are_the_repositorys_own() {
        let (_dir, root) = world(
            "file",
            &[
                ("wt/.git", "gitdir: ../store/worktrees/wt\n"),
                ("store/worktrees/wt/commondir", "../..\n"),
                ("store/config", "[core]\n\thooksPath = myhooks\n"),
            ],
        );
        let found = own_places(&root.join("wt"));
        for place in ["store/worktrees/wt", "store", "wt/myhooks"] {
            assert!(found.contains(&root.join(place)), "{place}: {found:?}");
        }
    }

    #[test]
    fn settings_that_cannot_be_read_could_name_anything() {
        let (_dir, root) = world("broken", &[(".git/config", "[core\nhooksPath")]);
        assert_eq!(own_places(&root)[0], root);
        let (_dir, root) = world("itself", &[(".git/config", "[include]\n\tpath = config\n")]);
        assert!(own_places(&root).contains(&root), "includes itself");
        std::fs::write(root.join(".git/config"), vec![b'#'; 2 << 20]).unwrap();
        assert_eq!(own_places(&root)[0], root);
    }
}
