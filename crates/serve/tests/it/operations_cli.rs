//! SPEC-0386 v2 AK-12 to AK-14: `ferris-idea-serve selfhost --config`, `export` and
//! `--deprecations` as real processes.

#[cfg(unix)]
use std::io::{BufRead, BufReader};
#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use crate::wss_serve::{Certs, certs, free_port};

fn serve(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn ak14_the_deprecation_register_is_listed() {
    let out = serve(&["--deprecations"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "no removals are announced\n"
    );
}

#[cfg(unix)]
pub(crate) fn mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A data folder with one project, and an owner-only configuration file pointing at it.
#[cfg(unix)]
pub(crate) fn setup(root: &Path, c: &Certs, port: u16, extra: &str) -> (PathBuf, PathBuf) {
    let data = root.join("data");
    std::fs::create_dir_all(data.join("projects/demo")).unwrap();
    mode(&data, 0o700);
    std::fs::write(data.join("projects/demo/a.txt"), "hello\n").unwrap();
    let file = root.join("selfhost.toml");
    std::fs::write(
        &file,
        format!(
            "[server]\nlisten = \"127.0.0.1:{port}\"\ndata_dir = \"{}\"\ntls_cert = \"{}\"\n\
             tls_key = \"{}\"\n\n[organisation]\nid = \"acme\"\n{extra}",
            data.display(),
            c.cert.display(),
            c.key.display()
        ),
    )
    .unwrap();
    mode(&file, 0o600);
    (data, file)
}

#[cfg(unix)]
#[test]
fn ak12_a_file_with_problems_does_not_start_and_never_echoes_a_value() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let (_, file) = setup(
        &root,
        &c,
        free_port(),
        "ai_key = \"sk-not-a-reference\"\ncolour = 1\n",
    );
    let out = serve(&["selfhost", "--config", file.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(err.contains("organisation.ai_key"), "{err}");
    assert!(err.contains("organisation.colour"), "{err}");
    assert!(!err.contains("sk-not-a-reference"), "{err}");
    // Readable by others: refused naming the mode.
    let (_, file) = setup(&root, &c, free_port(), "");
    mode(&file, 0o644);
    let out = serve(&["selfhost", "--config", file.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(err.contains("0644"), "{err}");
}

/// `selfhost` of `file` once it listens, with what it said until then; `env` for its environment.
#[cfg(unix)]
pub(crate) fn selfhost(file: &Path, env: &[(&str, &Path)]) -> (Kill, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"));
    command.args(["selfhost", "--config"]).arg(file);
    command.envs(env.iter().copied());
    listening(command)
}

/// The same server for a file that lets people start workspaces, except that it keeps
/// [`crate::kept_backend`] for them and not its own program.
#[cfg(unix)]
pub(crate) fn with_small_backend(file: &Path) -> (Kill, String) {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["workspace_process::the_server", "--exact", "--nocapture"]);
    command.env(crate::workspace_process::FILE, file);
    listening(command)
}

#[cfg(unix)]
fn listening(mut command: Command) -> (Kill, String) {
    let mut child = Kill(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut err = BufReader::new(child.0.stderr.take().unwrap());
    let (mut said, mut line) = (String::new(), String::new());
    let t0 = Instant::now();
    while !line.starts_with("Web access secret written to ") {
        assert!(t0.elapsed() < Duration::from_secs(20), "no start: {said}");
        line.clear();
        if err.read_line(&mut line).unwrap() == 0 {
            panic!("the process ended: {said}");
        }
        said.push_str(&line);
    }
    std::thread::spawn(move || {
        let mut sink = String::new();
        while matches!(err.read_line(&mut sink), Ok(n) if n > 0) {
            sink.clear();
        }
    });
    (child, said)
}

#[cfg(unix)]
#[test]
fn ak12_selfhost_serves_the_projects_of_the_data_folder() {
    use ferris_idea_session::{ClientSession, ErrorCode};
    use ferris_idea_web::client::connect;
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let port = free_port();
    let (data, file) = setup(&root, &c, port, "");
    let (_child, said) = selfhost(&file, &[]);
    // The start summary, without secrets (behaviour 10).
    assert!(said.contains("server.listen = 127.0.0.1:"), "{said}");
    assert!(said.contains("organisation.ai = off (default)"), "{said}");
    // What is checked but has no effect yet is named (behaviour 10a).
    assert!(
        said.contains(
            "not enforced yet: organisation.ai_providers; organisation.max_role lets nobody"
        ),
        "{said}"
    );
    // The owner secret lies in the data folder, owner-only (behaviour 6).
    let secret_file = data.join("secrets/owner-secret");
    use std::os::unix::fs::PermissionsExt;
    let m = std::fs::metadata(&secret_file)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(m & 0o777, 0o600);
    let secret = std::fs::read_to_string(&secret_file).unwrap();
    assert!(!said.contains(secret.trim()), "the secret is not logged");
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let origin = format!("https://localhost:{port}");
    let (transport, answer) = connect(addr, "localhost", &c.ca, &origin, secret.trim()).unwrap();
    assert_eq!(answer["as"], "owner");
    let project = data.join("projects/demo");
    let mut session =
        ClientSession::open(transport, &project.display().to_string(), "t", "h", None).unwrap();
    assert_eq!(session.open_doc("a.txt").unwrap().text(), "hello\n");
    // View-only: no change and no terminal (behaviour 10a).
    for (method, params) in [
        ("fs.write", json!({"path": "a.txt", "text": "x"})),
        ("term.open", json!({"cols": 80, "rows": 24})),
    ] {
        let denied = session.call(method, params).unwrap_err();
        assert_eq!(denied.code, ErrorCode::NotGranted, "{method}: {denied}");
    }
    // The session's audit lines and the policy of the file are records of the sealed audit log in
    // the data folder, which the export carries (SPEC-0385 behaviour 52, SPEC-0386 behaviour 17).
    assert!(!data.join("audit/remote/audit.jsonl").exists());
    let log = crate::sealed_audit(&data);
    assert!(log.contains("\"action\":\"fs.write\""), "{log}");
    assert!(log.contains("\"action\":\"policy.ai\""), "{log}");
}

/// SPEC-0385 behaviours 1, 7 and 52: a provider whose secret the server cannot read does not start
/// it, a file others can read is named without its content, and neither does a server whose address
/// is no host name a provider could send people back to.
#[cfg(unix)]
#[test]
fn a_provider_the_server_cannot_offer_does_not_start() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let secret = |name: &str, bits: u32| {
        let path = root.join(name);
        std::fs::write(&path, "hunter2\n").unwrap();
        mode(&path, bits);
        format!("file:{}", path.display())
    };
    let (open, closed) = (secret("open", 0o644), secret("closed", 0o600));
    for (reference, origin, says) in [
        ("vault:oidc/corp", None, "cannot open the vault"),
        (&open, None, "0644"),
        (&closed, Some("https://192.0.2.1"), "server.origin"),
    ] {
        let provider = format!(
            "\n[identity.provider.corp]\nissuer = \"https://id.example\"\nclient_id = \"ide\"\n\
             client_secret = \"{reference}\"\nsubjects = [\"42\"]\n"
        );
        let (_, file) = setup(&root, &c, free_port(), &provider);
        if let Some(origin) = origin {
            let text = std::fs::read_to_string(&file).unwrap();
            let named = text.replace("[server]\n", &format!("[server]\norigin = \"{origin}\"\n"));
            std::fs::write(&file, named).unwrap();
        }
        let out = serve(&["selfhost", "--config", file.to_str().unwrap()]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{err}");
        let refusal: String = err.lines().filter(|l| l.starts_with("error:")).collect();
        assert!(
            refusal.contains("identity") && refusal.contains(says),
            "{err}"
        );
        assert!(!err.contains("hunter2"), "{err}");
    }
}

/// `SPEC-0387` AK-18 (behaviours 41, 42) on the real process: a preview host gets the previews' own
/// certificate and the proxy, which knows no port yet; the IDE stays where it was. A domain that is not
/// a site of its own ends the start before anything listens.
#[cfg(unix)]
#[test]
fn preview_hosts_are_answered_beside_the_ide() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    std::fs::create_dir(root.join("p")).unwrap();
    let own = crate::wss_serve::certs_for(&root.join("p"), "*.ferris-preview.test");
    let with = |domain: &str| {
        let port = free_port();
        let section = format!(
            "\n[previews]\ndomain = \"{domain}\"\ntls_cert = \"{}\"\ntls_key = \"{}\"\n",
            own.cert.display(),
            own.key.display()
        );
        let (_, file) = setup(&root, &c, port, &section);
        let text = std::fs::read_to_string(&file).unwrap();
        let origin = "[server]\norigin = \"https://ide.example.test\"\n";
        std::fs::write(&file, text.replace("[server]\n", origin)).unwrap();
        (file, std::net::SocketAddr::from(([127, 0, 0, 1], port)))
    };
    let (file, addr) = with("previews.example.test");
    let out = serve(&["selfhost", "--config", file.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(err.contains("error: previews.domain"), "{err}");
    assert!(std::net::TcpStream::connect(addr).is_err());

    let (file, addr) = with("ferris-preview.test");
    let (_server, _) = selfhost(&file, &[]);
    let ask = |name: &str, host: &str, ca: &Path| {
        let request = format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n");
        ferris_idea_web::client::exchange(addr, name, ca, &request)
    };
    let host = "p3000-k3x9q2m7ab.ferris-preview.test";
    let answer = ask(host, host, &own.ca).unwrap();
    assert!(answer.starts_with("HTTP/1.1 421"), "{answer}");
    assert!(ask(host, host, &c.ca).is_err(), "not the IDE's certificate");
    let ide = format!("localhost:{}", addr.port());
    let answer = ask("localhost", &ide, &c.ca).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let answer = ask("localhost", host, &c.ca).unwrap();
    assert!(answer.starts_with("HTTP/1.1 421"), "{answer}");
}

/// `SPEC-0387` AK-18 (v5.14, behaviour 24) on the real process: with an audience and workspaces the
/// issuer's documents answer without a sign-in and hold the public key only; else there is no issuer.
#[cfg(unix)]
#[test]
fn the_issuers_documents_are_there_only_with_an_audience() {
    use serde_json::Value;
    let paths = ["/oidc/.well-known/openid-configuration", "/oidc/jwks"];
    for (audience, role, there) in [
        (true, "runner", true),
        (false, "runner", false),
        (true, "viewer", false),
    ] {
        // A socket's path must stay short.
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let root = dir.path().canonicalize().unwrap();
        let c = certs(&root);
        let port = free_port();
        let entries = "\n[workspaces.oidc_audiences]\naws = \"sts.amazonaws.com\"\n";
        let section = format!(
            "\n[workspaces]\nengine = \"{}/nobody.sock\"\n{}",
            root.display(),
            if audience { entries } else { "" }
        );
        let (data, file) = setup(&root, &c, port, &section);
        let text = std::fs::read_to_string(&file).unwrap();
        let text = text
            .replace(
                "[server]\n",
                "[server]\norigin = \"https://ide.example.test\"\n",
            )
            .replace(
                "[organisation]\n",
                &format!("[organisation]\nmax_role = \"{role}\"\n"),
            );
        assert!(text.contains(role) && text.contains("origin"), "{text}");
        std::fs::write(&file, text).unwrap();
        let (_server, _) = with_small_backend(&file);
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let ask = |path: &str| {
            let request = format!("GET {path} HTTP/1.1\r\nHost: ide.example.test\r\n\r\n");
            let answer = ferris_idea_web::client::exchange(addr, "localhost", &c.ca, &request);
            let answer = answer.unwrap();
            let (head, body) = answer.split_once("\r\n\r\n").unwrap();
            (head.to_owned(), body.to_owned())
        };
        let key = data.join("keys/oidc-signing.json");
        if !there {
            for path in paths {
                assert!(ask(path).0.starts_with("HTTP/1.1 404"), "{path}");
            }
            assert!(!key.exists(), "a key nobody uses");
            continue;
        }
        let read = |path: &str| -> Value {
            let (head, body) = ask(path);
            assert!(head.starts_with("HTTP/1.1 200"), "{head}");
            assert!(head.contains("application/json"), "{head}");
            serde_json::from_str(&body).unwrap()
        };
        let about = read(paths[0]);
        assert_eq!(about["issuer"], "https://ide.example.test/oidc");
        assert_eq!(about["jwks_uri"], "https://ide.example.test/oidc/jwks");
        let keys = read(paths[1]);
        let keys = keys["keys"].as_array().unwrap();
        assert_eq!(keys.len(), 1);
        assert!(keys[0]["x"].is_string() && keys[0].get("d").is_none());
        assert!(ask("/oidc/").0.starts_with("HTTP/1.1 404"));
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&key).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// A server that lets people start workspaces keeps its own program for them before it listens, and does not
/// start when it cannot (`SPEC-0386` behaviour 72).
#[cfg(unix)]
#[test]
fn a_server_that_cannot_keep_its_program_does_not_start() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let (data, file) = setup(&root, &c, free_port(), "max_role = \"runner\"\n");
    // Where its folder would be.
    std::fs::write(data.join("runtime"), "").unwrap();
    let out = serve(&["selfhost", "--config", file.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err}");
    assert!(err.contains("the backend cannot be kept"), "{err}");
}

/// Ends the server when the test ends, passed or failed.
#[cfg(unix)]
pub(crate) struct Kill(pub(crate) std::process::Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
#[test]
fn ak13_export_writes_a_verified_archive_without_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let (data, file) = setup(&root, &c, free_port(), "");
    std::fs::create_dir_all(data.join("secrets")).unwrap();
    std::fs::write(data.join("secrets/owner-secret"), "s\n").unwrap();
    let archive = root.join("acme.tar");
    let (config, out_arg) = (file.to_str().unwrap(), archive.to_str().unwrap());
    let out = serve(&["export", "--config", config, "--out", out_arg]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(err.contains("left out: secrets (secret)"), "{err}");
    let manifest = ferris_idea_operations::export::verify(&archive).unwrap();
    assert_eq!(manifest.organisation, "acme");
    assert_eq!(manifest.product_version, ferris_idea_core::release::VERSION);
    assert!(
        manifest
            .entries
            .iter()
            .any(|e| e.path == "projects/demo/a.txt")
    );
    assert!(
        !manifest
            .entries
            .iter()
            .any(|e| e.path.starts_with("secrets"))
    );
    // An existing archive is never overwritten.
    let again = serve(&["export", "--config", config, "--out", out_arg]);
    assert_eq!(again.status.code(), Some(1), "{again:?}");
    // Each export is an audit event (behaviour 30), the refused one too; no key file goes along.
    assert!(
        !manifest
            .entries
            .iter()
            .any(|e| e.path.starts_with("identity-keys"))
    );
    let log = crate::sealed_audit(&data);
    let exports: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("\"action\":\"export\""))
        .collect();
    assert_eq!(exports.len(), 4, "{log}");
    assert!(exports[0].contains("\"outcome\":\"failed\""), "{log}");
    assert!(exports[2].contains("\"outcome\":\"ok\""), "{log}");
}
