//! Git's own files are nobody's documents (`SPEC-0386` v3.18 behaviour 63): who may not run a program
//! cannot write what decides which program Git starts, by any path that leads there.

use std::{
    io,
    path::{Component, Path, PathBuf},
};

use ferris_idea_core::beneath::{Folder, Kind};

use crate::{
    backend::Right,
    docs::SetChange,
    paths,
    rpc::{ErrorCode, RpcError},
};

/// The rights that run a program by themselves; a session with one of them is not kept from anything.
pub const RUNS: [Right; 3] = [Right::Run, Right::Debug, Right::Agents];

/// What a repository's settings name as its own beside `.git`: for the folder of a working tree, places
/// below or outside it.
pub type Places = Box<dyn Fn(&Path) -> Vec<PathBuf> + Send + Sync>;

/// Folders within each other below which a folder is not moved or deleted: it was not looked through.
const DEEP: usize = 512;

/// Whether the change of `path` below `root` (canonical) is refused; `whole` when a folder there goes with
/// everything in it. A path that cannot be looked up is left to the change itself, which looks it up too.
pub fn check(
    root: &Path,
    path: &str,
    whole: bool,
    places: Option<&Places>,
) -> Result<(), RpcError> {
    let Ok(at) = paths::resolve(root, path) else {
        return Ok(());
    };
    let rel = at.strip_prefix(root).unwrap_or(&at);
    // The name asked for counts as well as the place it leads to.
    let named = [rel, Path::new(path)];
    let is_git = named.iter().any(|p| p.components().any(is_dot_git));
    let is_head = named.iter().any(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("HEAD"))
    });
    if is_git || is_head || named_by_settings(root, &at, whole, places) {
        return Err(refused(path));
    }
    if whole && at.is_dir() {
        let holds = Folder::root(root)
            .and_then(|f| f.below(rel))
            .and_then(|f| holds_git(&f, 0));
        match holds {
            Ok(false) => {}
            Ok(true) => return Err(refused(path)),
            Err(e) => return Err(RpcError::new(ErrorCode::Conflict, format!("{path}: {e}"))),
        }
    }
    Ok(())
}

/// [`check`] for every change of a set, which happen one after another. Where a move took a link along,
/// nobody can say yet where a later change below it leads, so there is none in the same set.
pub fn check_set(
    root: &Path,
    changes: &[SetChange],
    places: Option<&Places>,
) -> Result<(), RpcError> {
    let mut moved: Vec<&Path> = Vec::new();
    for change in changes {
        let (path, whole) = match change {
            // It names the file as it was before the set.
            SetChange::Edit { path, .. } => {
                check(root, path, false, places)?;
                continue;
            }
            SetChange::Create { path, .. } => (path, false),
            SetChange::Rename { from, .. } => (from, true),
            SetChange::Delete { path } => (path, true),
        };
        let mut named = vec![(path, whole)];
        if let SetChange::Rename { to, .. } = change {
            named.push((to, false));
        }
        for (path, whole) in named {
            check(root, path, whole, places)?;
            let plain = Path::new(path);
            if moved.iter().any(|m| plain != *m && plain.starts_with(m)) {
                return Err(RpcError::new(
                    ErrorCode::NotGranted,
                    format!("not granted: {path} lies in what the same change set moves"),
                )
                .hint("move it first, and change what is in it after that"));
            }
        }
        if let SetChange::Rename { to, .. } = change {
            moved.push(Path::new(to));
        }
    }
    Ok(())
}

fn refused(path: &str) -> RpcError {
    RpcError::new(
        ErrorCode::NotGranted,
        format!("not granted: {path} is or holds one of Git's own files, which can start programs"),
    )
    .hint("someone who may run programs can change it")
}

fn is_dot_git(c: Component<'_>) -> bool {
    matches!(c, Component::Normal(n) if n.eq_ignore_ascii_case(".git"))
}

