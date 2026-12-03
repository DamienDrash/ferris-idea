//! `ferris-idea serve --wss` (`SPEC-0325`): the secure WebSocket endpoint for browsers.

use std::io::{IsTerminal, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use ferris_idea_session::{Backend, Right};
use ferris_idea_web::{Limits, WebConfig, listen, load_server_config, normalize_origin};

/// What `--wss` was given.
pub struct WssOptions {
    /// `--listen`.
    pub addr: Option<SocketAddr>,
    /// `--allow-network`.
    pub allow_network: bool,
    /// `--wss-cert`.
    pub cert: Option<PathBuf>,
    /// `--wss-key`.
    pub key: Option<PathBuf>,
    /// `--wss-origin`.
    pub origins: Vec<String>,
    /// `--wss-rights`.
    pub rights: Option<Vec<Right>>,
    /// `--wss-secret-file`.
    pub secret_file: Option<PathBuf>,
    /// A `<folder>` was given.
    pub has_folder: bool,
}

/// The address `--wss` binds without `--listen`.
pub fn default_address() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], ferris_idea_web::DEFAULT_PORT))
}

fn refuse(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(2)
}

/// Runs the endpoint until the process ends.
pub fn run(backend: Backend, o: WssOptions) -> ExitCode {
    if !o.has_folder {
        return refuse(
            "--wss needs a folder: a connection is bound to one project \
             (ferris-idea serve --wss <folder> ...)",
        );
    }
    let (Some(cert), Some(key)) = (o.cert, o.key) else {
        return refuse("--wss needs --wss-cert and --wss-key (PEM files)");
    };
    let tls = match load_server_config(&cert, &key) {
        Ok(t) => t,
        Err(e) => return refuse(&e.to_string()),
    };
    let mut origins = Vec::with_capacity(o.origins.len());
    for origin in &o.origins {
        match normalize_origin(origin) {
            Ok(a) => origins.push(a),
            Err(e) => return refuse(&e),
        }
    }
    let config = WebConfig {
        addr: o.addr.unwrap_or_else(default_address),
        allow_network: o.allow_network,
        origins,
        tls,
        owner_rights: o.rights.unwrap_or_else(|| vec![Right::View]),
        limits: Limits::default(),
    };
    let running = match listen(config, backend) {
        Ok(r) => r,
        Err(e) => return refuse(&e.to_string()),
    };
    // The owner secret goes to a terminal or to an owner-only file, never into a log: a service
    // manager or a redirect keeps standard error (SPEC-0325 v2 behaviour 12).
    // Checked after the listener's own checks, which name the missing setting first.
    let mut secret_out = match &o.secret_file {
        Some(path) => match create_secret_file(path) {
            Ok(f) => Some((path.clone(), f)),
            Err(e) => {
                return refuse(&format!(
                    "cannot write the web access secret to {}: {e}",
                    path.display()
                ));
            }
        },
        None if std::io::stderr().is_terminal() => None,
        None => {
            return refuse(
                "standard error is not a terminal, so the web access secret would land in a log: \
                 pass --wss-secret-file <file> to get it in an owner-only file",
            );
        }
    };
    let addr = running.addr();
    if addr.ip().is_loopback() {
        eprintln!("ferris-idea serve --wss: listening on wss://{addr}");
    } else {
        eprintln!("ferris-idea serve --wss: listening on wss://{addr}, reachable from the network");
    }
    // Shown once, like the pairing code (behaviour 12); it ends with this process.
    if let Some(secret) = running.take_owner_secret() {
        match secret_out.take() {
            Some((path, mut file)) => {
                if let Err(e) = writeln!(file, "{secret}").and_then(|()| file.sync_all()) {
                    return refuse(&format!(
                        "cannot write the web access secret to {}: {e}",
                        path.display()
                    ));
                }
                eprintln!(
                    "Web access secret written to {} (owner-only, valid while this process runs)",
                    path.display()
                );
            }
            None => eprintln!("Web access secret (shown once): {secret}"),
        }
    }
    while !running.stopped() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    ExitCode::SUCCESS
}

/// Makes `path` a new owner-only file. A file left by an earlier run is replaced, since its secret
/// ended with that process; anything else at `path` (a folder) makes it fail.
fn create_secret_file(path: &Path) -> std::io::Result<std::fs::File> {
    match ferris_idea_core::private_fs::create_new(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            if std::fs::symlink_metadata(path)?.is_dir() {
                return Err(e);
            }
            std::fs::remove_file(path)?;
            ferris_idea_core::private_fs::create_new(path)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_default_address_is_loopback() {
        assert!(super::default_address().ip().is_loopback());
    }

    #[cfg(unix)]
    #[test]
    fn the_secret_file_is_owner_only_and_replaces_a_stale_one() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret");
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        drop(super::create_secret_file(&path).unwrap());
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        assert_eq!(meta.len(), 0, "the stale secret is gone");
    }

    #[test]
    fn a_folder_is_not_a_secret_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(super::create_secret_file(dir.path()).is_err());
    }
}
