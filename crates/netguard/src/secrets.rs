//! Secrets reach a workspace as files, never as environment variables (`SPEC-0387` behaviours
//! 22–23): a `tmpfs` the workspace's user cannot write, the files for it, and a check of the
//! workspace's environment that refuses credentials by name, never echoing a value.

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// Where the secrets are mounted.
pub const SECRETS_DIR: &str = "/run/ferris-idea/secrets";
/// Largest secret.
pub const MAX_SECRET: usize = 64 * 1024;
/// Largest sum of the secrets, the size of the `tmpfs`.
pub const MAX_TOTAL: usize = 1024 * 1024;

/// Why a secret or an environment was refused; names, never values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SecretError(pub String);

/// The secrets of one workspace, by file name. The values never leave this type except in
/// [`SecretFiles::files`].
#[derive(Default)]
pub struct SecretFiles {
    files: BTreeMap<String, Vec<u8>>,
}

impl std::fmt::Debug for SecretFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretFiles")
            .field("names", &self.files.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// A secret file name: `[A-Za-z0-9._-]`, 1–64 characters, not `.` or `..` (behaviour 22).
pub fn check_name(name: &str) -> Result<(), SecretError> {
    let ok = (1..=64).contains(&name.len())
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(SecretError(format!(
            "`{name}` is no secret file name: 1 to 64 of `A`–`Z`, `a`–`z`, `0`–`9`, `.`, `_`, `-`"
        )))
    }
}

impl SecretFiles {
    /// Adds a secret; `name` may name a subfolder once (`oidc/aws`).
    pub fn add(&mut self, name: &str, value: Vec<u8>) -> Result<(), SecretError> {
        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() > 2 {
            return Err(SecretError(format!("`{name}` is nested too deep")));
        }
        for p in &parts {
            check_name(p)?;
        }
        if name.len() > 100 {
            return Err(SecretError(format!(
                "`{name}` is longer than 100 characters"
            )));
        }
        // A name is a file or a folder, never both.
        let folder = format!("{}/", parts[0]);
        let clash = if parts.len() == 1 {
            self.files.keys().any(|k| k.starts_with(&folder))
        } else {
            self.files.contains_key(parts[0])
        };
        if clash {
            return Err(SecretError(format!(
                "`{}` is a file and a folder",
                parts[0]
            )));
        }
        if value.len() > MAX_SECRET {
            return Err(SecretError(format!("`{name}` is larger than 64 KiB")));
        }
        let total: usize = self
            .files
            .iter()
            .filter(|(k, _)| k.as_str() != name)
            .map(|(_, v)| v.len())
            .sum::<usize>()
            + value.len();
        if total > MAX_TOTAL {
            return Err(SecretError(
                "the secrets together are larger than 1 MiB".into(),
            ));
        }
        self.files.insert(name.to_string(), value);
        Ok(())
    }

    /// The file names.
    pub fn names(&self) -> Vec<&str> {
        self.files.keys().map(String::as_str).collect()
    }

    /// The `HostConfig.Tmpfs` entry: owned by root with mode 0555, so the workspace's user can
    /// read its files and create, change or delete none.
    pub fn tmpfs() -> Value {
        json!({ SECRETS_DIR: "rw,noexec,nosuid,nodev,size=1m,mode=0555,uid=0,gid=0" })
    }

    /// The files in name order, for the program in the container that writes them (behaviour 38).
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files.iter().map(|(k, v)| (k.as_str(), v.as_slice()))
    }
}

/// Writes one secret from its standard input, run in the container as root (behaviour 38):
/// `sh -c <script> sh <folder of the secrets> <subfolder or ""> <file name> <size> <group id>`.
/// The file belongs to root and is readable by the group only, so the workspace's user, who is no
/// owner, cannot change its mode either. It appears complete or not at all.
pub const WRITE_SCRIPT: &str = "set -eu; umask 277; d=$1${2:+/$2}; \
     if [ ! -d \"$d\" ]; then mkdir \"$d\"; chown \"0:$5\" \"$d\"; chmod 0550 \"$d\"; fi; \
     n=$1/.new; rm -f \"$n\"; head -c \"$4\" >\"$n\"; chown \"0:$5\" \"$n\"; chmod 0440 \"$n\"; \
     mv -f \"$n\" \"$d/$3\"; stat -c '%u:%g %a %s' \"$d/$3\"";

/// What [`WRITE_SCRIPT`] prints for a secret of `size` bytes that arrived as planned.
pub fn written(size: usize, gid: u32) -> String {
    format!("0:{gid} 440 {size}")
}

/// Value prefixes of credentials (SPEC-0386 behaviour 7).
const PREFIXES: [&str; 10] = [
    "sk-",
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "-----BEGIN",
];
/// Name endings that hold secrets by convention.
const SECRET_NAMES: [&str; 6] = [
    "_TOKEN",
    "_SECRET",
    "_PASSWORD",
    "_PASSWD",
    "_API_KEY",
    "_PRIVATE_KEY",
];