/// Whether a repository between `root` and `at` names `at`, a folder around it or, with `whole`, something
/// in it. Compared without regard to case, since the disk may not tell two spellings apart.
fn named_by_settings(root: &Path, at: &Path, whole: bool, places: Option<&Places>) -> bool {
    let Some(places) = places else {
        return false;
    };
    let folded = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let at_folded = folded(at);
    at.ancestors()
        .take_while(|dir| dir.starts_with(root))
        .filter(|dir| dir.join(".git").symlink_metadata().is_ok())
        .flat_map(places)
        .any(|p| {
            let p = folded(&p);
            at_folded.starts_with(&p) || (whole && p.starts_with(&at_folded))
        })
}

fn holds_git(folder: &Folder, depth: usize) -> io::Result<bool> {
    if depth > DEEP {
        return Err(io::Error::other("too many folders within each other"));
    }
    for (name, kind) in folder.entries()? {
        if name.eq_ignore_ascii_case(".git")
            || (kind == Kind::Folder && holds_git(&folder.below(Path::new(&name))?, depth + 1)?)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of the test `name`, removed at the end.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let name = format!("gitfiles-{name}-{}", std::process::id());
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

    /// SPEC-0386 AK-24 v3.18: no spelling, link or move reaches Git's files, and everything else stays free.
    #[test]
    fn no_path_leads_to_gits_own_files() {
        let dir = Scratch::new("paths");
        let root = dir.0.clone();
        for d in [".git/hooks", "src/deep", "vendor/lib/.git", ".husky", "a/b"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        #[cfg(unix)]
        for (to, link) in [(".git", "src/link"), ("../.git/hooks", "src/up")] {
            let to = if link == "src/link" {
                root.join(to)
            } else {
                to.into()
            };
            std::os::unix::fs::symlink(to, root.join(link)).unwrap();
        }
        let places: Places = Box::new(|d: &Path| vec![d.join(".husky"), d.join("a/b/shared.inc")]);
        let check = |path: &str, whole| check(&root, path, whole, Some(&places));
        for path in [
            ".git",
            ".git/config",
            ".GIT/hooks/pre-commit",
            "src/.git",
            "src/deep/.Git/config",
            "vendor/lib/.git/config",
            "HEAD",
            "src/HEAD",
            "src/head",
            ".husky/pre-commit",
            ".Husky/new",
            "a/b/shared.inc",
        ] {
            let e = check(path, false).expect_err(path);
            assert_eq!(e.code, ErrorCode::NotGranted, "{path}: {e}");
        }
        #[cfg(unix)]
        for path in ["src/link", "src/link/config", "src/up/pre-commit"] {
            assert!(check(path, false).is_err(), "{path}");
        }
        for path in ["vendor", "vendor/lib", "a", "a/b", "."] {
            assert!(check(path, true).is_err(), "{path}");
        }
        assert!(check("vendor", false).is_ok());
        for path in [
            "src/a.rs",
            ".gitignore",
            ".github/x.yml",
            "src/HEAD.md",
            "a/b/c",
            "git/x",
        ] {
            assert!(check(path, false).is_ok(), "{path}");
            assert!(check(path, true).is_ok(), "{path}");
        }
        assert!(check("src/deep", true).is_ok());
    }

    /// A move takes a link along whose new place no check has seen.
    #[test]
    fn a_set_changes_nothing_below_what_it_moves() {
        let dir = Scratch::new("sets");
        let rename = |from: &str, to: &str| SetChange::Rename {
            from: from.into(),
            to: to.into(),
        };
        let create = |path: &str| SetChange::Create {
            path: path.into(),
            dir: false,
            text: None,
            blob: None,
        };
        std::fs::create_dir_all(dir.0.join("p")).unwrap();
        let check = |set: &[SetChange]| check_set(&dir.0, set, None);
        assert!(check(&[rename("p", "q"), create("q/link/config")]).is_err());
        assert!(check(&[rename("p", "q"), rename("a", "q/link/config")]).is_err());
        assert!(check(&[create("p/x"), rename("p", "q"), create("qq/x")]).is_ok());
        assert!(check(&[create("p/.git/x")]).is_err());
    }
}
