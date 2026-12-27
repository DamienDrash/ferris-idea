//! Local copies of remote files for editing (behaviour 4): every opened file has one place in the
//! user's cache folder, so the editor, highlighting and local history work on it, and saving
//! sends it back.

use std::path::{Path, PathBuf};

use ferris_idea_session::paths::windows_name_problem;

use crate::ssh::SshTarget;

/// The user's cache folder for Ferris IDEA (`$XDG_CACHE_HOME`, else `~/Library/Caches` on macOS,
/// else `~/.cache`).
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CACHE_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir).join("ferris-idea");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    if cfg!(target_os = "macos") {
        home.join("Library/Caches/ferris-idea")
    } else {
        home.join(".cache/ferris-idea")
    }
}

/// Folder name of a host: the alias (with the port when one is set), other characters as `_`.
pub fn host_folder(target: &SshTarget) -> String {
    let mut name: String = target
        .host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._@-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if let Some(port) = target.port {
        name.push_str(&format!("_{port}"));
    }
    name
}

/// Where the copy of absolute remote `path` on `target` lives under `base`; `None` for a path
/// that is not absolute, goes up with `..` or has a name this system would read as another place.
/// The host's path follows the POSIX rules whatever this system is.
pub fn mirror_path(base: &Path, target: &SshTarget, path: &str) -> Option<PathBuf> {
    let folder = host_folder(target);
    let mut out = base.join("remote");
    out.extend(local_names(&folder, path, cfg!(windows))?);
    Some(out)
}

/// The folders and the file below `remote` for `path` of the host with the folder `host`. On
/// Windows a name with `\` or `:`, a device name and one that ends with a dot or a space are
/// refused (`SPEC-0121` v8 behaviour 4): each would write to another file than its own.
fn local_names<'a>(host: &'a str, path: &'a str, windows: bool) -> Option<Vec<&'a str>> {
    let mut names = vec![host];
    let parts = path.strip_prefix('/')?.split('/');
    names.extend(parts.filter(|p| !matches!(*p, "" | ".")));
    let stays = |n: &&str| {
        !matches!(*n, "" | "." | "..")
            && !n.contains('\0')
            && !(windows && (n.contains('\\') || windows_name_problem(n).is_some()))
    };
    names.iter().all(stays).then_some(names)
}

/// Joins remote folder `dir` and `name` with `/`.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// The parent of remote path `path` (`/` stays `/`).
pub fn parent(path: &str) -> String {
    match path.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) | None => "/".into(),
        Some((p, _)) => p.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_have_one_place_per_host_and_path() {
        let mut t = SshTarget::new("me@dev box");
        let base = Path::new("/c");
        assert_eq!(
            mirror_path(base, &t, "/srv/app/main.rs").unwrap(),
            Path::new("/c/remote/me@dev_box/srv/app/main.rs")
        );
        t.port = Some(2222);
        assert_eq!(host_folder(&t), "me@dev_box_2222");
        assert!(mirror_path(base, &t, "srv/x").is_none());
        assert!(mirror_path(base, &t, "/srv/../etc/passwd").is_none());
        assert!(mirror_path(base, &SshTarget::new(".."), "/x").is_none());
        assert_eq!(join("/srv", "a"), "/srv/a");
        assert_eq!(join("/", "a"), "/a");
        assert_eq!(parent("/srv/app/"), "/srv");
        assert_eq!(parent("/srv"), "/");
        assert_eq!(parent("/"), "/");
    }

    /// SPEC-0121 AK-12: the rules of both systems on every build.
    #[test]
    fn paths_of_the_host_are_read_by_posix_rules_and_stay_in_the_mirror() {
        for windows in [true, false] {
            assert_eq!(
                local_names("dev", "/srv//app/./main.rs", windows).unwrap(),
                ["dev", "srv", "app", "main.rs"]
            );
            for bad in ["", "srv/x", "C:/x", "\\srv\\x", "/a/../b", "/..", "/a\0b"] {
                assert!(local_names("dev", bad, windows).is_none(), "{bad:?}");
            }
        }
        let names = r"a\b|..\..\x|C:|a:b|NUL|aux.c|com1|a.|.. |...|a |a?";
        for name in names.split('|') {
            for path in [format!("/{name}"), format!("/srv/{name}/x")] {
                assert!(local_names("dev", &path, true).is_none(), "{path}");
                assert!(local_names("dev", &path, false).is_some(), "{path}");
            }
        }
        assert!(local_names("nul", "/x", true).is_none());
        assert!(local_names("nul", "/x", false).is_some());
    }
}
