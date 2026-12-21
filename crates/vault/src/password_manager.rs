//! Entries of an existing password manager as a read-only source (`SPEC-0353` v9 behaviour 16a,
//! v10 behaviour 16b, ADR-0033 D11 and the decision of 2026-12-10 on question 5).
//!
//! The vault keeps only a reference to the manager's entry. The value is read through the
//! manager's official interface at the moment of use and never stored; nothing is ever written to
//! the manager. 1Password's program runs with a minimal environment, no input and a time limit;
//! KeePassXC is asked over its browser-integration socket ([`crate::keepassxc`]). The value goes
//! to the caller that puts it in place, never to an agent.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{VALUE_BYTES, VaultError};

/// The longest reference in bytes.
pub const MAX_REFERENCE: usize = 512;
/// How long the manager's program may take, its own unlock question included.
pub const READ_SECONDS: u64 = 120;

/// A password manager the vault reads from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Manager {
    /// 1Password, through its program `op` (`op read`).
    #[serde(rename = "1password")]
    OnePassword,
    /// KeePassXC, through its browser-integration protocol (v10).
    #[serde(rename = "keepassxc")]
    KeePassXC,
}

impl Manager {
    /// The manager named `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "1password" => Some(Manager::OnePassword),
            "keepassxc" => Some(Manager::KeePassXC),
            _ => None,
        }
    }

    /// The name used in arguments and listings.
    pub fn name(self) -> &'static str {
        match self {
            Manager::OnePassword => "1password",
            Manager::KeePassXC => "keepassxc",
        }
    }

    /// The name shown to the person.
    pub fn title(self) -> &'static str {
        match self {
            Manager::OnePassword => "1Password",
            Manager::KeePassXC => "KeePassXC",
        }
    }

    fn program_name(self) -> &'static str {
        match self {
            Manager::OnePassword if cfg!(windows) => "op.exe",
            Manager::OnePassword => "op",
            // KeePassXC is reached over its socket, not through a program.
            Manager::KeePassXC => "",
        }
    }

    /// Where the vendor's installers put the program, looked at before `PATH`: an app started
    /// from the Dock or a launcher has a short `PATH`.
    fn known_places(self) -> &'static [&'static str] {
        match self {
            Manager::OnePassword if cfg!(target_os = "macos") => {
                &["/opt/homebrew/bin/op", "/usr/local/bin/op"]
            }
            Manager::OnePassword if cfg!(unix) => &["/usr/bin/op", "/usr/local/bin/op"],
            Manager::OnePassword | Manager::KeePassXC => &[],
        }
    }
}

/// Where a reference entry's value comes from: a manager and its reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// The manager.
    pub manager: Manager,
    /// The manager's reference of the entry (`op://<vault>/<item>/[<section>/]<field>`,
    /// `keepassxc://by-uuid/<uuid>/<password|username>`).
    pub reference: String,
}

impl Source {
    /// A checked source; the reference is refused unless it names one field of one entry.
    pub fn new(manager: Manager, reference: &str) -> Result<Self, VaultError> {
        check_reference(manager, reference)?;
        Ok(Source {
            manager,
            reference: reference.to_owned(),
        })
    }

    /// The value, read from the manager now, and the entry's new sealed state when it changed
    /// (KeePassXC's association, behaviour 16b). `sealed` is what the entry holds in place of a
    /// value. Nothing is written to the manager.
    pub(crate) fn read_sealed(
        &self,
        sealed: &str,
    ) -> Result<(Zeroizing<String>, Option<Zeroizing<String>>), VaultError> {
        check_reference(self.manager, &self.reference)?;
        match self.manager {
            Manager::OnePassword => {
                let mut command = Command::new(program(self.manager)?);
                command.args(["read", "--no-newline", "--", &self.reference]);
                Ok((read_output(self.manager, command)?, None))
            }
            Manager::KeePassXC => crate::keepassxc::read(&self.reference, sealed),
        }
    }
}

fn check_reference(manager: Manager, reference: &str) -> Result<(), VaultError> {
    let refused = |why: &str| {
        VaultError::Invalid(format!(
            "`reference` is not a {} reference: {why}; nothing was stored",
            manager.title()
        ))
    };
    if reference.len() > MAX_REFERENCE {
        return Err(refused("it is longer than 512 bytes"));
    }
    if reference.chars().any(char::is_control) {
        return Err(refused("it holds a control character"));
    }
    match manager {
        Manager::KeePassXC => {
            let rest = reference
                .strip_prefix(crate::keepassxc::BY_UUID)
                .ok_or_else(|| refused("it starts with keepassxc://by-uuid/"))?;
            let (uuid, field) = rest.split_once('/').unwrap_or((rest, ""));
            if uuid.len() != 32
                || !uuid.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                || !crate::keepassxc::FIELDS.contains(&field)
            {
                return Err(refused(
                    "it has the form keepassxc://by-uuid/<32 lowercase hex digits>/<password|username>",
                ));
            }
        }
        Manager::OnePassword => {
            let rest = reference
                .strip_prefix("op://")
                .ok_or_else(|| refused("it starts with op://"))?;
            // A query (`?attribute=…`) or a second address would read something else than one
            // field's value.
            if rest.contains(['?', '#', '\\']) {
                return Err(refused("it names one field without a query"));
            }
            let parts: Vec<&str> = rest.split('/').collect();
            if !(3..=4).contains(&parts.len())
                || parts.iter().any(|p| p.trim().is_empty() || *p != p.trim())
            {
                return Err(refused(
                    "it has the form op://<vault>/<item>/[<section>/]<field>",
                ));
            }
        }
    }
    Ok(())
}