fn looks_like_jwt(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && v.starts_with("eyJ")
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

/// Checks a workspace's environment (behaviour 23): answers the names of the variables that hold
/// or look like a credential, never their values.
pub fn check_env<'a>(env: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<(), SecretError> {
    let mut bad = Vec::new();
    for (name, value) in env {
        let value = value.trim();
        let upper = name.to_ascii_uppercase();
        let by_value = PREFIXES.iter().any(|p| value.starts_with(p)) || looks_like_jwt(value);
        let by_name = !value.is_empty()
            && (SECRET_NAMES.iter().any(|s| upper.ends_with(s))
                || upper == "AWS_SECRET_ACCESS_KEY"
                || upper == "AWS_SESSION_TOKEN");
        if by_value || by_name {
            bad.push(name.to_string());
        }
    }
    if bad.is_empty() {
        return Ok(());
    }
    Err(SecretError(format!(
        "secrets are not passed as environment variables; put {} in a secret file under {SECRETS_DIR}",
        bad.join(", ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0387 AK-9: the secrets plan.
    #[test]
    fn secrets_are_files_the_workspace_cannot_change() {
        let mut s = SecretFiles::default();
        s.add("npmrc", b"//registry/:_authToken=abc".to_vec())
            .unwrap();
        s.add("oidc/aws", b"eyJ.x.y".to_vec()).unwrap();
        let long = format!("{}/{}", "a".repeat(60), "b".repeat(60));
        for bad in [
            "",
            ".",
            "..",
            "a b",
            "a/b/c",
            "../x",
            &"a".repeat(65),
            &long,
            "npmrc/x",
            "oidc",
        ] {
            assert!(s.add(bad, b"x".to_vec()).is_err(), "{bad:?}");
        }
        assert!(s.add("big", vec![0; MAX_SECRET + 1]).is_err());
        for i in 0..15 {
            s.add(&format!("f{i}"), vec![0; MAX_SECRET]).unwrap();
        }
        let err = s.add("f15", vec![0; MAX_SECRET]).unwrap_err();
        assert!(err.0.contains("1 MiB"), "{err}");
        assert!(!format!("{s:?}").contains("authToken"));
        let tmpfs = SecretFiles::tmpfs();
        let opts = tmpfs[SECRETS_DIR].as_str().unwrap();
        for o in ["noexec", "nosuid", "nodev", "mode=0555", "uid=0", "size=1m"] {
            assert!(opts.contains(o), "{opts}");
        }
        let files: Vec<(&str, usize)> = s.files().map(|(n, v)| (n, v.len())).collect();
        assert_eq!(files[0], ("f0", MAX_SECRET));
        assert_eq!(files.last(), Some(&("oidc/aws", 7)));
    }

    /// SPEC-0387 AK-17 (the script): the file arrives whole, with its mode, and a value is neither
    /// in the arguments nor printed. The owner needs root and is checked in the container.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_script_writes_a_file_whole() {
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        // Without root only the own group may be given, and a folder of mode 0550 takes no file.
        let script = WRITE_SCRIPT
            .replace("chown \"0:$5\"", "chgrp \"$5\"")
            .replace("chmod 0550", "chmod 0750");
        let gid = nix::unistd::getgid().as_raw();
        for (sub, name, value) in [
            ("", "npmrc", "abc"),
            ("oidc", "aws", ""),
            ("", "npmrc", "z"),
        ] {
            let mut c = std::process::Command::new("/bin/sh")
                .args(["-c", &script, "sh"])
                .arg(dir.path())
                .args([sub, name, &value.len().to_string(), &gid.to_string()])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let _ = c.stdin.take().unwrap().write_all(value.as_bytes());
            let out = c.wait_with_output().unwrap();
            assert!(out.status.success());
            let line = String::from_utf8(out.stdout).unwrap();
            assert!(
                line.trim().ends_with(&format!(" 440 {}", value.len())),
                "{line}"
            );
            let file = dir.path().join(sub).join(name);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), value);
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o440);
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    /// SPEC-0387 AK-9: the environment check names variables, never values.
    #[test]
    fn credentials_in_the_environment_are_refused_by_name() {
        assert!(
            check_env([
                ("PATH", "/usr/bin"),
                ("NODE_ENV", "dev"),
                ("GITHUB_TOKEN", "")
            ])
            .is_ok()
        );
        let err = check_env([
            ("A", "ghp_abcdef"),
            ("NPM_TOKEN", "x1"),
            ("ID", "eyJhbGciOi.eyJzdWIiOi.c2ln"),
            ("aws_secret_access_key", "wJalr"),
            ("OK", "fine"),
        ])
        .unwrap_err();
        assert!(
            err.0.contains("A, NPM_TOKEN, ID, aws_secret_access_key"),
            "{err}"
        );
        for value in ["ghp_abcdef", "x1", "eyJhbGciOi", "wJalr"] {
            assert!(!err.0.contains(value), "{err}");
        }
    }
}
