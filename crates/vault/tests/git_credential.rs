//! `SPEC-0353` v4 AK-11: a Git command with a vault credential against a Git repository served over
//! HTTP with Basic authentication on this machine (`git http-backend` behind a small server in
//! the test process).
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use ferris_idea_vault::git_credential::{Helper, Outcome, Remote, Session};
use zeroize::Zeroizing;

/// The credential, made at run time so the source holds no token-shaped literal.
fn value() -> String {
    ["fixture", "token", &std::process::id().to_string()].join("-")
}
const HELPER: &str = env!("CARGO_BIN_EXE_ferris-idea-git-credential");

/// Serves the bare repositories under `root` with `git http-backend`; every request needs
/// `user:value()`. Returns the port and the `Authorization` headers seen.
fn serve(root: PathBuf) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (root, log) = (root.clone(), Arc::clone(&log));
            std::thread::spawn(move || handle(stream, &root, &log));
        }
    });
    (port, seen)
}

fn handle(stream: TcpStream, root: &Path, seen: &Mutex<Vec<String>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut words = line.split_whitespace();
    let (method, target) = (
        words.next().unwrap_or_default(),
        words.next().unwrap_or("/"),
    );
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.trim_end().split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
        }
    }
    let header = |k: &str| headers.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let body = if header("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
        let mut body = Vec::new();
        loop {
            let mut size = String::new();
            reader.read_line(&mut size).unwrap();
            let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
            let mut chunk = vec![0; n + 2];
            reader.read_exact(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..n]);
        }
        body
    } else {
        let n = header("content-length")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0; n];
        reader.read_exact(&mut body).unwrap();
        body
    };
    let mut out = stream;
    let auth = header("authorization");
    if let Some(a) = &auth {
        seen.lock().unwrap().push(a.clone());
    }
    let expected = format!(
        "Basic {}",
        data_encoding::BASE64.encode(format!("x-access-token:{}", value()).as_bytes())
    );
    if auth.as_deref() != Some(expected.as_str()) {
        let _ = out.write_all(
            b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"t\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut cgi = Command::new("git");
    cgi.arg("http-backend")
        .env("GIT_PROJECT_ROOT", root)
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REQUEST_METHOD", method)
        .env("PATH_INFO", path)
        .env("QUERY_STRING", query)
        .env("REMOTE_USER", "x-access-token")
        .env("REMOTE_ADDR", "127.0.0.1")
        .env("CONTENT_TYPE", header("content-type").unwrap_or_default())
        .env("CONTENT_LENGTH", body.len().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if let Some(e) = header("content-encoding") {
        cgi.env("HTTP_CONTENT_ENCODING", e);
    }
    if let Some(p) = header("git-protocol") {
        cgi.env("GIT_PROTOCOL", p);
    }
    let mut child = cgi.spawn().unwrap();
    child.stdin.take().unwrap().write_all(&body).unwrap();
    let output = child.wait_with_output().unwrap().stdout;
    let split = output
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| (i, 4))
        .or_else(|| output.windows(2).position(|w| w == b"\n\n").map(|i| (i, 2)))
        .unwrap();
    let head = String::from_utf8_lossy(&output[..split.0]).into_owned();
    let content = &output[split.0 + split.1..];
    let mut status = "200 OK".to_owned();
    let mut response = String::new();
    for h in head.lines() {
        match h.split_once(':') {
            Some((k, v)) if k.eq_ignore_ascii_case("status") => status = v.trim().to_owned(),
            _ => response.push_str(&format!("{h}\r\n")),
        }
    }
    let _ = out.write_all(
        format!(
            "HTTP/1.1 {status}\r\n{response}Content-Length: {}\r\nConnection: close\r\n\r\n",
            content.len()
        )
        .as_bytes(),
    );
    let _ = out.write_all(content);
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["-c", "credential.interactive=never", "-c", "core.askPass="])
        .args(args)
        .output()
        .unwrap()
}

fn ok(out: &std::process::Output) {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Runs `args` with the session's options and environment, as the vcs crate does.
fn git_with(dir: &Path, session: &Session, args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["-c", "credential.interactive=never", "-c", "core.askPass="])
        .args(session.config())
        .envs(session.env())
        .args(args);
    let shown = format!("{:?}", cmd);
    assert!(
        !shown.contains(&value()),
        "neither argument nor environment"
    );
    cmd.output().unwrap()
}

fn session(port: u16) -> Session {
    Session::start(
        Remote::from_url(&format!("http://127.0.0.1:{port}/repo.git")).unwrap(),
        Zeroizing::new(value()),
        Helper::new(HELPER, &[]),
    )
    .unwrap()
}

