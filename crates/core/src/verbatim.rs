//! Paths without Windows' verbatim prefix `\\?\` where they mean the same without it (`SPEC-0207`
//! v2 behaviour 3b). `canonicalize` gives every path on Windows with the prefix; `cmd.exe` refuses
//! such a working folder and people do not write paths that way. The prefix stays where only it
//! reaches the path (long paths, names Windows would change).

use std::path::{Path, PathBuf};

/// `path` without the verbatim prefix on Windows when it means the same without it; on other
/// systems and otherwise `path` itself. For what is shown or given to a program, never for
/// comparing paths.
pub fn simplified(path: &Path) -> PathBuf {
    if cfg!(windows)
        && let Some(s) = path.to_str()
        && let Some(short) = simplified_windows(s)
    {
        return PathBuf::from(short);
    }
    path.to_path_buf()
}

/// `path` as text for people and JSON answers, as they write it: without the verbatim prefix. No
/// path of another system starts with it, so the rule is the same everywhere. Never the path that
/// is opened, compared or trusted.
pub fn shown(path: &Path) -> String {
    for_program_windows(&path.display().to_string())
}

/// `path` as another program takes it, for its name, an argument, a variable or its folder: on
/// Windows [`simplified`], and a path put together with `/` becomes one Windows can open
/// (`SPEC-0047` v8 behaviour 19); on other systems `path` itself. Never for comparing paths.
pub fn for_program(path: &Path) -> PathBuf {
    match path.to_str() {
        Some(text) if cfg!(windows) => for_program_windows(text).into(),
        _ => path.to_path_buf(),
    }
}

/// [`for_program`] for a word of a command line; what is no path with the prefix stays as it is.
pub fn word_for_program(word: &str) -> String {
    if cfg!(windows) {
        for_program_windows(word)
    } else {
        word.to_owned()
    }
}

/// `path`, relative to a project, as answers name it: with `/` on every system (`SPEC-0031` v7
/// behaviour 13). On Unix a `\` is a character of a name and stays.
pub fn relative_text(path: &Path) -> String {
    relative_text_for(path, cfg!(windows))
}

