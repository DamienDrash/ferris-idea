//! Paths stay in the project (`SPEC-0317` behaviour 18, `ADR-0025` T5, SEC-14): every path on the
//! wire is relative to the project folder; `..`, absolute paths and links that leave the folder
//! are refused in both directions.

use std::path::{Component, Path, PathBuf};

use crate::rpc::{ErrorCode, RpcError};

/// The naming rules of the file system this process writes to, beyond staying in the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameRules {
    /// Any name without `/` and NUL.
    Unix,
    /// Windows refuses or silently changes some names (`SPEC-0317` behaviour 18a).
    Windows,
}

/// The rules of this build's own system.
const LOCAL_RULES: NameRules = if cfg!(windows) {
    NameRules::Windows
} else {
    NameRules::Unix
};

/// Device names Windows reserves in every folder, with or without an extension.
const WINDOWS_DEVICES: &[&str] = &[
    "CON",
    "PRN",
    "AUX",
    "NUL",
    "CONIN$",
    "CONOUT$",
    "COM1",
    "COM2",
    "COM3",
    "COM4",
    "COM5",
    "COM6",
    "COM7",
    "COM8",
    "COM9",
    "COM\u{b9}",
    "COM\u{b2}",
    "COM\u{b3}",
    "LPT1",
    "LPT2",
    "LPT3",
    "LPT4",
    "LPT5",
    "LPT6",
    "LPT7",
    "LPT8",
    "LPT9",
    "LPT\u{b9}",
    "LPT\u{b2}",
    "LPT\u{b3}",
];

/// Why Windows cannot hold `name` as one file of that name, if it cannot: a `:` names an
/// alternate data stream of another file, a trailing dot or space is dropped (so the name aliases
/// another file), and device names open the device instead of a file.
pub fn windows_name_problem(name: &str) -> Option<&'static str> {
    if name
        .chars()
        .any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c < ' ')
    {
        return Some(
            "has a character Windows does not allow in a name (`<>:\"|?*` or a control character; `:` would write a hidden data stream)",
        );
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Some(
            "ends with a dot or a space, which Windows drops, so it would name another file",
        );
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    if WINDOWS_DEVICES
        .iter()
        .any(|d| d.to_lowercase() == stem.to_lowercase())
    {
        return Some("is a device name Windows reserves (`CON`, `NUL`, `COM1` and the like)");
    }
    None
}

/// Checks the form of a path from the other side: relative, no `..`, no empty or `.` tricks that
/// leave the folder; on Windows also no name Windows would refuse or change (behaviour 18a).
/// Returns it in `/`-separated form.
pub fn check_relative(path: &str) -> Result<String, RpcError> {
    check_relative_for(path, LOCAL_RULES)
}

fn check_relative_for(path: &str, rules: NameRules) -> Result<String, RpcError> {
    let refuse = |why: &str| {
        RpcError::new(ErrorCode::Invalid, format!("path {path:?} {why}"))
            .hint("paths are relative to the project folder and stay inside it")
    };
    if path.is_empty() || path.contains('\0') {
        return Err(refuse("is empty or has a NUL byte"));
    }
    let p = Path::new(path);
    if p.is_absolute() || path.starts_with('/') || path.starts_with('\\') {
        return Err(refuse("is absolute"));
    }
    let mut parts = Vec::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => {
                let name = s.to_string_lossy().into_owned();
                if rules == NameRules::Windows
                    && let Some(why) = windows_name_problem(&name)
                {
                    return Err(refuse(why));
                }
                parts.push(name);
            }
            Component::CurDir => {}
            Component::ParentDir => return Err(refuse("leaves the project folder (`..`)")),
            Component::RootDir | Component::Prefix(_) => return Err(refuse("is absolute")),
        }
    }
    if parts.is_empty() {
        return Ok(".".into());
    }
    Ok(parts.join("/"))
}