/// SPEC-0353 v4 AK-11 (behaviour 12c): a push and a fetch get the value through the helper; the
/// user's own helper is not asked, a hook finds the token spent, and the socket folder is gone.
#[test]
fn a_push_and_a_fetch_take_the_vault_credential() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("served");
    std::fs::create_dir_all(&root).unwrap();
    ok(&git(&root, &["init", "-q", "--bare", "repo.git"]));
    ok(&git(
        &root.join("repo.git"),
        &["config", "http.receivepack", "true"],
    ));
    let (port, seen) = serve(root);
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let url = format!("http://127.0.0.1:{port}/repo.git");
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "T"],
        &["config", "user.email", "t@example.test"],
        &["commit", "-q", "--allow-empty", "-m", "one"],
        &["remote", "add", "origin", &url],
    ] {
        ok(&git(&work, args));
    }
    // A helper of the repository's own configuration would leave this mark if Git asked it.
    let mark = tmp.path().join("user-helper-asked");
    ok(&git(
        &work,
        &[
            "config",
            "credential.helper",
            &format!("!f() {{ touch '{}'; }}; f", mark.display()),
        ],
    ));
    // A pre-push hook runs after Git authenticated and tries the same helper with the token.
    let hook_out = tmp.path().join("hook-answer");
    let hook = work.join(".git/hooks/pre-push");
    std::fs::write(
        &hook,
        format!(
            "#!/bin/sh\nprintf 'protocol=http\\nhost=127.0.0.1:{port}\\n\\n' | '{HELPER}' get > '{}'\nexit 0\n",
            hook_out.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();

    // Without the session the server refuses.
    let refused = git(&work, &["push", "-q", "origin", "main"]);
    assert!(!refused.status.success());
    std::fs::remove_file(&mark).unwrap();

    let s = session(port);
    let dir = s.dir().to_path_buf();
    ok(&git_with(&work, &s, &["push", "-q", "origin", "main"]));
    assert_eq!(s.outcome(), Outcome::Given);
    drop(s);
    assert!(!dir.exists(), "the socket folder is removed");
    assert!(!mark.exists(), "the user's helper was not asked");
    let hook_answer = std::fs::read_to_string(&hook_out).unwrap();
    assert!(
        !hook_answer.contains(&value()),
        "the hook found the token spent: {hook_answer:?}"
    );
    assert!(!seen.lock().unwrap().is_empty());

    let other = tmp.path().join("other");
    ok(&git(tmp.path(), &["init", "-q", "other"]));
    ok(&git(&other, &["remote", "add", "origin", &url]));
    let s = session(port);
    ok(&git_with(&other, &s, &["fetch", "-q", "origin"]));
    assert_eq!(s.outcome(), Outcome::Given);
    let log = git(&other, &["log", "--format=%s", "origin/main"]);
    assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "one");

    // A session for another host gives Git nothing.
    let wrong = Session::start(
        Remote::from_url("https://git.example.test/repo.git").unwrap(),
        Zeroizing::new(value()),
        Helper::new(HELPER, &[]),
    )
    .unwrap();
    let failed = git_with(&other, &wrong, &["fetch", "-q", "origin"]);
    assert!(!failed.status.success());
    assert!(matches!(wrong.outcome(), Outcome::Refused(w) if w.contains("127.0.0.1")));
}

/// Every file under `dir`, recursively.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// SPEC-0353 v5 AK-12 (behaviour 12d): `git clone` with the session's options before the
/// subcommand gets the value through the helper, and the new repository keeps none of it: no file
/// under its `.git` holds the value, the token or the helper, and `origin` is the address as given.
#[test]
fn a_clone_takes_the_vault_credential_and_keeps_none_of_it() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("served");
    std::fs::create_dir_all(&root).unwrap();
    let seed = tmp.path().join("seed");
    for args in [
        &["init", "-q", "-b", "main", "seed"][..],
        &["init", "-q", "--bare", "-b", "main", "served/repo.git"],
    ] {
        ok(&git(tmp.path(), args));
    }
    for args in [
        &["config", "user.name", "T"][..],
        &["config", "user.email", "t@example.test"],
        &["commit", "-q", "--allow-empty", "-m", "one"],
        &["push", "-q", "../served/repo.git", "main"],
    ] {
        ok(&git(&seed, args));
    }
    let (port, seen) = serve(root);
    let url = format!("http://127.0.0.1:{port}/repo.git");
    let clone = |s: Option<&Session>, folder: &str| {
        let args = [
            "-c",
            "protocol.allow=never",
            "-c",
            "protocol.http.allow=always",
            "clone",
            "-q",
            "--no-recurse-submodules",
            "--",
            &url,
            folder,
        ];
        match s {
            Some(s) => git_with(tmp.path(), s, &args),
            None => git(tmp.path(), &args),
        }
    };

    // Without the session the server refuses and Git keeps no folder.
    assert!(!clone(None, "refused").status.success());
    assert!(!tmp.path().join("refused").exists());

    let s = session(port);
    let token = s
        .env()
        .into_iter()
        .find(|(k, _)| k == ferris_idea_vault::git_credential::TOKEN_ENV)
        .unwrap()
        .1;
    ok(&clone(Some(&s), "cloned"));
    assert_eq!(s.outcome(), Outcome::Given);
    let dir = s.dir().to_path_buf();
    drop(s);
    assert!(!dir.exists(), "the socket folder is removed");
    assert!(!seen.lock().unwrap().is_empty());

    let cloned = tmp.path().join("cloned");
    let log = git(&cloned, &["log", "--format=%s", "main"]);
    assert_eq!(String::from_utf8_lossy(&log.stdout).trim(), "one");
    let origin = git(
        &cloned,
        &["config", "--local", "--get", "remote.origin.url"],
    );
    assert_eq!(String::from_utf8_lossy(&origin.stdout).trim(), url);
    let helpers = git(
        &cloned,
        &["config", "--local", "--get-all", "credential.helper"],
    );
    assert!(helpers.stdout.is_empty(), "no helper in the clone");
    for file in files(&cloned.join(".git")) {
        let bytes = std::fs::read(&file).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for kept in [value().as_str(), token.as_str(), HELPER] {
            assert!(!text.contains(kept), "{} holds {kept:?}", file.display());
        }
    }
}
