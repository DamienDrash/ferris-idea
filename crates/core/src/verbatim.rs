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

/// [`simplified`] as text, for JSON answers.
pub fn shown(path: &Path) -> String {
    simplified(path).display().to_string()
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

    #[test]
    fn other_systems_keep_every_path() {
        if !cfg!(windows) {
            let p = Path::new("\\\\?\\C:\\src");
            assert_eq!(simplified(p), p);
            assert_eq!(shown(Path::new("/home/me/src")), "/home/me/src");
        }
    }
}
