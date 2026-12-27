//! The build context of a dev container (`SPEC-0371` v4 behaviours 29–31): the context folder as a
//! ustar archive with `.dockerignore` applied, links kept as links and never followed, special
//! files left out, the Dockerfile always included, and a size limit.

use std::path::{Path, PathBuf};

use ferris_idea_core::beneath::read_regular;
use regex::Regex;

/// Largest build context sent to an engine (behaviour 30).
pub const CONTEXT_LIMIT: u64 = 512 << 20;

/// Largest `.dockerignore`, and Dockerfile outside the context, read.
const MAX_RULES: u64 = 1 << 20;

/// Name of a Dockerfile that lies outside the context, inside the archive (behaviour 29).
pub const OUTSIDE_DOCKERFILE: &str = ".ferris-idea.Dockerfile";

/// Why a build context cannot be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContextError {
    /// Larger than [`CONTEXT_LIMIT`] after `.dockerignore`.
    #[error("the build context is larger than 512 MiB; list large folders in .dockerignore")]
    TooLarge,
    /// A path too long for a ustar header.
    #[error("the path {0} is too long for the build context")]
    NameTooLong(String),
    /// A file could not be read.
    #[error("{0}: {1}")]
    Read(String, String),
}

/// A build context: the archive and the Dockerfile's name inside it.
#[derive(Debug, Clone)]
pub struct Context {
    /// The ustar archive.
    pub tar: Vec<u8>,
    /// The Dockerfile's path inside the archive.
    pub dockerfile: String,
    /// The entries, in archive order (folders end with `/`).
    pub names: Vec<String>,
}

/// One `.dockerignore` rule.
struct Rule {
    pattern: Regex,
    keep: bool,
}

/// The rules of a `.dockerignore` text: `#` comments, `!` exceptions, `*`, `?` and `**`; the last
/// matching rule wins, and a rule that matches a folder matches everything below it.
fn rules(text: &str) -> Vec<Rule> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (keep, l) = match l.strip_prefix('!') {
                Some(rest) => (true, rest.trim()),
                None => (false, l),
            };
            let clean = l.trim_start_matches("./").trim_matches('/');
            if clean.is_empty() {
                return None;
            }
            let mut re = String::from("^");
            let chars: Vec<char> = clean.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                match chars[i] {
                    '*' if chars.get(i + 1) == Some(&'*') => {
                        // `**/` matches any number of folders, a final `**` everything.
                        if chars.get(i + 2) == Some(&'/') {
                            re.push_str("(?:.*/)?");
                            i += 3;
                        } else {
                            re.push_str(".*");
                            i += 2;
                        }
                        continue;
                    }
                    '*' => re.push_str("[^/]*"),
                    '?' => re.push_str("[^/]"),
                    c => re.push_str(&regex::escape(&c.to_string())),
                }
                i += 1;
            }
            re.push_str("(?:/.*)?$");
            Regex::new(&re).ok().map(|pattern| Rule { pattern, keep })
        })
        .collect()
}

fn ignored(rules: &[Rule], path: &str) -> bool {
    rules
        .iter()
        .rev()
        .find(|r| r.pattern.is_match(path))
        .is_some_and(|r| !r.keep)
}

/// Appends one ustar header for `name` (`kind` `0` file, `2` link, `5` folder).
pub(super) fn header(
    out: &mut Vec<u8>,
    name: &str,
    kind: u8,
    mode: u32,
    size: u64,
    link: &str,
) -> Result<(), ContextError> {
    let too_long = || ContextError::NameTooLong(name.to_owned());
    let (prefix, base) = if name.len() <= 100 {
        ("", name)
    } else {
        // Split at a `/` so the prefix fits 155 bytes and the rest 100.
        let cut = name
            .char_indices()
            .filter(|&(i, c)| c == '/' && i <= 155 && name.len() - i - 1 <= 100)
            .map(|(i, _)| i)
            .next_back()
            .ok_or_else(too_long)?;
        (&name[..cut], &name[cut + 1..])
    };
    if link.len() > 100 {
        return Err(too_long());
    }
    let mut h = [0u8; 512];
    h[..base.len()].copy_from_slice(base.as_bytes());
    h[100..107].copy_from_slice(format!("{:07o}", mode & 0o7777).as_bytes());
    h[108..115].copy_from_slice(b"0000000");
    h[116..123].copy_from_slice(b"0000000");
    h[124..135].copy_from_slice(format!("{size:011o}").as_bytes());
    h[136..147].copy_from_slice(b"00000000000");
    h[156] = kind;
    h[157..157 + link.len()].copy_from_slice(link.as_bytes());
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    h[148..156].fill(b' ');
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
    out.extend_from_slice(&h);
    Ok(())
}

