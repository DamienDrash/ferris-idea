//! Finds a repository with the working tree `git` would use, or not at all.

use std::path::Path;

use gix::sec::Trust;

use crate::git::{GitError, git};

/// The repository containing `path`.
///
/// Since 0.91 `gix` also asks who owns the folder `core.worktree` names. If that is somebody else
/// (`/tmp`) or the folder is not there, it trusts the repository's settings no longer, forgets
/// `core.worktree` without a word and takes the folder around `.git`: files would be compared with
/// and written to the wrong place. `git` asks for the owner of the repository and of the folder it
/// was found in, and so do we.
pub(crate) fn discover(path: &Path) -> Result<gix::Repository, GitError> {
    let none = |_| GitError::NotARepository(path.display().to_string());
    let mut repo = gix::discover(path).map_err(none)?;
    if is_ignored(&repo) {
        let (found, trust) = gix::discover::upwards(path).map_err(none)?;
        if trust == Trust::Full {
            let (dir, work) = found.into_repository_and_work_tree_directories();
            let options = gix::open::Options::default().with_enforced_trust(Trust::Full);
            repo = gix::open_opts(work.unwrap_or(dir), options).map_err(git)?;
        }
    }
    if is_ignored(&repo) {
        return Err(GitError::Rejected(
            "the repository names another folder for its files (core.worktree), but it belongs to \
             another user, so this setting does not count; nothing was read or changed"
                .into(),
        ));
    }
    Ok(repo)
}

/// The main repository of a linked working tree, or `repo` itself.
pub(crate) fn main_of(repo: &gix::Repository) -> Option<gix::Repository> {
    let main = repo.main_repo().ok()?;
    if is_ignored(&main) {
        return discover(repo.common_dir()).ok();
    }
    Some(main)
}

/// The Git folder of `repo` if `git`, started in the folder with the files, would find none or
/// another one there: with `core.worktree` nothing leads from the files back to the repository.
///
/// `git` does not ask who owns a repository it is given by name, so one that is not trusted is
/// refused. Where `git` finds the repository by itself (a linked working tree and a submodule have a
/// `.git` file for that) it is not named, and `git` asks.
pub(crate) fn to_name(repo: &gix::Repository) -> Result<Option<&Path>, GitError> {
    let Some(work) = repo.workdir() else {
        return Ok(None);
    };
    let own = repo.git_dir();
    let real = |p: &Path| p.canonicalize().ok();
    let found = gix::discover::upwards(work).ok();
    let found = found.map(|(found, _)| found.into_repository_and_work_tree_directories().0);
    if found.is_some_and(|f| f == own || real(&f).is_some_and(|f| Some(f) == real(own))) {
        return Ok(None);
    }
    if repo.git_dir_trust() != Trust::Full {
        return Err(GitError::Rejected(
            "the repository keeps its files in another folder and belongs to another user; Git was \
             not started"
                .into(),
        ));
    }
    Ok(Some(own))
}

/// Whether the repository's own settings name another working tree than the one `repo` uses,
/// because they are not trusted.
pub(crate) fn is_ignored(repo: &gix::Repository) -> bool {
    if repo.git_dir_trust() == Trust::Full {
        return false;
    }
    let real = |p: &Path| p.canonicalize().ok();
    let dir = real(repo.git_dir());
    let config = repo.config_snapshot();
    // A linked working tree does not take the setting of its main repository.
    let own = config.plumbing().string_filter(
        "core.worktree",
        |section: &gix::config::file::Metadata| {
            let file = section.path.as_deref().and_then(real);
            file.zip(dir.as_ref())
                .is_some_and(|(f, dir)| f.starts_with(dir))
        },
    );
    let Some(named) = own else {
        return false;
    };
    let named = gix::path::from_bstring(named)
        .ok()
        .and_then(|named| real(&repo.git_dir().join(named)));
    named.is_none() || named != repo.workdir().and_then(real)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(name: &str, work_tree: Option<&str>) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferris-work-tree-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        gix::init(&dir).unwrap();
        if let Some(folder) = work_tree {
            let file = dir.join(".git/config");
            let text = std::fs::read_to_string(&file).unwrap();
            std::fs::write(file, format!("{text}[core]\n\tworktree = {folder}\n")).unwrap();
        }
        dir
    }

    /// `/` belongs to root and is there on every system the test runs on.
    #[cfg(unix)]
    #[test]
    fn a_work_tree_of_another_owner_is_used_and_not_forgotten() {
        let dir = repository("owner", Some("/"));
        let found = discover(&dir).unwrap();
        assert_eq!(found.workdir(), Some(Path::new("/")));
        assert_eq!(main_of(&found).unwrap().workdir(), Some(Path::new("/")));
        let read = crate::Repo::discover_reading(&dir).unwrap();
        assert_eq!(read.workdir(), Some(Path::new("/")));
        assert!(crate::Repo::open_confined(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_a_trusted_repository_git_would_not_find_is_named() {
        let open = |dir: &Path, trust| {
            let options = gix::open::Options::isolated().with_enforced_trust(trust);
            gix::open_opts(dir, options).unwrap()
        };
        let plain = repository("name-plain", None);
        let inside = repository("name-inside", Some("../sub"));
        std::fs::create_dir(inside.join("sub")).unwrap();
        for dir in [&plain, &inside] {
            for trust in [Trust::Full, Trust::Reduced] {
                assert_eq!(to_name(&open(dir, trust)).unwrap(), None);
            }
        }
        let files = repository("name-files", None);
        let away = repository("name-away", files.to_str());
        let found = open(&away, Trust::Full);
        assert_eq!(found.workdir(), Some(&*files));
        assert_eq!(to_name(&found).unwrap(), Some(&*away.join(".git")));
        // Its settings may count for another reason; the folder is still one of somebody else.
        let mut strange = open(&away, Trust::Reduced);
        strange.set_workdir(files.clone()).unwrap();
        assert!(matches!(to_name(&strange), Err(GitError::Rejected(_))));
        for dir in [plain, inside, files, away] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn settings_that_do_not_count_are_noticed_when_they_name_another_folder() {
        let strange = |dir: &Path| {
            let options = gix::open::Options::isolated().with_enforced_trust(Trust::Reduced);
            gix::open_opts(dir, options).unwrap()
        };
        for (name, work_tree, ignored) in [
            ("plain", None, false),
            ("same", Some(".."), false),
            ("above", Some("../.."), true),
            ("gone", Some("../gone"), true),
        ] {
            let dir = repository(name, work_tree);
            assert_eq!(is_ignored(&strange(&dir)), ignored, "{name}");
            // The repository is ours: its setting counts, also for a folder that is not there.
            let found = discover(&dir).unwrap();
            let named = match name {
                "above" => dir.parent().unwrap().to_owned(),
                "gone" => dir.join("gone"),
                _ => dir.clone(),
            };
            assert_eq!(found.workdir(), Some(&*named), "{name}");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
