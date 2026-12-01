//! Copying between the project and a host (`SPEC-0253` v4 behaviour 10): a file or folder of the
//! project dropped on the Remote Host list is uploaded into a folder of the host, an entry of the
//! host dropped on a folder of the Project tree is downloaded into it. Nothing is ever replaced:
//! when a name is taken at the target the copy is refused before anything is written, and each
//! file is written with the check that it does not exist yet ([`Remote::write`] with `None`).
//! Links are never followed on either side, so a copy cannot reach outside the folder dropped.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::files::{EntryKind, MAX_FILE, NewEntry};
use crate::mirror::join;
use crate::ssh::{Remote, RemoteError};

/// Most files and folders one drop copies.
pub const MAX_ENTRIES: usize = 1000;

/// One step of a copy: a folder to create or a file to copy, by its path below the dropped
/// entry (`""` for the entry itself).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    /// Path below the dropped entry, `/`-separated.
    pub rel: String,
    /// A folder.
    pub dir: bool,
}

/// What a copy did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Copied {
    /// Files copied.
    pub files: usize,
    /// Folders created.
    pub folders: usize,
    /// Bytes copied.
    pub bytes: u64,
    /// Links left out (never followed).
    pub links_skipped: usize,
    /// Where the dropped entry now is (path on the host, or local path).
    pub target: String,
}

fn refused(text: String) -> RemoteError {
    RemoteError::Failed(text)
}

/// The steps of uploading `local` (a file or folder of the project), folders before what they
/// hold, in name order; links are counted and left out.
pub fn local_steps(local: &Path) -> Result<(Vec<Step>, usize), RemoteError> {
    let meta = std::fs::symlink_metadata(local)
        .map_err(|e| refused(format!("{}: {e}", local.display())))?;
    if meta.file_type().is_symlink() {
        return Err(refused(format!(
            "{} is a link; links are not uploaded",
            local.display()
        )));
    }
    let mut steps = Vec::new();
    let mut links = 0;
    if meta.is_dir() {
        steps.push(Step {
            rel: String::new(),
            dir: true,
        });
        walk_local(local, "", &mut steps, &mut links)?;
    } else {
        steps.push(Step {
            rel: String::new(),
            dir: false,
        });
    }
    Ok((steps, links))
}

fn walk_local(
    dir: &Path,
    rel: &str,
    steps: &mut Vec<Step>,
    links: &mut usize,
) -> Result<(), RemoteError> {
    let mut names: Vec<(String, std::fs::FileType)> = std::fs::read_dir(dir)
        .map_err(|e| refused(format!("{}: {e}", dir.display())))?
        .filter_map(Result::ok)
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.file_type().ok()?)))
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, kind) in names {
        let child = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        if kind.is_symlink() {
            *links += 1;
            continue;
        }
        if steps.len() >= MAX_ENTRIES {
            return Err(refused(format!(
                "more than {MAX_ENTRIES} files and folders; nothing was copied"
            )));
        }
        steps.push(Step {
            rel: child.clone(),
            dir: kind.is_dir(),
        });
        if kind.is_dir() {
            walk_local(&dir.join(&name), &child, steps, links)?;
        }
    }
    Ok(())
}

fn name_of(path: &str) -> &str {
    let t = path.trim_end_matches('/');
    t.rsplit('/').next().unwrap_or(t)
}

