//! `ferris-idea serve --wss` (`SPEC-0325`): the secure WebSocket endpoint for browsers.

use std::io::{IsTerminal, Write};
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use ferris_idea_identity::service::Identity;
use ferris_idea_identity::webauthn::RelyingParty;
use ferris_idea_operations::selfhost::ProviderSettings;
use ferris_idea_session::{Right, WorkspaceSet};
use ferris_idea_web::passkey::{Audit, Passkeys};
use ferris_idea_web::signed_in::SignedIn;
use ferris_idea_web::{Limits, WebConfig, listen_beside, load_server_config, normalize_origin};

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
    /// The identity of the server: people sign in with passkeys (`SPEC-0385` behaviour 52).
    pub identity: Option<Arc<Identity>>,
    /// The identity providers people may sign in through; none by default.
    pub providers: Vec<ProviderSettings>,
    /// The documents of the OIDC issuer (`SPEC-0387` behaviour 24); none by default.
    pub documents: Option<ferris_idea_web::Documents>,
    /// The preview hosts served beside the IDE (`SPEC-0387` behaviour 42); none by default.
    #[cfg(unix)]
    pub previews: Option<(
        Arc<crate::previews::Desk>,
        ferris_idea_web::previews::Previews,
    )>,
}

/// The address `--wss` binds without `--listen`.
pub fn default_address() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], ferris_idea_web::DEFAULT_PORT))
}

fn refuse(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(2)
}

/// The relying party of the passkey routes (`SPEC-0385` behaviour 10): the first `--wss-origin`,
/// or `localhost` on the listener's port. An IP address cannot be one.
fn relying_party(origins: &[String], port: u16) -> Option<RelyingParty> {
    let (host, port) = match origins.first() {
        Some(authority) => {
            let (host, port) = authority.rsplit_once(':')?;
            (host, port.parse().ok()?)
        }
        None => ("localhost", port),
    };
    let named = port != 0 && !host.starts_with('[') && host.parse::<IpAddr>().is_err();
    named.then(|| RelyingParty::new(host, port))
}