/// The archive of `context` with `dockerfile` in it (behaviours 29–31).
pub fn build_context(context: &Path, dockerfile: &Path) -> Result<Context, ContextError> {
    let read_err =
        |p: &Path, e: std::io::Error| ContextError::Read(p.display().to_string(), e.to_string());
    let ignore = context.join(".dockerignore");
    let rules = match read_regular(&ignore, MAX_RULES) {
        Ok(text) => rules(&String::from_utf8_lossy(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        // Else the build would silently get what the file leaves out.
        Err(e) => return Err(read_err(&ignore, e)),
    };
    let inside = dockerfile
        .strip_prefix(context)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"));
    let mut out = Vec::new();
    let mut names = Vec::new();
    let mut total: u64 = 0;
    let mut stack: Vec<PathBuf> = vec![context.to_path_buf()];
    let mut files: Vec<(String, PathBuf, std::fs::Metadata)> = Vec::new();
    while let Some(dir) = stack.pop() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| read_err(&dir, e))?
            .flatten()
            .map(|e| e.path())
            .collect();
        entries.sort();
        for path in entries.into_iter().rev() {
            let rel = path
                .strip_prefix(context)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let meta = std::fs::symlink_metadata(&path).map_err(|e| read_err(&path, e))?;
            let always = inside.as_deref() == Some(rel.as_str()) || rel == ".dockerignore";
            let skip = !always && ignored(&rules, &rel);
            // A folder that is ignored is still walked when an exception may keep something in it.
            if meta.is_dir() && (!skip || rules.iter().any(|r| r.keep)) {
                stack.push(path.clone());
            }
            if !skip {
                files.push((rel, path, meta));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (rel, path, meta) in files {
        #[cfg(unix)]
        let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions());
        #[cfg(not(unix))]
        let mode = if meta.is_dir() { 0o755 } else { 0o644 };
        let ft = meta.file_type();
        if ft.is_dir() {
            header(&mut out, &format!("{rel}/"), b'5', mode, 0, "")?;
            names.push(format!("{rel}/"));
        } else if ft.is_symlink() {
            let target = std::fs::read_link(&path).map_err(|e| read_err(&path, e))?;
            header(&mut out, &rel, b'2', 0o777, 0, &target.to_string_lossy())?;
            names.push(rel);
        } else if ft.is_file() {
            total += meta.len();
            if total > CONTEXT_LIMIT {
                return Err(ContextError::TooLarge);
            }
            let left = CONTEXT_LIMIT - (total - meta.len());
            let data = read_regular(&path, left).map_err(|e| read_err(&path, e))?;
            header(&mut out, &rel, b'0', mode, data.len() as u64, "")?;
            out.extend_from_slice(&data);
            out.resize(out.len().div_ceil(512) * 512, 0);
            names.push(rel);
        }
        // Sockets, pipes and devices are left out.
    }
    let dockerfile_name = match inside {
        Some(name) => name,
        None => {
            let data = read_regular(dockerfile, MAX_RULES).map_err(|e| read_err(dockerfile, e))?;
            header(
                &mut out,
                OUTSIDE_DOCKERFILE,
                b'0',
                0o644,
                data.len() as u64,
                "",
            )?;
            out.extend_from_slice(&data);
            out.resize(out.len().div_ceil(512) * 512, 0);
            names.push(OUTSIDE_DOCKERFILE.to_owned());
            OUTSIDE_DOCKERFILE.to_owned()
        }
    };
    out.resize(out.len() + 1024, 0);
    Ok(Context {
        tar: out,
        dockerfile: dockerfile_name,
        names,
    })
}

/// Appends a regular file to a ustar archive under construction (feature builds, behaviour 41).
pub fn append_file(
    out: &mut Vec<u8>,
    name: &str,
    mode: u32,
    data: &[u8],
) -> Result<(), ContextError> {
    header(out, name, b'0', mode, data.len() as u64, "")?;
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(512) * 512, 0);
    Ok(())
}

/// Percent-encodes `s` byte by byte for a query value.
pub fn query_value(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"._-~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ferris-idea-ctx-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn dockerignore_exceptions_links_and_the_dockerfile() {
        let d = dir("ign");
        for f in [
            "Dockerfile",
            "src/main.rs",
            "target/debug/big",
            "logs/a.log",
            "logs/keep.log",
            "deep/x/y/z.tmp",
            ".env",
        ] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), f).unwrap();
        }
        std::fs::write(
            d.join(".dockerignore"),
            "# build output\ntarget\nlogs/*.log\n!logs/keep.log\n**/*.tmp\n.env\nDockerfile\n",
        )
        .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", d.join("src/link")).unwrap();
        let c = build_context(&d, &d.join("Dockerfile")).unwrap();
        let mut want = vec![
            ".dockerignore",
            "Dockerfile",
            "deep/",
            "deep/x/",
            "deep/x/y/",
            "logs/",
            "logs/keep.log",
            "src/",
        ];
        #[cfg(unix)]
        want.push("src/link");
        want.push("src/main.rs");
        assert_eq!(c.names, want);
        assert_eq!(c.dockerfile, "Dockerfile");
        assert_eq!(c.tar.len() % 512, 0);
        // The link is an entry of its own: its target is never read.
        assert!(!String::from_utf8_lossy(&c.tar).contains("root:"));
    }

    /// Neither a pipe nor a file of any size holds a start up, and a `.dockerignore` that cannot be read is
    /// not taken for an empty one.
    #[test]
    #[cfg(unix)]
    fn a_dockerignore_that_is_no_file_or_too_large_ends_the_build() {
        let d = dir("pipe");
        std::fs::write(d.join("Dockerfile"), "FROM alpine\n").unwrap();
        let ignore = d.join(".dockerignore");
        let refused = |why: &str| {
            let (tx, rx) = std::sync::mpsc::channel();
            let d = d.clone();
            std::thread::spawn(move || tx.send(build_context(&d, &d.join("Dockerfile"))));
            let e = rx.recv_timeout(std::time::Duration::from_secs(10));
            let e = e.unwrap().unwrap_err().to_string();
            assert!(e.contains(why) && e.contains(".dockerignore"), "{e}");
            std::fs::remove_file(&ignore).unwrap();
        };
        let made = std::process::Command::new("mkfifo").arg(&ignore).status();
        assert!(made.unwrap().success());
        refused("not a regular file");
        std::os::unix::fs::symlink("/dev/zero", &ignore).unwrap();
        refused("not a regular file");
        let big = std::fs::File::create(&ignore).unwrap();
        big.set_len(1 << 40).unwrap();
        refused("larger than 1 MiB");
        assert_eq!(
            build_context(&d, &d.join("Dockerfile")).unwrap().names,
            ["Dockerfile"]
        );
    }

    #[test]
    fn a_dockerfile_outside_the_context_and_long_names() {
        let d = dir("out");
        std::fs::create_dir_all(d.join("ctx")).unwrap();
        std::fs::write(d.join("Dockerfile.dev"), "FROM alpine\n").unwrap();
        let long = format!("{}/{}", "a".repeat(120), "b".repeat(90));
        std::fs::create_dir_all(d.join("ctx").join(&long).parent().unwrap()).unwrap();
        std::fs::write(d.join("ctx").join(&long), "x").unwrap();
        let c = build_context(&d.join("ctx"), &d.join("Dockerfile.dev")).unwrap();
        assert_eq!(c.dockerfile, OUTSIDE_DOCKERFILE);
        assert!(c.names.contains(&long));
        let too_long = format!("{}/{}", "c".repeat(120), "d".repeat(120));
        std::fs::create_dir_all(d.join("ctx").join(&too_long).parent().unwrap()).unwrap();
        std::fs::write(d.join("ctx").join(&too_long), "x").unwrap();
        assert!(matches!(
            build_context(&d.join("ctx"), &d.join("Dockerfile.dev")),
            Err(ContextError::NameTooLong(_))
        ));
        assert_eq!(
            query_value("{\"V\":\"ä 1\"}"),
            "%7B%22V%22%3A%22%C3%A4%201%22%7D"
        );
    }
}