impl Remote {
    /// Uploads `local` into folder `into` of the host under its own name (`SPEC-0253` v4
    /// behaviour 10). Refused before anything is written when the name is taken in `into`, when
    /// the copy would hold more than [`MAX_ENTRIES`] entries or a file is larger than
    /// [`MAX_FILE`].
    pub fn upload(&self, local: &Path, into: &str) -> Result<Copied, RemoteError> {
        let name = local
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| refused(format!("{}: no file name", local.display())))?
            .to_owned();
        let target = join(into, &name);
        crate::files::check_path(&target)?;
        let (steps, links) = local_steps(local)?;
        for s in steps.iter().filter(|s| !s.dir) {
            let path = local_file(local, &s.rel);
            let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if len > MAX_FILE {
                return Err(refused(format!(
                    "{} is larger than {} MiB; nothing was copied",
                    path.display(),
                    MAX_FILE / 1024 / 1024
                )));
            }
        }
        if self.list(into)?.iter().any(|e| e.name == name) {
            return Err(refused(format!(
                "{target} already exists on the host; nothing was copied"
            )));
        }
        let mut done = Copied {
            links_skipped: links,
            target: target.clone(),
            ..Copied::default()
        };
        for s in &steps {
            let at = if s.rel.is_empty() {
                target.clone()
            } else {
                join(&target, &s.rel)
            };
            if s.dir {
                self.create(&at, NewEntry::Dir)?;
                done.folders += 1;
            } else {
                let bytes = std::fs::read(local_file(local, &s.rel))
                    .map_err(|e| refused(format!("{}: {e}", local.display())))?;
                self.write(&at, &bytes, None)?;
                done.files += 1;
                done.bytes += bytes.len() as u64;
            }
        }
        Ok(done)
    }

    /// The steps of downloading `path` of the host (a file, or a folder with `dir`), folders
    /// before what they hold; links are counted and left out.
    pub fn remote_steps(&self, path: &str, dir: bool) -> Result<(Vec<Step>, usize), RemoteError> {
        let mut steps = vec![Step {
            rel: String::new(),
            dir,
        }];
        let mut links = 0;
        if dir {
            self.walk_remote(path, "", &mut steps, &mut links)?;
        }
        Ok((steps, links))
    }

    fn walk_remote(
        &self,
        dir: &str,
        rel: &str,
        steps: &mut Vec<Step>,
        links: &mut usize,
    ) -> Result<(), RemoteError> {
        for e in self.list(dir)? {
            if e.link {
                *links += 1;
                continue;
            }
            if steps.len() >= MAX_ENTRIES {
                return Err(refused(format!(
                    "more than {MAX_ENTRIES} files and folders; nothing was copied"
                )));
            }
            let child = if rel.is_empty() {
                e.name.clone()
            } else {
                format!("{rel}/{}", e.name)
            };
            let is_dir = e.kind == EntryKind::Dir;
            steps.push(Step {
                rel: child.clone(),
                dir: is_dir,
            });
            if is_dir {
                self.walk_remote(&join(dir, &e.name), &child, steps, links)?;
            }
        }
        Ok(())
    }

    /// Downloads `path` of the host (a file, or a folder with `dir`) into local folder `into`
    /// under its own name (`SPEC-0253` v4 behaviour 10). Refused before anything is written when
    /// the name is taken in `into` or the copy would hold more than [`MAX_ENTRIES`] entries.
    pub fn download(&self, path: &str, dir: bool, into: &Path) -> Result<Copied, RemoteError> {
        let name = name_of(path).to_owned();
        if name.is_empty() || name == "." || name == ".." {
            return Err(refused(format!("{path}: no name to copy under")));
        }
        let target = into.join(&name);
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(refused(format!(
                "{} already exists; nothing was copied",
                target.display()
            )));
        }
        let (steps, links) = self.remote_steps(path, dir)?;
        // Read everything first, so a failure leaves nothing half copied in the project.
        let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
        let mut folders: Vec<PathBuf> = Vec::new();
        for s in &steps {
            let local = local_file(&target, &s.rel);
            if s.dir {
                folders.push(local);
            } else {
                let at = if s.rel.is_empty() {
                    path.to_owned()
                } else {
                    join(path, &s.rel)
                };
                files.push((local, self.read(&at)?.bytes));
            }
        }
        let mut done = Copied {
            links_skipped: links,
            target: target.display().to_string(),
            ..Copied::default()
        };
        for f in &folders {
            std::fs::create_dir(f).map_err(|e| refused(format!("{}: {e}", f.display())))?;
            done.folders += 1;
        }
        for (f, bytes) in &files {
            let mut out = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(f)
                .map_err(|e| refused(format!("{}: {e}", f.display())))?;
            std::io::Write::write_all(&mut out, bytes)
                .map_err(|e| refused(format!("{}: {e}", f.display())))?;
            done.files += 1;
            done.bytes += bytes.len() as u64;
        }
        Ok(done)
    }
}

/// The local path of step `rel` below `root`.
fn local_file(root: &Path, rel: &str) -> PathBuf {
    if rel.is_empty() {
        root.to_path_buf()
    } else {
        rel.split('/')
            .fold(root.to_path_buf(), |p, part| p.join(part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_steps_list_folders_first_and_leave_links_out() {
        let dir = std::env::temp_dir().join(format!("ferris-transfer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkg/sub")).unwrap();
        std::fs::write(dir.join("pkg/b.txt"), "b").unwrap();
        std::fs::write(dir.join("pkg/sub/a.txt"), "a").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", dir.join("pkg/outside")).unwrap();
        let (steps, links) = local_steps(&dir.join("pkg")).unwrap();
        let rels: Vec<(&str, bool)> = steps.iter().map(|s| (s.rel.as_str(), s.dir)).collect();
        assert_eq!(
            rels,
            vec![
                ("", true),
                ("b.txt", false),
                ("sub", true),
                ("sub/a.txt", false)
            ]
        );
        #[cfg(unix)]
        assert_eq!(links, 1);
        #[cfg(unix)]
        assert!(
            local_steps(&dir.join("pkg/outside")).is_err(),
            "a link is never uploaded"
        );
        let (one, _) = local_steps(&dir.join("pkg/b.txt")).unwrap();
        assert_eq!(
            one,
            vec![Step {
                rel: String::new(),
                dir: false
            }]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn local_file_joins_each_part() {
        assert_eq!(local_file(Path::new("/p/x"), ""), PathBuf::from("/p/x"));
        assert_eq!(
            local_file(Path::new("/p/x"), "a/b.txt"),
            PathBuf::from("/p/x/a/b.txt")
        );
        assert_eq!(name_of("/home/u/dir/"), "dir");
    }
}