/// What the endpoint needs to admit people signed in on this server: at most `rights`, less the
/// step-up of behaviour 24, and each sign-in an audit record.
fn signed_in(
    identity: &Arc<Identity>,
    rp: RelyingParty,
    rights: Vec<Right>,
    providers: &[ProviderSettings],
) -> Result<SignedIn, String> {
    let (names, log) = (Arc::clone(identity), Arc::clone(identity));
    let review = Arc::clone(identity);
    let audit: Audit = Arc::new(
        move |actor: &str, action: &str, target: &str, outcome: &str, address: &str| {
            crate::identity::record_as(&log, actor, address, action, target, outcome)
        },
    );
    let oidc = crate::providers::open(identity, audit.clone(), &rp.origin, providers)?;
    let passkeys = Passkeys {
        desk: Arc::new(identity.desk(rp)),
        audit,
    };
    let door = SignedIn::new(
        identity.sessions(),
        Arc::new(move || review.review_sessions()),
        Arc::new(move |id: &str| names.person_name(id)),
        rights,
        passkeys,
    );
    Ok(SignedIn { oidc, ..door })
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
    let addr = o.addr.unwrap_or_else(default_address);
    let rights = o.rights.unwrap_or_else(|| vec![Right::View]);
    let rp = relying_party(&origins, addr.port());
    let signed_in = match (&o.identity, &rp) {
        (Some(identity), Some(rp)) => {
            match signed_in(identity, rp.clone(), rights.clone(), &o.providers) {
                Ok(s) => Some(s),
                Err(e) => return refuse(&e),
            }
        }
        _ if !o.providers.is_empty() => {
            return refuse(
                "an identity provider needs the server's own https origin with a host name \
                 (server.origin) to send people back to",
            );
        }
        _ => None,
    };
    let config = WebConfig {
        addr,
        allow_network: o.allow_network,
        origins,
        tls,
        owner_rights: rights,
        signed_in,
        limits: Limits::default(),
    };
    let control_set = backend.clone();
    #[cfg(unix)]
    let (desk, previews) = o.previews.unzip();
    let listening = listen_beside(
        config,
        backend,
        #[cfg(unix)]
        previews,
        o.documents,
    );
    let running = match listening {
        Ok(r) => r,
        Err(e) => return refuse(&e.to_string()),
    };
    // The owner secret goes to the controlling terminal or to an owner-only file, never into a log:
    // a service manager or a redirect keeps standard error (SPEC-0325 v3 behaviour 12).
    // Checked after the listener's own checks, which name the missing setting first.
    let secret_out = match secret_destination(
        &WEB_ACCESS,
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
    if o.identity.is_some() {
        match rp {
            Some(rp) => eprintln!("People sign in with passkeys at {}", rp.origin),
            None => eprintln!(
                "Passkeys need a host name: name the first --wss-origin https://name[:port]"
            ),
        }
    }
    // Shown once, like the pairing code (behaviour 12); it ends with this process.
    if let Some(secret) = running.take_owner_secret() {
        match deliver_secret(&WEB_ACCESS, secret_out, &secret) {
            Ok(Some(path)) => eprintln!(
                "Web access secret written to {} (owner-only, valid while this process runs)",
                path.display()
            ),
            Ok(None) => {}
            Err(message) => return refuse(&message),
        }
    }
    #[cfg(unix)]
    let published =
        desk.map(|desk| Box::new(move || desk.published()) as crate::control::Published);
    #[cfg(not(unix))]
    let published = None;
    let _control = crate::control_socket(o.run_dir.as_deref(), addr.port(), control_set, published);
    while !running.stopped() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    ExitCode::SUCCESS
}

/// A secret shown once: how it is named to the person, and the option that sends it to a file.
pub(crate) struct Secret {
    /// "Web access secret".
    pub title: &'static str,
    /// `--wss-secret-file`.
    pub option: &'static str,
}

impl Secret {
    fn named(&self) -> String {
        format!("the {}", self.title.to_lowercase())
    }

    fn no_terminal(&self) -> String {
        format!(
            "{} would land in a log: pass {} <file> to get it in an owner-only file",
            self.named(),
            self.option
        )
    }
}

/// The owner credential of the endpoint.
const WEB_ACCESS: Secret = Secret {
    title: "Web access secret",
    option: "--wss-secret-file",
};

/// Where the owner secret goes (SPEC-0325 v3 behaviour 12).
pub(crate) enum SecretOut<T> {
    /// The owner-only file of `--wss-secret-file`.
    File(PathBuf, std::fs::File),
    /// The controlling terminal, opened by itself: never the inherited standard error, which a
    /// wrapper (`script`, a multiplexer's pipe, a pseudo-terminal of a service runner) can copy.
    Terminal(T),
}

/// The file when one is named; otherwise the controlling terminal, and only while standard error
/// is a terminal too, so a run whose output is redirected or kept by a service manager is refused.
pub(crate) fn secret_destination<T>(
    secret: &Secret,
    file: Option<&Path>,
    stderr_is_terminal: bool,
    open_terminal: impl FnOnce() -> std::io::Result<T>,
) -> Result<SecretOut<T>, String> {
    if let Some(path) = file {
        return create_secret_file(path)
            .map(|f| SecretOut::File(path.to_path_buf(), f))
            .map_err(|e| format!("cannot write {} to {}: {e}", secret.named(), path.display()));
    }
    if !stderr_is_terminal {
        return Err(format!(
            "standard error is not a terminal, so {}",
            secret.no_terminal()
        ));
    }
    open_terminal().map(SecretOut::Terminal).map_err(|e| {
        format!(
            "this process has no controlling terminal ({e}), so {}",
            secret.no_terminal()
        )
    })
}

/// Writes the secret once; answers the file's path when it went to a file.
pub(crate) fn deliver_secret<T: Write>(
    secret: &Secret,
    out: SecretOut<T>,
    value: &str,
) -> Result<Option<PathBuf>, String> {
    match out {
        SecretOut::File(path, mut file) => writeln!(file, "{value}")
            .and_then(|()| file.sync_all())
            .map(|()| Some(path.clone()))
            .map_err(|e| format!("cannot write {} to {}: {e}", secret.named(), path.display())),
        SecretOut::Terminal(mut terminal) => {
            writeln!(terminal, "{} (shown once): {value}", secret.title)
                .and_then(|()| terminal.flush())
                .map(|()| None)
                .map_err(|e| format!("cannot show {} on the terminal: {e}", secret.named()))
        }
    }
}

/// The controlling terminal of this process (`/dev/tty`, on Windows the console `CONOUT$`); an
/// error when there is none, as under a service manager.
pub(crate) fn open_controlling_terminal() -> std::io::Result<std::fs::File> {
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

/// `SPEC-0385` AK-37 (behaviour 22): the endpoint holds its sessions against the people store of
/// its state folder, which the command line changes in another process.
#[test]
fn the_endpoint_ends_the_sessions_of_a_person_removed_by_another_process() {
    use ferris_idea_identity::sessions::Method;
    let state = tempfile::tempdir().unwrap();
    let identity = crate::identity::open(state.path(), true).unwrap();
    let other = crate::identity::open(state.path(), true).unwrap();
    let now = crate::identity::now();
    let ada = other.add_person("Ada", now, &|_, _| true).unwrap();
    let rp = RelyingParty::new("localhost", 1);
    let door = signed_in(&identity, rp, Vec::new(), &[]).unwrap();
    let method = Method::Oidc("corp".into());
    let cookie = door.sessions.create(&ada, method, now).unwrap();
    assert!(door.admit(&cookie, now).is_ok());
    other.remove_person(&ada, now, &|_, _| true).unwrap();
    assert!(door.admit(&cookie, now).is_err());
    assert_eq!(door.sessions.counts(now), Default::default());
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_relying_party_is_the_first_named_origin_or_localhost() {
        let rp = |origins: &[&str], port| {
            let origins: Vec<String> = origins.iter().map(|o| (*o).to_owned()).collect();
            super::relying_party(&origins, port).map(|rp| (rp.id, rp.origin))
        };
        let of = |id: &str, origin: &str| Some((id.to_owned(), origin.to_owned()));
        assert_eq!(rp(&[], 47110), of("localhost", "https://localhost:47110"));
        assert_eq!(
            rp(&["ide.test:443", "other.test:8443"], 47110),
            of("ide.test", "https://ide.test")
        );
        assert_eq!(
            rp(&["ide.test:8443"], 1),
            of("ide.test", "https://ide.test:8443")
        );
        assert_eq!(rp(&["192.0.2.1:443"], 1), None);
        assert_eq!(rp(&["[::1]:443"], 1), None);
        assert_eq!(rp(&[], 0), None);
    }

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
        let out =
            super::secret_destination(&super::WEB_ACCESS, None, true, || Ok(Vec::<u8>::new()))
                .unwrap();
        let super::SecretOut::Terminal(_) = &out else {
            panic!("the terminal is the destination")
        };
        let mut shown = Vec::new();
        let out = super::SecretOut::Terminal(&mut shown);
        assert_eq!(
            super::deliver_secret(&super::WEB_ACCESS, out, "s3cret").unwrap(),
            None
        );
        assert_eq!(
            String::from_utf8(shown).unwrap(),
            "Web access secret (shown once): s3cret\n"
        );
    }

    #[test]
    fn without_a_terminal_the_start_is_refused_and_names_the_file_option() {
        let opened = std::cell::Cell::new(false);
        let Err(e) = super::secret_destination(&super::WEB_ACCESS, None, false, || {
            opened.set(true);
            Ok(Vec::<u8>::new())
        }) else {
            panic!("refused")
        };
        assert!(e.contains("--wss-secret-file"), "{e}");
        assert!(!opened.get(), "no terminal is opened for a redirected run");
        let Err(e) = super::secret_destination(&super::WEB_ACCESS, None, true, || {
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
        let out = super::secret_destination(
            &super::WEB_ACCESS,
            Some(&path),
            false,
            || -> std::io::Result<Vec<u8>> { panic!("no terminal for a file") },
        )
        .unwrap();
        assert_eq!(
            super::deliver_secret(&super::WEB_ACCESS, out, "s3cret").unwrap(),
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