/// The file under `root` (canonical) for a relative `path` from the window; links leaving the
/// folder are refused. A path that does not exist yet is checked through its nearest existing
/// parent.
pub fn resolve(root: &Path, path: &str) -> Result<PathBuf, RpcError> {
    let rel = check_relative(path)?;
    let full = if rel == "." {
        root.to_path_buf()
    } else {
        root.join(&rel)
    };
    // The nearest existing ancestor, resolved through links, must stay inside the root.
    let mut probe = full.as_path();
    let mut rest = Vec::new();
    loop {
        match std::fs::canonicalize(probe) {
            Ok(real) => {
                if !real.starts_with(root) {
                    return Err(RpcError::new(
                        ErrorCode::Invalid,
                        format!("path {path:?} is a link that leaves the project folder"),
                    ));
                }
                let mut out = real;
                for r in rest.iter().rev() {
                    out.push(r);
                }
                return Ok(out);
            }
            Err(_) => {
                let Some(name) = probe.file_name() else {
                    return Err(RpcError::new(
                        ErrorCode::Invalid,
                        "path outside the project",
                    ));
                };
                rest.push(name.to_os_string());
                probe = match probe.parent() {
                    Some(p) => p,
                    None => return Err(RpcError::new(ErrorCode::Invalid, "path outside")),
                };
            }
        }
    }
}

/// The relative wire form of `full` under `root`.
pub fn relative(root: &Path, full: &Path) -> Option<String> {
    let rel = full.strip_prefix(root).ok()?;
    let s = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    Some(if s.is_empty() { ".".into() } else { s })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_leaving_the_folder_are_refused() {
        assert_eq!(check_relative("src/./lib.rs").unwrap(), "src/lib.rs");
        assert_eq!(check_relative(".").unwrap(), ".");
        for bad in ["../x", "a/../../x", "a/..", "/etc/passwd", "", "a\0b"] {
            let e = check_relative(bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::Invalid, "{bad}");
        }
        // Names Windows would refuse or change are fine on Unix (behaviour 18a).
        assert_eq!(
            check_relative_for("b/CON", NameRules::Unix).unwrap(),
            "b/CON"
        );
        // The standard library of a Windows build reads `a:` as a drive whatever the rules.
        let drive = check_relative_for("a:b/CON", NameRules::Unix);
        if cfg!(windows) {
            assert_eq!(drive.unwrap_err().code, ErrorCode::Invalid);
        } else {
            assert_eq!(drive.unwrap(), "a:b/CON");
        }
        let dir = std::env::temp_dir().join(format!("ferris-idea-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p/src")).unwrap();
        std::fs::create_dir_all(dir.join("outside")).unwrap();
        let root = std::fs::canonicalize(dir.join("p")).unwrap();
        assert_eq!(
            resolve(&root, "src/new/file.rs").unwrap(),
            root.join("src/new/file.rs")
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("outside"), root.join("out")).unwrap();
            std::os::unix::fs::symlink(root.join("src"), root.join("in")).unwrap();
            assert!(resolve(&root, "out/secret").is_err());
            assert!(resolve(&root, "out").is_err());
            assert_eq!(resolve(&root, "in/a.rs").unwrap(), root.join("src/a.rs"));
        }
        assert_eq!(relative(&root, &root.join("src/a.rs")).unwrap(), "src/a.rs");
        assert_eq!(relative(&root, &root).unwrap(), ".");
        assert!(relative(&root, &dir).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn names_windows_refuses_or_changes_are_refused_on_windows() {
        let w = |p: &str| check_relative_for(p, NameRules::Windows);
        for bad in [
            "notes.txt:secret",
            "src/notes.txt:secret:$DATA",
            "ab:c/x.rs",
            "CON",
            "src/nul",
            "Aux.txt",
            "com1.log",
            "LPT9",
            "CONIN$",
            "con .txt",
            "COM\u{b9}",
            "src.",
            "src/file.rs ",
            "a/b./c",
            "what?.rs",
            "a*b",
            "pipe|name",
            "quote\"d",
            "<x>",
            "tab\there",
        ] {
            let e = w(bad).unwrap_err();
            assert_eq!(e.code, ErrorCode::Invalid, "{bad}");
        }
        for good in [
            "src/main.rs",
            ".gitignore",
            "console.rs",
            "CONFIG",
            "com10.txt",
            "lpt.rs",
            "nul_handling.rs",
            "my file.txt",
            "a.b.c",
            "src/.hidden/x",
        ] {
            assert!(w(good).is_ok(), "{good}");
        }
        assert_eq!(w("src/./con_test.rs").unwrap(), "src/con_test.rs");
        for bad in ["../x", "/etc/passwd", ""] {
            assert!(w(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn this_build_uses_its_own_systems_rules() {
        assert_eq!(check_relative("x:y").is_err(), cfg!(windows));
        assert_eq!(check_relative("CON").is_err(), cfg!(windows));
    }
}
