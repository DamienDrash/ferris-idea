//! The project's files for a page (`SPEC-0395` behaviours 6 to 10): decided on the real path, read through the
//! folder the kernel opened, never following a link in between.

use std::path::{Component, Path, PathBuf};

use ferris_idea_core::beneath::Entry;
use ferris_idea_plugins::secret_family;

use crate::rules::PROJECT;

/// The largest file a page gets.
pub const MAX_FILE: u64 = 32 * 1024 * 1024;

/// Why a page does not get a file. The page sees a missing file every time; the reason is for the preview's log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The address is not one of a file below the project.
    #[error("not the address of a file of the project")]
    Address,
    /// There is no such file.
    #[error("no such file")]
    Missing,
    /// The real place is outside the project.
    #[error("outside the project")]
    Outside,
    /// A hidden file or folder.
    #[error("hidden file or folder")]
    Hidden,
    /// A name on the list of files that hold secrets.
    #[error("may hold secrets")]
    Secret,
    /// A folder, a device, a pipe or a file with a second name elsewhere.
    #[error("not a file of its own")]
    NotAFile,
    /// Over [`MAX_FILE`].
    #[error("too large")]
    TooLarge,
}

/// The path below the project that `address` names, as the page wrote it, or why it names none.
pub fn path_of(address: &str) -> Result<PathBuf, Refusal> {
    let path = address.strip_prefix(PROJECT).ok_or(Refusal::Address)?;
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(b) = rest.next() {
        if b != b'%' {
            bytes.push(b);
            continue;
        }
        let hex = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16));
        let (Some(high), Some(low)) = (hex(rest.next()), hex(rest.next())) else {
            return Err(Refusal::Address);
        };
        let b = u8::try_from(high * 16 + low).map_err(|_| Refusal::Address)?;
        // An encoded separator or dot is only ever written to hide one.
        if matches!(b, b'/' | b'\\' | b'.') {
            return Err(Refusal::Address);
        }
        bytes.push(b);
    }
    let text = String::from_utf8(bytes).map_err(|_| Refusal::Address)?;
    if text.is_empty() || text.contains('\\') || text.chars().any(char::is_control) {
        return Err(Refusal::Address);
    }
    if text.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err(Refusal::Address);
    }
    let path = PathBuf::from(text);
    if path.components().all(|c| matches!(c, Component::Normal(_))) {
        Ok(path)
    } else {
        Err(Refusal::Address)
    }
}

/// Refuses names that a page never gets, by the names alone.
fn name_allowed(relative: &Path) -> Result<(), Refusal> {
    let text = relative.to_string_lossy().replace('\\', "/");
    if text.split('/').any(|part| part.starts_with('.')) {
        return Err(Refusal::Hidden);
    }
    if secret_family(&text).is_some() {
        return Err(Refusal::Secret);
    }
    Ok(())
}

/// The real place below `root` (itself resolved) that `relative` names, links looked up once.
pub fn real_place(root: &Path, relative: &Path) -> Result<PathBuf, Refusal> {
    name_allowed(relative)?;
    let real = root
        .join(relative)
        .canonicalize()
        .map_err(|_| Refusal::Missing)?;
    let place = real.strip_prefix(root).map_err(|_| Refusal::Outside)?;
    name_allowed(place)?;
    Ok(place.to_path_buf())
}

/// The bytes of the file at the real place `place` below `root`. A link put there since is not followed.
pub fn read(root: &Path, place: &Path) -> Result<Vec<u8>, Refusal> {
    let refused = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => Refusal::Missing,
        std::io::ErrorKind::FileTooLarge => Refusal::TooLarge,
        _ => Refusal::NotAFile,
    };
    let entry = Entry::inside(root, place, false).map_err(refused)?;
    let (meta, bytes) = entry.read(MAX_FILE).map_err(refused)?;
    #[cfg(unix)]
    let names = std::os::unix::fs::MetadataExt::nlink(&meta);
    #[cfg(not(unix))]
    let names = 1;
    if !meta.is_file() || names != 1 {
        return Err(Refusal::NotAFile);
    }
    Ok(bytes)
}