static TEST_PROGRAM: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Tests only, in builds with debug assertions: the program to run instead of the manager's own.
/// Release builds have no such switch.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn use_program_for_tests(program: Option<PathBuf>) {
    *TEST_PROGRAM.lock().unwrap_or_else(|e| e.into_inner()) = program;
}

fn program(manager: Manager) -> Result<PathBuf, VaultError> {
    if cfg!(debug_assertions)
        && let Some(p) = TEST_PROGRAM
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    {
        return Ok(p);
    }
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .unwrap_or_default();
    manager
        .known_places()
        .iter()
        .map(PathBuf::from)
        .chain(
            on_path
                .into_iter()
                // A relative entry would resolve against the current folder, a project's.
                .filter(|d| d.is_absolute())
                .map(|d| d.join(manager.program_name())),
        )
        .find(|p| is_program(p))
        .ok_or_else(|| {
            VaultError::Refused(format!(
                "{}'s program `{}` was not found; install it from the vendor to use this entry",
                manager.title(),
                manager.program_name()
            ))
        })
}

fn is_program(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file())
}

/// The environment the manager's program keeps; everything else is removed.
fn kept(name: &str) -> bool {
    matches!(
        name,
        "HOME"
            | "USER"
            | "LOGNAME"
            | "TMPDIR"
            | "LANG"
            | "XDG_RUNTIME_DIR"
            | "XDG_CONFIG_HOME"
            | "SYSTEMROOT"
            | "USERPROFILE"
            | "LOCALAPPDATA"
            | "APPDATA"
    ) || name.starts_with("OP_")
}

fn read_output(manager: Manager, mut command: Command) -> Result<Zeroizing<String>, VaultError> {
    command.env_clear();
    for (name, value) in std::env::vars_os() {
        if name.to_str().is_some_and(kept) {
            command.env(name, value);
        }
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let failed = |why: String| {
        VaultError::Refused(format!(
            "{} could not give the value: {why}; nothing was used",
            manager.title()
        ))
    };
    let mut child = command
        .spawn()
        .map_err(|e| failed(format!("its program did not start ({e})")))?;
    let mut stdout = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut out = Zeroizing::new(Vec::new());
        // One byte more than a value may have, so a longer one is refused, not cut.
        let _ = (&mut stdout)
            .take(VALUE_BYTES.1 as u64 + 2)
            .read_to_end(&mut out);
        out
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < Duration::from_secs(READ_SECONDS) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(failed(format!(
                    "its program did not answer within {READ_SECONDS} seconds"
                )));
            }
            Err(e) => return Err(failed(e.to_string())),
        }
    };
    let out = reader
        .join()
        .map_err(|_| failed("its output was not read".into()))?;
    if !status.success() {
        return Err(failed(
            "it is locked, the entry or field does not exist, or the program refused".into(),
        ));
    }
    let mut text = Zeroizing::new(
        String::from_utf8(out.to_vec()).map_err(|_| failed("the value is not text".into()))?,
    );
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    let (min, max) = VALUE_BYTES;
    if text.len() < min || text.len() > max || text.contains('\0') {
        return Err(failed(format!(
            "the value has not {min} to {max} bytes of text (shorter values cannot be redacted reliably)"
        )));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_reference_to_one_field_is_taken() {
        let m = Manager::OnePassword;
        for good in [
            "op://Private/GitHub/token",
            "op://Work/DB prod/login/password",
        ] {
            assert!(Source::new(m, good).is_ok(), "{good}");
        }
        for bad in [
            "https://example.test/x",
            "op://Private/GitHub",
            "op://Private//token",
            "op://a/b/c/d/e",
            "op://Private/GitHub/one-time password?attribute=otp",
            "op://Private/GitHub/token\n",
            "op://Private/ GitHub/token",
        ] {
            let e = Source::new(m, bad).unwrap_err().to_string();
            assert!(e.contains("not a 1Password reference"), "{bad}: {e}");
        }
        assert_eq!(Manager::from_name("1password"), Some(m));
        assert_eq!(Manager::from_name("keepass"), None);
        assert_eq!(
            serde_json::to_string(&Source::new(m, "op://a/b/c").unwrap()).unwrap(),
            r#"{"manager":"1password","reference":"op://a/b/c"}"#
        );
    }

    #[test]
    fn the_environment_keeps_only_what_the_program_needs() {
        for name in ["HOME", "USER", "OP_ACCOUNT", "OP_BIOMETRIC_UNLOCK_ENABLED"] {
            assert!(kept(name), "{name}");
        }
        for name in [
            "PATH",
            "GIT_ASKPASS",
            "LD_PRELOAD",
            "DYLD_INSERT_LIBRARIES",
            "AWS_SECRET",
        ] {
            assert!(!kept(name), "{name}");
        }
    }
}
