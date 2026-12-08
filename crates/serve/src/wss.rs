//! `ferris-idea serve --wss` (`SPEC-0325`): the secure WebSocket endpoint for browsers.

use std::io::{IsTerminal, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use ferris_idea_session::{Right, WorkspaceSet};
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
    /// The run folder of the control socket (`SPEC-0364` v2 behaviour 19).
    pub run_dir: Option<PathBuf>,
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
pub fn run(backend: WorkspaceSet, o: WssOptions) -> ExitCode {
    if !o.has_folder {
        return refuse(
            "--wss needs a folder: a connection is bound to one project \
             (ferris-idea serve --wss <folder>... )",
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
    let control_set = backend.clone();
    let running = match listen(config, backend) {
        Ok(r) => r,
        Err(e) => return refuse(&e.to_string()),
    };
    // The owner secret goes to the controlling terminal or to an owner-only file, never into a log:
    // a service manager or a redirect keeps standard error (SPEC-0325 v3 behaviour 12).
    // Checked after the listener's own checks, which name the missing setting first.
    let secret_out = match secret_destination(
        o.secret_file.as_deref(),
        std::io::stderr().is_terminal(),
        open_controlling_terminal,
    ) {
        Ok(out) => out,
        Err(message) => return refuse(&message),
    };
    let addr = running.addr();
    if addr.ip().is_loopback() {
        eprintln!("ferris-idea serve --wss: listening on wss://{addr}");
    } else {
        eprintln!("ferris-idea serve --wss: listening on wss://{addr}, reachable from the network");
    }
    // Shown once, like the pairing code (behaviour 12); it ends with this process.
    if let Some(secret) = running.take_owner_secret() {
        match deliver_secret(secret_out, &secret) {
            Ok(Some(path)) => eprintln!(
                "Web access secret written to {} (owner-only, valid while this process runs)",
                path.display()
            ),
            Ok(None) => {}
            Err(message) => return refuse(&message),
        }
    }
    let _control = crate::control_socket(o.run_dir.as_deref(), addr.port(), control_set);
    while !running.stopped() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    ExitCode::SUCCESS
}

const NO_TERMINAL: &str = "the web access secret would land in a log: pass --wss-secret-file <file> \
     to get it in an owner-only file";

/// Where the owner secret goes (SPEC-0325 v3 behaviour 12).
enum SecretOut<T> {
    /// The owner-only file of `--wss-secret-file`.
    File(PathBuf, std::fs::File),
    /// The controlling terminal, opened by itself: never the inherited standard error, which a
    /// wrapper (`script`, a multiplexer's pipe, a pseudo-terminal of a service runner) can copy.
    Terminal(T),
}

/// The file when one is named; otherwise the controlling terminal, and only while standard error
/// is a terminal too, so a run whose output is redirected or kept by a service manager is refused.
fn secret_destination<T>(
    file: Option<&Path>,
    stderr_is_terminal: bool,
    open_terminal: impl FnOnce() -> std::io::Result<T>,
) -> Result<SecretOut<T>, String> {
    if let Some(path) = file {
        return create_secret_file(path)
            .map(|f| SecretOut::File(path.to_path_buf(), f))
            .map_err(|e| {
                format!(
                    "cannot write the web access secret to {}: {e}",
                    path.display()
                )
            });
    }
    if !stderr_is_terminal {
        return Err(format!(
            "standard error is not a terminal, so {NO_TERMINAL}"
        ));
    }
    open_terminal()
        .map(SecretOut::Terminal)
        .map_err(|e| format!("this process has no controlling terminal ({e}), so {NO_TERMINAL}"))
}

/// Writes the secret once; answers the file's path when it went to a file.
fn deliver_secret<T: Write>(out: SecretOut<T>, secret: &str) -> Result<Option<PathBuf>, String> {
    match out {
        SecretOut::File(path, mut file) => writeln!(file, "{secret}")
            .and_then(|()| file.sync_all())
            .map(|()| Some(path.clone()))
            .map_err(|e| {
                format!(
                    "cannot write the web access secret to {}: {e}",
                    path.display()
                )
            }),
        SecretOut::Terminal(mut terminal) => {
            writeln!(terminal, "Web access secret (shown once): {secret}")
                .and_then(|()| terminal.flush())
                .map(|()| None)
                .map_err(|e| format!("cannot show the web access secret on the terminal: {e}"))
        }
    }
}

/// The controlling terminal of this process (`/dev/tty`, on Windows the console `CONOUT$`); an
/// error when there is none, as under a service manager.
fn open_controlling_terminal() -> std::io::Result<std::fs::File> {
    #[cfg(unix)]
    let device = "/dev/tty";
    #[cfg(windows)]
    let device = "CONOUT$";
    #[cfg(not(any(unix, windows)))]
    return Err(std::io::ErrorKind::Unsupported.into());
    #[cfg(any(unix, windows))]
    {
        let terminal = std::fs::OpenOptions::new().write(true).open(device)?;
        if !terminal.is_terminal() {
            return Err(std::io::Error::other(format!("{device} is not a terminal")));
        }
        Ok(terminal)
    }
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
    fn the_secret_goes_only_to_the_controlling_terminal() {
        let out = super::secret_destination(None, true, || Ok(Vec::<u8>::new())).unwrap();
        let super::SecretOut::Terminal(_) = &out else {
            panic!("the terminal is the destination")
        };
        let mut shown = Vec::new();
        let out = super::SecretOut::Terminal(&mut shown);
        assert_eq!(super::deliver_secret(out, "s3cret").unwrap(), None);
        assert_eq!(
            String::from_utf8(shown).unwrap(),
            "Web access secret (shown once): s3cret\n"
        );
    }

    #[test]
    fn without_a_terminal_the_start_is_refused_and_names_the_file_option() {
        let opened = std::cell::Cell::new(false);
        let Err(e) = super::secret_destination(None, false, || {
            opened.set(true);
            Ok(Vec::<u8>::new())
        }) else {
            panic!("refused")
        };
        assert!(e.contains("--wss-secret-file"), "{e}");
        assert!(!opened.get(), "no terminal is opened for a redirected run");
        let Err(e) = super::secret_destination(None, true, || {
            Err::<Vec<u8>, _>(std::io::ErrorKind::NotFound.into())
        }) else {
            panic!("refused")
        };
        assert!(
            e.contains("no controlling terminal") && e.contains("--wss-secret-file"),
            "{e}"
        );
    }

    #[test]
    fn a_named_file_gets_the_secret_and_no_terminal_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secret");
        let out = super::secret_destination(Some(&path), false, || -> std::io::Result<Vec<u8>> {
            panic!("no terminal for a file")
        })
        .unwrap();
        assert_eq!(
            super::deliver_secret(out, "s3cret").unwrap(),
            Some(path.clone())
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "s3cret\n");
    }

    #[test]
    fn a_folder_is_not_a_secret_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(super::create_secret_file(dir.path()).is_err());
    }
}
