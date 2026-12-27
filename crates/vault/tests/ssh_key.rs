//! `SPEC-0353` v7 AK-14: an SSH key from the vault in a private agent behind a relay that passes
//! on one signature. Needs the system's `ssh-agent`, `ssh-add` and `ssh-keygen`.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

use ferris_idea_vault::git_credential::Outcome;
use ferris_idea_vault::ssh_key::SshSession;
use zeroize::Zeroizing;

fn test_key_at(path: &Path) {
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", "vault-test", "-f"])
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success());
}

/// A key made for the test in `dir`; returns its private key text.
fn test_key(dir: &Path) -> String {
    let path = dir.join("k");
    test_key_at(&path);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    text
}

fn option<'a>(options: &'a [String], name: &str) -> &'a str {
    options
        .iter()
        .find_map(|o| o.strip_prefix(&format!("{name}=")))
        .unwrap()
}

/// `ssh-add <args>` against the relay at `socket`; whether it succeeded and what it printed.
fn ssh_add(socket: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new("ssh-add")
        .env("SSH_AUTH_SOCK", socket)
        .env("SSH_ASKPASS_REQUIRE", "never")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

/// Logs in to a `sshd` of this test, run by `ssh` itself on a pipe, with the options of the session as
/// Git's `ssh` gets them; no port, no file of the user. Whether the login worked.
fn login(work: &Path, options: &[String]) -> bool {
    let host_key = work.join("host");
    if !host_key.exists() {
        test_key_at(&host_key);
        std::fs::copy(option(options, "IdentityFile"), work.join("allowed")).unwrap();
        std::fs::write(
            work.join("sshd.conf"),
            format!(
                "HostKey {}\nAuthorizedKeysFile {}\nStrictModes no\nPidFile none\n",
                host_key.display(),
                work.join("allowed").display()
            ),
        )
        .unwrap();
    }
    let server = format!("/usr/sbin/sshd -i -f {}", work.join("sshd.conf").display());
    let mut ssh = Command::new("ssh");
    ssh.args(["-v", "-F", "/dev/null", "-o", "BatchMode=yes"])
        .args(["-o", "StrictHostKeyChecking=no", "-o"])
        .arg("UserKnownHostsFile=/dev/null")
        .args(["-o", &format!("ProxyCommand={server}")]);
    for o in options {
        ssh.args(["-o", o]);
    }
    let out = ssh.args(["vault.test", "true"]).output().unwrap();
    // Not the exit code: macOS lets a `sshd` that is not root check the key but start no session.
    let said = String::from_utf8_lossy(&out.stderr);
    eprintln!("{said}");
    said.contains("Authenticated to vault.test ") && said.contains("using \"publickey\"")
}

/// Signs `file` with the agent at `socket` and the public key `public`.
fn sign(socket: &str, public: &str, file: &Path) -> bool {
    Command::new("ssh-keygen")
        .env("SSH_AUTH_SOCK", socket)
        .args(["-Y", "sign", "-n", "file", "-f", public])
        .arg(file)
        .output()
        .unwrap()
        .status
        .success()
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|r| r.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

#[test]
fn the_key_signs_once_and_never_lies_in_a_file() {
    let work = tempfile::tempdir().unwrap();
    let key = test_key(work.path());
    let session = SshSession::start(Zeroizing::new(key.clone())).unwrap();
    let options = session.identity_options();
    assert!(options.contains(&"IdentitiesOnly=yes".to_owned()));
    let relay = option(&options, "IdentityAgent").to_owned();
    let public = option(&options, "IdentityFile").to_owned();
    let dir = session.dir().to_path_buf();
    assert!(relay.starts_with(dir.to_str().unwrap()) && public.starts_with(dir.to_str().unwrap()));
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
    for file in files_under(&dir) {
        let text = std::fs::read(&file).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&text).contains("PRIVATE KEY"),
            "{file:?}"
        );
    }
    assert_eq!(session.outcome(), Outcome::NotAsked);

    // The key list passes; changing the agent does not.
    let (listed, keys) = ssh_add(&relay, &["-L"]);
    assert!(listed && keys.contains("vault-test"), "{keys}");
    assert_eq!(keys.lines().count(), 1);
    assert!(
        !ssh_add(&relay, &["-D"]).0,
        "removing keys is not passed on"
    );

    // A file is not signed, and asking for it uses nothing up.
    let message = work.path().join("m");
    std::fs::write(&message, "one").unwrap();
    assert!(!sign(&relay, &public, &message), "a signature of a file");
    assert!(matches!(session.outcome(), Outcome::Refused(_)));

    // One login, then none.
    assert!(login(work.path(), &options), "the first login");
    assert_eq!(session.outcome(), Outcome::Given);
    assert!(!login(work.path(), &options), "a second login");
    assert_eq!(session.outcome(), Outcome::Given);

    drop(session);
    assert!(!dir.exists(), "the relay's folder is gone");
    assert!(!ssh_add(&relay, &["-L"]).0, "the relay is gone");
}

/// SPEC-0353 v12 AK-17: OpenSSH logs in with the signature of the relay that signs itself, once.
#[test]
fn openssh_logs_in_with_the_signature_of_the_relay() {
    let work = tempfile::tempdir().unwrap();
    let key = test_key(work.path());
    let life = std::time::Duration::from_secs(60);
    let session = SshSession::start_signing(&key, life).unwrap();
    let options = session.identity_options();
    let (listed, keys) = ssh_add(option(&options, "IdentityAgent"), &["-L"]);
    assert!(listed && keys.lines().count() == 1, "{keys}");
    assert!(login(work.path(), &options), "the first login");
    assert_eq!(session.outcome(), Outcome::Given);
    assert!(!login(work.path(), &options), "a second login");
}

#[test]
fn a_key_with_a_passphrase_or_no_key_is_refused() {
    assert!(SshSession::start(Zeroizing::new("not-a-key-at-all".into())).is_err());
    let work = tempfile::tempdir().unwrap();
    let path = work.path().join("p");
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "a passphrase", "-f"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(made.success());
    let key = std::fs::read_to_string(&path).unwrap();
    let refused = SshSession::start(Zeroizing::new(key)).err().unwrap();
    assert!(refused.to_string().contains("passphrase"), "{refused}");
}
