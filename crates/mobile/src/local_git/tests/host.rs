//! A Git host on this machine: the test server with the `git` program behind it, and a phone.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use super::server::{Reply, Request, Server, Store};
use crate::local_git::link::{GitTransfer, Limits};
use crate::local_git::repo::LocalGit;
use crate::{LocalProject, MobileCore, MobileError, lock, open_local_project};

/// Runs `git` in `folder` without any configuration of this machine.
pub fn git_with(folder: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Desk")
        .env("GIT_AUTHOR_EMAIL", "desk@example.com")
        .env("GIT_COMMITTER_NAME", "Desk")
        .env("GIT_COMMITTER_EMAIL", "desk@example.com")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git is installed");
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    // `git` may end before it has read everything.
    let writer = std::thread::spawn(move || drop(stdin.write_all(&input)));
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    let out = git_with(folder, args, b"").unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    String::from_utf8_lossy(&out).trim_end().to_owned()
}

/// Puts `files` into the working copy `folder` and commits everything there.
pub fn commit(folder: &Path, files: &[(&str, &str)], message: &str) -> String {
    for (path, text) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    git(folder, &["add", "-A"]);
    git(folder, &["commit", "-qm", message]);
    git(folder, &["rev-parse", "HEAD"])
}

type Change = Box<dyn Fn(&Request, Reply) -> Reply + Send + Sync>;

/// A phone, a host with the bare repository `r.git`, and a desktop's working copy of it.
pub struct World {
    pub base: tempfile::TempDir,
    pub server: Server,
    pub core: Arc<MobileCore>,
    pub limits: Limits,
    change: Arc<Mutex<Option<Change>>>,
}

impl World {
    /// With one commit on `main`.
    pub fn new() -> Self {
        let world = Self::empty();
        commit(
            &world.desk(),
            &[
                ("README.md", "# hello\n"),
                ("src/main.rs", "fn main() {}\n"),
                ("src/deep/er/x.txt", "x\r\n"),
                (".gitignore", "target/\n*.log\n"),
            ],
            "first",
        );
        git(&world.desk(), &["push", "-q", "origin", "main"]);
        world
    }

    pub fn empty() -> Self {
        let base = tempfile::tempdir().unwrap();
        for folder in ["host", "desk", "phone/projects"] {
            fs::create_dir_all(base.path().join(folder)).unwrap();
        }
        let host = base.path().join("host");
        git(&host, &["init", "-q", "--bare", "-b", "main", "r.git"]);
        let desk = base.path().join("desk");
        git(&desk, &["init", "-q", "-b", "main"]);
        git(&desk, &["remote", "add", "origin", "../host/r.git"]);
        let change: Arc<Mutex<Option<Change>>> = Arc::default();
        let changed = change.clone();
        let server = Server::start(move |request| {
            let reply = answer(&host, request);
            match lock(&changed).as_ref() {
                Some(change) => change(request, reply),
                None => reply,
            }
        });
        Self {
            base,
            server,
            core: MobileCore::new(Arc::new(Store::default()), "test".to_owned()),
            limits: Limits::default(),
            change,
        }
    }

    /// From now on `change` has the last word about every answer.
    pub fn answers(&self, change: impl Fn(&Request, Reply) -> Reply + Send + Sync + 'static) {
        *lock(&self.change) = Some(Box::new(change));
    }

    pub fn answers_honestly(&self) {
        *lock(&self.change) = None;
    }

    pub fn host(&self) -> PathBuf {
        self.base.path().join("host/r.git")
    }

    pub fn desk(&self) -> PathBuf {
        self.base.path().join("desk")
    }

    pub fn projects(&self) -> PathBuf {
        self.base.path().join("phone/projects")
    }

    pub fn root(&self, name: &str) -> PathBuf {
        self.projects().join(name)
    }

    pub fn clone(&self, name: &str) -> Result<(), MobileError> {
        self.core.clone_with(
            &self.projects(),
            name,
            &self.server.url("/r.git"),
            self.server.trusted(),
            GitTransfer::new(),
            self.limits,
        )
    }

    pub fn project(&self, name: &str) -> Arc<LocalProject> {
        let state = self.base.path().join("phone/states").join(name);
        open_local_project(
            self.root(name).to_string_lossy().into_owned(),
            state.to_string_lossy().into_owned(),
        )
        .unwrap()
    }

    pub fn open(&self, name: &str) -> Result<Arc<LocalGit>, MobileError> {
        self.core
            .clone()
            .local_git(self.project(name), self.server.trusted())
    }

    /// A clone on the phone, opened.
    pub fn phone(&self, name: &str) -> Arc<LocalGit> {
        self.clone(name).unwrap();
        self.open(name).unwrap()
    }
}

fn answer(host: &Path, request: &Request) -> Reply {
    let missing = Reply::new(404, "text/plain", "nothing here");
    for service in ["git-upload-pack", "git-receive-pack"] {
        let command = service.trim_start_matches("git-");
        let names = format!("/info/refs?service={service}");
        if let Some(repo) = request.path.strip_suffix(names.as_str()) {
            let folder = host.join(repo.trim_start_matches('/'));
            if !folder.is_dir() {
                return missing;
            }
            let line = format!("# service={service}\n");
            let mut body = format!("{:04x}{line}0000", line.len() + 4).into_bytes();
            let args = [command, "--stateless-rpc", "--advertise-refs", "."];
            body.extend(git_with(&folder, &args, b"").unwrap());
            return Reply::new(200, &format!("application/x-{service}-advertisement"), body);
        }
        if let Some(repo) = request.path.strip_suffix(&format!("/{service}")) {
            let folder = host.join(repo.trim_start_matches('/'));
            return match git_with(&folder, &[command, "--stateless-rpc", "."], &request.body) {
                Ok(body) => Reply::new(200, &format!("application/x-{service}-result"), body),
                Err(e) => Reply::new(500, "text/plain", e),
            };
        }
    }
    missing
}

/// Every file below `folder` with its content, `.git` left out.
pub fn files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut open = vec![folder.to_owned()];
    while let Some(next) = open.pop() {
        for item in fs::read_dir(next).unwrap() {
            let path = item.unwrap().path();
            if path.file_name().unwrap() == ".git" {
                continue;
            }
            if fs::symlink_metadata(&path).unwrap().is_dir() {
                open.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().to_string_lossy();
                out.push((name.into_owned(), fs::read(&path).unwrap()));
            }
        }
    }
    out.sort();
    out
}

pub fn text(e: MobileError) -> String {
    match e {
        MobileError::Git(text) => text,
        other => panic!("{other:?}"),
    }
}
