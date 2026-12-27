//! `file://` URIs and paths (RFC 8089, `SPEC-0042` v31 behaviour 49). The system is a parameter, so
//! the form of Windows is tested on every build.

use std::path::{Path, PathBuf};

/// The URI of the absolute `path`: everything but the unreserved characters and `/` is
/// percent-encoded. On Windows `C:\a` is `file:///C%3A/a` and `\\server\share` is
/// `file://server/share`, with or without the prefix `\\?\` of a resolved path.
pub(crate) fn uri_of(path: &Path, windows: bool) -> String {
    let text = path.to_string_lossy();
    let mut out = String::from("file://");
    if windows {
        encode(&windows_uri_path(&text), &mut out);
    } else {
        encode(&text, &mut out);
    }
    out
}

fn encode(text: &str, out: &mut String) {
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
}

/// What follows `file://` for a Windows path, not encoded yet.
fn windows_uri_path(text: &str) -> String {
    let (network, rest) = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        (true, rest)
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        (false, rest)
    } else if let Some(rest) = text.strip_prefix(r"\\") {
        (true, rest)
    } else {
        (false, text)
    };
    let rest = rest.replace('\\', "/");
    if network {
        rest
    } else {
        format!("/{}", upper_drive(&rest))
    }
}

/// `c:/a` → `C:/a`: servers write the drive in either case, one file is one path here.
fn upper_drive(path: &str) -> String {
    let mut out = path.to_owned();
    if out.as_bytes().get(1) == Some(&b':') {
        out[..1].make_ascii_uppercase();
    }
    out
}

/// The path of a `file://` URI, percent-decoded; repeated separators and `.` components are
/// dropped, so one file is one path. On Windows it has the form `canonicalize` gives
/// (`\\?\C:\a`), which is the form of the project folder it is compared with.
pub(crate) fn path_of(uri: &str, windows: bool) -> Option<PathBuf> {
    let text = decode(uri.strip_prefix("file://")?)?;
    if !windows {
        return Some(PathBuf::from(text).components().collect());
    }
    let network = !text.starts_with('/');
    let parts: Vec<&str> = text
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let rest = upper_drive(&parts.join(r"\"));
    Some(PathBuf::from(if network {
        format!(r"\\?\UNC\{rest}")
    } else if rest.len() == 2 {
        format!(r"\\?\{rest}\")
    } else {
        format!(r"\\?\{rest}")
    }))
}

fn decode(rest: &str) -> Option<String> {
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = rest
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// `uri` as Ferris IDEA writes it. A Windows server names the file it was given as
/// `file:///C%3A/a` in its own spelling (`file:///c:/a`), and answers are matched by the URI.
/// Elsewhere there is one spelling and `uri` stays as it is.
pub(crate) fn as_sent(uri: &str, windows: bool) -> Option<String> {
    let own = windows.then(|| path_of(uri, true)).flatten()?;
    let own = uri_of(&own, true);
    (own != uri).then_some(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0042 AK-56: a Windows path becomes a URI servers read, and comes back as the form the
    /// project folder has.
    #[test]
    fn windows_paths_and_uris() {
        for (path, uri, back) in [
            (
                r"\\?\C:\work\a b\ü.rs",
                "file:///C%3A/work/a%20b/%C3%BC.rs",
                r"\\?\C:\work\a b\ü.rs",
            ),
            (
                r"c:\work\x.rs",
                "file:///C%3A/work/x.rs",
                r"\\?\C:\work\x.rs",
            ),
            (
                r"C:\work/sub/x.rs",
                "file:///C%3A/work/sub/x.rs",
                r"\\?\C:\work\sub\x.rs",
            ),
            (r"\\?\C:\", "file:///C%3A/", r"\\?\C:\"),
            (
                r"\\?\UNC\server\share\x",
                "file://server/share/x",
                r"\\?\UNC\server\share\x",
            ),
            (
                r"\\server\share\x",
                "file://server/share/x",
                r"\\?\UNC\server\share\x",
            ),
        ] {
            assert_eq!(uri_of(Path::new(path), true), uri);
            assert_eq!(path_of(uri, true).unwrap(), Path::new(back), "{uri}");
        }
    }

    /// SPEC-0042 AK-56: the spellings servers use for one file are one path and one URI.
    #[test]
    fn windows_spellings_are_one_file() {
        let own = "file:///C%3A/work/x.rs";
        for uri in [
            "file:///c:/work/x.rs",
            "file:///c%3A/work//./x.rs",
            "file:///C:/work/x.rs",
        ] {
            assert_eq!(path_of(uri, true).unwrap(), Path::new(r"\\?\C:\work\x.rs"));
            assert_eq!(as_sent(uri, true).as_deref(), Some(own));
            assert_eq!(as_sent(uri, false), None);
        }
        assert_eq!(as_sent(own, true), None);
        assert_eq!(as_sent("jdt://contents/x", true), None);
    }

    /// SPEC-0042 AK-56: paths of Unix are what they were; a backslash there is part of a name.
    #[test]
    fn unix_paths_and_uris() {
        let path = Path::new("/tmp/a b/ü#1\\.c");
        let uri = "file:///tmp/a%20b/%C3%BC%231%5C.c";
        assert_eq!(uri_of(path, false), uri);
        assert_eq!(path_of(uri, false).unwrap(), path);
        assert_eq!(
            path_of("file:///r//./f.rb", false).unwrap(),
            Path::new("/r/f.rb")
        );
    }
}
