//! Processes and files of a running container (`SPEC-0119` v7 behaviours 19 and 20): the engine's
//! `top` table, folder listings through `ls` inside the container (no shell) and one file read
//! from the engine's tar archive of its path.

use std::io::Read;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::docker::{checked_id, parse_head};
use crate::{DockerError, DockerHost, ExecOptions};

/// How much of a file is shown.
pub const READ_LIMIT: usize = 256 * 1024;

/// The processes of a container as the engine's `top` names them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Top {
    /// Column names, e.g. `UID`, `PID`, `CMD`.
    pub titles: Vec<String>,
    /// One row per process.
    pub processes: Vec<Vec<String>>,
}

impl Top {
    /// The table as aligned text lines, the titles first.
    pub fn lines(&self) -> Vec<String> {
        let mut widths: Vec<usize> = self.titles.iter().map(|t| t.chars().count()).collect();
        for p in &self.processes {
            for (i, cell) in p.iter().enumerate() {
                if i < widths.len() {
                    widths[i] = widths[i].max(cell.chars().count());
                }
            }
        }
        let row = |cells: &[String]| {
            let last = cells.len().saturating_sub(1);
            cells
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    if i == last {
                        c.clone()
                    } else {
                        format!("{c:<w$}", w = widths.get(i).copied().unwrap_or(0))
                    }
                })
                .collect::<Vec<_>>()
                .join("  ")
        };
        std::iter::once(row(&self.titles))
            .chain(self.processes.iter().map(|p| row(p)))
            .collect()
    }
}

/// One entry of a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    /// Name without the folder.
    pub name: String,
    /// Whether it is a folder.
    pub folder: bool,
}

/// A file's first part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileText {
    /// The path asked for.
    pub path: String,
    /// Its text (lossy UTF-8), up to [`READ_LIMIT`] bytes; empty for a binary file.
    pub text: String,
    /// Its size in bytes, from the archive.
    pub size: u64,
    /// Whether more than [`READ_LIMIT`] bytes were left out.
    pub cut: bool,
    /// Whether it looks binary (a NUL byte in the part read).
    pub binary: bool,
}

/// `path` is an absolute path that can go to `ls` and into a query (behaviour 20).
pub fn checked_path(path: &str) -> Result<&str, DockerError> {
    if path.starts_with('/') && !path.contains(['\0', '\n', '\r']) && path.len() <= 4096 {
        Ok(path)
    } else {
        Err(DockerError::Parse(format!(
            "not an absolute path: {path:?}"
        )))
    }
}

/// The parent of an absolute path (`/` stays `/`).
pub fn parent(path: &str) -> String {
    let t = path.trim_end_matches('/');
    match t.rfind('/') {
        Some(0) | None => "/".into(),
        Some(i) => t[..i].to_owned(),
    }
}

/// `folder` joined with `name`.
pub fn join(folder: &str, name: &str) -> String {
    if folder.ends_with('/') {
        format!("{folder}{name}")
    } else {
        format!("{folder}/{name}")
    }
}

/// Entries from the output of `ls -1Ap`: folders first, then by name.
pub fn parse_listing(out: &str) -> Vec<FileEntry> {
    let mut v: Vec<FileEntry> = out
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| match l.strip_suffix('/') {
            Some(n) => FileEntry {
                name: n.to_owned(),
                folder: true,
            },
            None => FileEntry {
                name: l.to_owned(),
                folder: false,
            },
        })
        .collect();
    v.sort_by(|a, b| (!a.folder, &a.name).cmp(&(!b.folder, &b.name)));
    v
}

