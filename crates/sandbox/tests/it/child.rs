//! Starting this test program as the sandboxed child (`super::sandbox_child`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Stdio;

use ferris_idea_sandbox::{Policy, SandboxCommand, SandboxError, ValidPolicy};

/// The folder of this test program, which the child needs to read.
pub fn exe_dir() -> PathBuf {
    std::fs::canonicalize(std::env::current_exe().unwrap())
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// A policy with this program's folder as a read root.
pub fn policy(write: &[PathBuf], hosts: &[String]) -> ValidPolicy {
    Policy {
        read: vec![exe_dir()],
        write: write.to_vec(),
        hosts: hosts.to_vec(),
        listen_loopback: false,
        keychain: false,
    }
    .validate(std::env::var_os("HOME").map(PathBuf::from).as_deref())
    .unwrap()
}

/// Runs `actions` in the sandbox; the outcome of each (`ok` or `denied …`), or the refusal.
pub fn run(
    policy: ValidPolicy,
    actions: &[String],
) -> Result<BTreeMap<String, String>, SandboxError> {
    let mut cmd = SandboxCommand::new(policy, std::env::current_exe().unwrap())
        .args([
            "sandbox_child",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("FERRIS_IDEA_SANDBOX_CHILD", actions.join(";"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(l) = option_env!("CARGO_BIN_EXE_ferris-idea-sandbox-launch") {
        cmd = cmd.launcher(l);
    }
    let child = cmd.spawn()?;
    let out = child.child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let results: BTreeMap<String, String> = text
        .lines()
        .filter_map(|l| l.find("RESULT ").map(|i| &l[i + 7..]))
        .filter_map(|l| l.split_once(' '))
        .map(|(a, r)| (a.to_string(), r.to_string()))
        .collect();
    assert_eq!(
        results.len(),
        actions.len(),
        "status {}, stdout {text}, stderr {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(results)
}

/// A pseudo-terminal created outside the sandbox, standing in for one of the person's terminals
/// (SPEC-0347 v3.9 AK-20): `script` holds a new pair open while its shell sleeps; the path is the
/// terminal's name, which the shell printed. Ended when dropped.
pub struct OutsideTerminal {
    child: std::process::Child,
    pub path: String,
}

impl OutsideTerminal {
    pub fn new() -> Self {
        use std::io::BufRead;
        let shell = "tty; sleep 60";
        let mut c = std::process::Command::new("/usr/bin/script");
        if cfg!(target_os = "macos") {
            c.args(["-q", "/dev/null", "/bin/sh", "-c", shell]);
        } else {
            c.args(["-qec", shell, "/dev/null"]);
        }
        let mut child = c
            .env("SHELL", "/bin/sh")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .expect("script starts");
        let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
        let path = lines
            .find_map(|l| {
                let l = l.ok()?;
                let i = l.find("/dev/")?;
                Some(l[i..].trim().to_string())
            })
            .expect("script prints the terminal's name");
        Self { child, path }
    }
}

impl Drop for OutsideTerminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