/// The type of a file by its ending, from a fixed list (behaviour 9); anything else is bytes the engine does not run.
pub fn kind_of(path: &Path) -> &'static str {
    let ending = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ending.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "xhtml" => "application/xhtml+xml",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" | "cjs" => "text/javascript; charset=utf-8",
        "json" | "map" | "webmanifest" => "application/json; charset=utf-8",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        "xml" => "text/xml; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// `SPEC-0395` AK-5. Every way has its control: the same bytes under a plain name are read.
    #[test]
    fn nothing_but_plain_files_of_the_project_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let (root, outside) = (base.join("project"), base.join("outside"));
        for d in [&root.join("sub"), &root.join(".git"), &outside] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(outside.join("s.txt"), "OUT").unwrap();
        for f in [
            "ok.txt",
            "my file.txt",
            "sub/ü.txt",
            ".env",
            ".git/config",
            "server.key",
        ] {
            std::fs::write(root.join(f), "IN").unwrap();
        }
        symlink(outside.join("s.txt"), root.join("link.txt")).unwrap();
        symlink(&outside, root.join("linkdir")).unwrap();
        symlink(root.join(".env"), root.join("notes.txt")).unwrap();
        symlink(root.join("ok.txt"), root.join("inside.txt")).unwrap();
        std::fs::hard_link(outside.join("s.txt"), root.join("hard.txt")).unwrap();
        let get = |path: &str| {
            let place = real_place(&root, &path_of(&format!("{PROJECT}{path}"))?)?;
            read(&root, &place)
        };
        for own in [
            "ok.txt",
            "ok.txt?v=1#x",
            "my%20file.txt",
            "sub/%C3%BC.txt",
            "inside.txt",
        ] {
            assert_eq!(get(own).as_deref(), Ok(&b"IN"[..]), "{own}");
        }
        use Refusal::*;
        for (way, why) in [
            ("../outside/s.txt", Address),
            ("sub/../ok.txt", Address),
            ("%2e%2e/outside/s.txt", Address),
            ("%252e%252e/outside/s.txt", Missing),
            ("..%2foutside%2fs.txt", Address),
            ("sub%5c..%5cok.txt", Address),
            ("..\\outside\\s.txt", Address),
            ("/etc/hosts", Address),
            ("ok.txt%00.html", Address),
            ("ok.txt%", Address),
            ("ok.txt%zz", Address),
            ("", Address),
            ("sub//ü.txt", Address),
            ("link.txt", Outside),
            ("linkdir/s.txt", Outside),
            ("hard.txt", NotAFile),
            ("sub", NotAFile),
            (".env", Hidden),
            (".ENV", Hidden),
            ("%2eenv", Address),
            ("notes.txt", Hidden),
            (".git/config", Hidden),
            ("server.key", Secret),
            ("SERVER.KEY", Secret),
            ("none.txt", Missing),
        ] {
            assert_eq!(get(way), Err(why), "{way}");
        }
        for other in [
            "file:///etc/hosts",
            "ferris-preview://other/ok.txt",
            "http://project/ok.txt",
        ] {
            assert_eq!(path_of(other), Err(Address), "{other}");
        }
    }

    /// `SPEC-0395` AK-5: a link put in the place of the checked file, or of its folder, is not followed.
    #[test]
    fn a_link_put_there_after_the_check_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();
        std::fs::create_dir(root.join("hidden")).unwrap();
        for f in ["sub/a.txt", "hidden/a.txt", ".env"] {
            std::fs::write(root.join(f), f).unwrap();
        }
        let place = real_place(&root, Path::new("sub/a.txt")).unwrap();
        assert_eq!(read(&root, &place).unwrap(), b"sub/a.txt");
        std::fs::remove_file(root.join("sub/a.txt")).unwrap();
        symlink(root.join(".env"), root.join("sub/a.txt")).unwrap();
        assert!(read(&root, &place).is_err());
        std::fs::remove_file(root.join("sub/a.txt")).unwrap();
        std::fs::remove_dir(root.join("sub")).unwrap();
        symlink(root.join("hidden"), root.join("sub")).unwrap();
        assert!(read(&root, &place).is_err());
    }

    #[test]
    fn a_type_comes_from_the_list_or_is_bytes() {
        assert_eq!(kind_of(Path::new("A.HTML")), "text/html; charset=utf-8");
        assert_eq!(kind_of(Path::new("x.exe")), "application/octet-stream");
        assert_eq!(kind_of(Path::new("noend")), "application/octet-stream");
    }
}