/// The size and the data of the first entry of a tar stream (POSIX ustar or GNU headers; long
/// names and PAX headers are skipped), reading at most `limit` bytes of data.
pub fn first_tar_entry(r: &mut impl Read, limit: usize) -> Result<(u64, Vec<u8>, bool), String> {
    loop {
        let mut header = [0u8; 512];
        r.read_exact(&mut header)
            .map_err(|e| format!("archive ends early: {e}"))?;
        if header.iter().all(|b| *b == 0) {
            return Err("empty archive".into());
        }
        let size_field = std::str::from_utf8(&header[124..136])
            .map_err(|_| "bad size field".to_owned())?
            .trim_matches(|c: char| c == '\0' || c == ' ');
        let size = u64::from_str_radix(size_field, 8).map_err(|_| "bad size field".to_owned())?;
        let kind = header[156];
        let padded = size.div_ceil(512) * 512;
        // `L` (GNU long name), `x`/`g` (PAX): skip their data and read the next header.
        if matches!(kind, b'L' | b'K' | b'x' | b'g') {
            std::io::copy(&mut r.take(padded), &mut std::io::sink()).map_err(|e| e.to_string())?;
            continue;
        }
        if !matches!(kind, b'0' | 0 | b'7') {
            return Err("not a regular file".into());
        }
        let take = size.min(limit as u64);
        let mut data = Vec::with_capacity(take as usize);
        r.take(take)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        return Ok((size, data, size > take));
    }
}

impl DockerHost {
    /// The processes of running container `id` (behaviour 19).
    pub fn top(&self, id: &str) -> Result<Top, DockerError> {
        let v = self.json(&format!("/containers/{}/top", checked_id(id)?))?;
        let strings = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .map(|x| x.as_str().unwrap_or_default().to_owned())
                        .collect()
                })
                .unwrap_or_default()
        };
        Ok(Top {
            titles: v.get("Titles").map(strings).unwrap_or_default(),
            processes: v
                .get("Processes")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(strings).collect())
                .unwrap_or_default(),
        })
    }

    /// The entries of folder `path` in running container `id`, through `ls -1Ap` without a
    /// shell (behaviour 20).
    pub fn list_files(&self, id: &str, path: &str) -> Result<Vec<FileEntry>, DockerError> {
        let path = checked_path(path)?;
        let command: Vec<String> = ["ls", "-1Ap", "--", path]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let out = self.exec(
            id,
            &command,
            &ExecOptions::default(),
            Duration::from_secs(20),
        )?;
        match out.exit_code {
            Some(0) => Ok(parse_listing(&out.output)),
            Some(126 | 127) => Err(DockerError::Http(
                500,
                format!("{id} has no `ls` to list files"),
            )),
            _ => Err(DockerError::Http(
                500,
                out.output.lines().last().unwrap_or("ls failed").to_owned(),
            )),
        }
    }

    /// The first [`READ_LIMIT`] bytes of file `path` in container `id`, from the engine's archive
    /// of that path (behaviour 20).
    pub fn read_file(&self, id: &str, path: &str) -> Result<FileText, DockerError> {
        let id = checked_id(id)?;
        let path = checked_path(path)?;
        let query = encode(path);
        let mut conn = self.send(
            "GET",
            &format!("/containers/{id}/archive?path={query}"),
            None,
            false,
        )?;
        // Read the head, then stream the body: only what is needed of a large file is read.
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if conn
                .read(&mut byte)
                .map_err(|e| DockerError::Connect(self.to_string(), e.to_string()))?
                == 0
            {
                break;
            }
            head.push(byte[0]);
            if head.len() > 16 * 1024 {
                return Err(DockerError::Parse("header too long".into()));
            }
        }
        let (status, _) = parse_head(&head)?;
        let chunked = String::from_utf8_lossy(&head)
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked");
        let mut body: Box<dyn Read> = if chunked {
            Box::new(Dechunk::new(conn))
        } else {
            Box::new(conn)
        };
        if status >= 300 {
            let mut rest = Vec::new();
            let _ = body.take(64 * 1024).read_to_end(&mut rest);
            return Err(DockerError::Http(status, crate::docker::message(&rest)));
        }
        let (size, data, cut) = first_tar_entry(&mut body, READ_LIMIT)
            .map_err(|e| DockerError::Parse(format!("{path}: {e}")))?;
        let binary = data.contains(&0);
        Ok(FileText {
            path: path.to_owned(),
            text: if binary {
                String::new()
            } else {
                String::from_utf8_lossy(&data).into_owned()
            },
            size,
            cut,
            binary,
        })
    }
}