fn relative_text_for(path: &Path, windows: bool) -> String {
    let text = path.to_string_lossy();
    if windows {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

/// `path` as a line of an `ssh` configuration names it: on Windows without the verbatim prefix and
/// with `/`, which `ssh` opens there and never reads as its escape character, as it does `\`
/// (`SPEC-0121` v8 behaviour 1b).
pub fn for_ssh_config(path: &str, windows: bool) -> String {
    if windows {
        for_program_windows(path).replace('\\', "/")
    } else {
        path.to_owned()
    }
}

/// The Windows rule of [`for_program`] on text, whatever this build is. After the prefix `/` is a
/// character of a name, which no file can have, and `.`, `..` and `//` are names too: a path that
/// has a `/` there was put together from two, so its parts are read as in a path without the
/// prefix. Text without the prefix is not touched.
pub fn for_program_windows(text: &str) -> String {
    let path = text.replace('/', "\\");
    let Some(rest) = path.strip_prefix("\\\\?\\") else {
        return text.to_owned();
    };
    if path == text {
        return simplified_windows(text).unwrap_or(path);
    }
    // The drive, or `UNC`, server and share: `..` does not leave them.
    let fixed = if rest.to_ascii_uppercase().starts_with("UNC\\") {
        3
    } else {
        1
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('\\') {
        match part {
            "" | "." => {}
            ".." => parts.truncate(parts.len().saturating_sub(1).max(fixed)),
            name => parts.push(name),
        }
    }
    let end = if parts.len() == 1 || rest.ends_with('\\') {
        "\\"
    } else {
        ""
    };
    let path = format!("\\\\?\\{}{end}", parts.join("\\"));
    simplified_windows(&path).unwrap_or(path)
}

/// The Windows rule of [`simplified`] on text, whatever this build is: `\\?\C:\…` becomes `C:\…`
/// and `\\?\UNC\server\share\…` becomes `\\server\share\…` when the result is shorter than 260
/// characters and has no part Windows would read differently without the prefix (`.`, `..`, an
/// empty part, a trailing dot or space, a device name, `<>:"|?*`, `/` or a control character).
/// `None` when the path has no such prefix or must keep it.
pub fn simplified_windows(path: &str) -> Option<String> {
    let rest = path.strip_prefix("\\\\?\\")?;
    let (short, parts) = if let Some(unc) = rest
        .strip_prefix("UNC\\")
        .or_else(|| rest.strip_prefix("unc\\"))
    {
        let mut it = unc.splitn(3, '\\');
        let (server, share) = (it.next()?, it.next()?);
        if [server, share].iter().any(|p| !plain_part(p)) {
            return None;
        }
        (format!("\\\\{unc}"), it.next().unwrap_or(""))
    } else {
        let b = rest.as_bytes();
        if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' {
            return None;
        }
        match b.get(2) {
            None => (format!("{rest}\\"), ""),
            Some(b'\\') => (rest.to_owned(), &rest[3..]),
            Some(_) => return None,
        }
    };
    // A trailing separator is no part of its own.
    let parts = parts.strip_suffix('\\').unwrap_or(parts);
    if !parts.is_empty() && !parts.split('\\').all(plain_part) {
        return None;
    }
    (short.chars().count() < 260).then_some(short)
}

/// Whether `part` means the same with and without the prefix.
fn plain_part(part: &str) -> bool {
    if part.is_empty() || part == "." || part == ".." || part.ends_with(['.', ' ']) {
        return false;
    }
    if part
        .chars()
        .any(|c| c.is_control() || "<>:\"|?*/".contains(c))
    {
        return false;
    }
    let stem = part.split('.').next().unwrap_or(part).trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    let device = matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((upper.starts_with("COM") || upper.starts_with("LPT"))
        && upper.chars().count() == 4
        && upper
            .chars()
            .nth(3)
            .is_some_and(|c| matches!(c, '1'..='9' | '¹' | '²' | '³')));
    !device
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0031 AK-14.
    #[test]
    fn answers_name_relative_paths_with_slashes() {
        let path = Path::new("src\\one.rs");
        assert_eq!(relative_text_for(path, true), "src/one.rs");
        assert_eq!(relative_text_for(path, false), "src\\one.rs");
        assert_eq!(
            relative_text(&Path::new("src").join("one.rs")),
            "src/one.rs"
        );
    }

    #[test]
    fn drive_and_unc_paths_lose_the_prefix() {
        for (long, short) in [
            ("\\\\?\\C:\\src\\probe", "C:\\src\\probe"),
            ("\\\\?\\c:\\", "c:\\"),
            ("\\\\?\\D:", "D:\\"),
            ("\\\\?\\C:\\Users\\me\\a b\\", "C:\\Users\\me\\a b\\"),
            ("\\\\?\\UNC\\server\\share", "\\\\server\\share"),
            (
                "\\\\?\\UNC\\server\\share\\x\\y.txt",
                "\\\\server\\share\\x\\y.txt",
            ),
        ] {
            assert_eq!(simplified_windows(long).as_deref(), Some(short), "{long}");
        }
    }

    #[test]
    fn paths_that_need_the_prefix_keep_it() {
        let long = format!("\\\\?\\C:\\{}", "a\\".repeat(130));
        for p in [
            "C:\\src",
            "\\\\server\\share",
            "\\\\?\\Volume{0b1c}\\x",
            "\\\\?\\C:relative",
            "\\\\?\\C:\\a\\..\\b",
            "\\\\?\\C:\\a\\.\\b",
            "\\\\?\\C:\\a\\\\b",
            "\\\\?\\C:\\name.",
            "\\\\?\\C:\\name \\x",
            "\\\\?\\C:\\dir\\con",
            "\\\\?\\C:\\dir\\NUL.txt",
            "\\\\?\\C:\\dir\\com1",
            "\\\\?\\C:\\dir\\LPT²",
            "\\\\?\\C:\\a:b",
            "\\\\?\\C:\\a/b",
            "\\\\?\\C:\\a?b",
            "\\\\?\\UNC\\server",
            long.as_str(),
        ] {
            assert_eq!(simplified_windows(p), None, "{p}");
        }
        // Not device names: longer stems.
        assert!(simplified_windows("\\\\?\\C:\\console\\com10\\nul1").is_some());
    }

    /// SPEC-0047 AK-18: a path put together with `/` reaches a program as one Windows can open.
    #[test]
    fn mixed_separators_become_a_path_for_programs() {
        for (mixed, plain) in [
            (
                "\\\\?\\C:\\src\\proj/.venv\\Scripts\\python.exe",
                "C:\\src\\proj\\.venv\\Scripts\\python.exe",
            ),
            ("\\\\?\\C:\\src\\proj", "C:\\src\\proj"),
            ("\\\\?\\C:\\src\\proj/", "C:\\src\\proj\\"),
            ("\\\\?\\C:\\src//a/./b/../c", "C:\\src\\a\\c"),
            ("\\\\?\\C:\\src/../../..", "C:\\"),
            ("//?/C:/src/proj", "C:\\src\\proj"),
            (
                "\\\\?\\UNC\\server\\share\\a/../../../b",
                "\\\\server\\share\\b",
            ),
            // The prefix stays where only it reaches the file, the separators are right.
            ("\\\\?\\C:\\odd.\\a/b", "\\\\?\\C:\\odd.\\a\\b"),
            // Everything else is left as it was written.
            ("C:/src/a", "C:/src/a"),
            ("--out=x/y", "--out=x/y"),
            ("https://example.org/?q", "https://example.org/?q"),
            ("", ""),
        ] {
            assert_eq!(for_program_windows(mixed), plain, "{mixed}");
        }
        let long = format!("\\\\?\\C:\\{}/x", "a\\".repeat(130));
        let kept = for_program_windows(&long);
        assert!(kept.starts_with("\\\\?\\C:\\a") && kept.ends_with("\\a\\x"));
        assert!(!kept.contains('/'));
    }

    #[test]
    fn other_systems_keep_every_path() {
        if !cfg!(windows) {
            let p = Path::new("\\\\?\\C:\\src");
            assert_eq!(simplified(p), p);
            assert_eq!(shown(Path::new("/home/me/src")), "/home/me/src");
            assert_eq!(for_program(p), p);
            assert_eq!(word_for_program("\\\\?\\C:\\a/b"), "\\\\?\\C:\\a/b");
        }
    }
}