/// Percent-encodes a path for a query.
fn encode(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A reader over an HTTP/1.1 chunked body.
struct Dechunk<R> {
    inner: R,
    left: usize,
    done: bool,
}

impl<R: Read> Dechunk<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            left: 0,
            done: false,
        }
    }

    fn line(&mut self) -> std::io::Result<String> {
        let mut line = Vec::new();
        let mut b = [0u8; 1];
        while !line.ends_with(b"\r\n") {
            if self.inner.read(&mut b)? == 0 {
                break;
            }
            line.push(b[0]);
        }
        Ok(String::from_utf8_lossy(&line).trim().to_owned())
    }
}

impl<R: Read> Read for Dechunk<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.done {
            return Ok(0);
        }
        if self.left == 0 {
            let mut size = self.line()?;
            if size.is_empty() {
                size = self.line()?;
            }
            let n = usize::from_str_radix(size.split(';').next().unwrap_or("0"), 16)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            if n == 0 {
                self.done = true;
                return Ok(0);
            }
            self.left = n;
        }
        let want = buf.len().min(self.left);
        let got = self.inner.read(&mut buf[..want])?;
        self.left -= got;
        Ok(got)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-entry ustar archive of `name` with `data`.
    pub(crate) fn tar(name: &str, data: &[u8]) -> Vec<u8> {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000644");
        let size = format!("{:011o}", data.len());
        h[124..135].copy_from_slice(size.as_bytes());
        h[156] = b'0';
        h[257..262].copy_from_slice(b"ustar");
        let mut out = h.to_vec();
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(512) * 512 + 1024, 0);
        out
    }

    #[test]
    fn paths_listings_and_top() {
        assert!(checked_path("/etc").is_ok());
        assert!(checked_path("etc").is_err());
        assert!(checked_path("/a\nb").is_err());
        assert_eq!(parent("/etc/nginx/"), "/etc");
        assert_eq!(parent("/etc"), "/");
        assert_eq!(parent("/"), "/");
        assert_eq!(join("/", "etc"), "/etc");
        assert_eq!(join("/etc", "hosts"), "/etc/hosts");
        let l = parse_listing("hosts\nnginx/\n.hidden\nconf.d/\n");
        let names: Vec<&str> = l.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["conf.d", "nginx", ".hidden", "hosts"]);
        assert!(l[0].folder && !l[3].folder);
        let t = Top {
            titles: vec!["PID".into(), "CMD".into()],
            processes: vec![
                vec!["1".into(), "nginx: master".into()],
                vec!["29".into(), "sh".into()],
            ],
        };
        assert_eq!(t.lines(), ["PID  CMD", "1    nginx: master", "29   sh"]);
        assert_eq!(encode("/a b/ü"), "/a%20b/%C3%BC");
    }

    #[test]
    fn tar_first_entry_cut_and_chunked() {
        let a = tar("hosts", b"127.0.0.1 localhost\n");
        let (size, data, cut) = first_tar_entry(&mut a.as_slice(), 100).unwrap();
        assert_eq!((size, cut), (20, false));
        assert_eq!(data, b"127.0.0.1 localhost\n");
        let (size, data, cut) = first_tar_entry(&mut a.as_slice(), 4).unwrap();
        assert_eq!((size, data.as_slice(), cut), (20, &b"127."[..], true));
        assert!(first_tar_entry(&mut [0u8; 1024].as_slice(), 10).is_err());
        let mut chunked = Vec::new();
        for part in a.chunks(300) {
            chunked.extend(format!("{:x}\r\n", part.len()).as_bytes());
            chunked.extend(part);
            chunked.extend(b"\r\n");
        }
        chunked.extend(b"0\r\n\r\n");
        let mut d = Dechunk::new(chunked.as_slice());
        let (_, data, _) = first_tar_entry(&mut d, 100).unwrap();
        assert_eq!(data, b"127.0.0.1 localhost\n");
    }
}
