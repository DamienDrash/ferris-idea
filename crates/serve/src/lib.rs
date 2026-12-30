//! `ferris-idea serve` (`SPEC-0317` v2 detail 6, `ADR-0026`, M10.3): the headless backend of a
//! remote project. `--stdio` speaks the session protocol on standard input and output (the SSH
//! channel); standard error carries log lines only. `--attach <session>` bridges standard input
//! and output to a waiting session's reattach socket. `--pair` (`SPEC-0321`) starts the encrypted
//! listener for hosts without SSH, on loopback unless the network is explicitly allowed; without it
//! nothing listens on the network. `--wss` (`SPEC-0325`) starts the secure WebSocket endpoint for
//! browsers: TLS only, authenticated, on loopback unless the network is explicitly allowed.

// A message that goes around the cleaner of `terminal_text` is an error (`SPEC-0366` v7).
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]

// The messages of every file below are cleaned at a terminal (`SPEC-0366` v7 behaviour 21): the
// printing macros here are those of `terminal_text`, not those of the standard library.
macro_rules! println {
    ($($text:tt)*) => {
        ferris_idea_core::clean_println!($($text)*)
    };
}
macro_rules! eprintln {
    ($($text:tt)*) => {
        ferris_idea_core::clean_eprintln!($($text)*)
    };
}
macro_rules! eprint {
    ($($text:tt)*) => {
        ferris_idea_core::clean_eprint!($($text)*)
    };
}

pub mod control;
pub mod device;
pub mod identity;
pub mod inner;
pub mod leaving;
pub mod operations;
pub mod pair;
mod people;
#[cfg(unix)]
pub mod previews;
mod providers;
pub mod rooms;
#[cfg(unix)]
pub mod workspaces;
pub mod wss;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_session::{Backend, BackendConfig, Transport, WorkspaceSet};

/// Whether `arg` asks for the usage: `--help` or `-h` (`SPEC-0321` v6 behaviour 1a).
pub fn is_help(arg: &str) -> bool {
    matches!(arg, "-h" | "--help")
}

/// The usage of `ferris-idea serve` (and `ferris-idea-serve serve`), printed by `--help`
/// (`SPEC-0321` v6 behaviour 1a): every option the parser accepts.
pub const SERVE_USAGE: &str = "\
usage: ferris-idea serve [<folder>…] --stdio [--state-dir <dir>] [--run-dir <dir>] [--reattach-minutes <n>]
       ferris-idea serve <folder>… --pair [--listen <addr>:<port>] [--allow-network] [--new-device]
                      [--grant <rights>] [--grant-workspaces <ids>] [--key-file] [--qr]
                      [--relay <host>:<port> --relay-key <hex>]
       ferris-idea serve <folder>… --wss --wss-cert <file> --wss-key <file> --wss-origin <origin>…
                      [--wss-rights <rights>] [--wss-secret-file <file>] [--listen <addr>:<port>]
                      [--allow-network]
       ferris-idea serve --attach <session> [--run-dir <dir>]
       ferris-idea serve <folder> --workspace --run-dir <dir>
       ferris-idea serve --add-workspace <folder> | --remove-workspace <id or folder>
                      [--listen <addr>:<port>] [--run-dir <dir>]
       ferris-idea serve --devices | --revoke <fingerprint> | --rights <fingerprint> <rights>
                      | --device-log | --device-log-of <fingerprint> | --access-off  [--key-file]
       ferris-idea serve --grant-workspace <fingerprint> <folder> <rights>
                      | --revoke-workspace <fingerprint> <folder>  [--key-file]
       ferris-idea serve --people | --add-person <name>
                      | --passkeys <person id> | --remove-person <person id>
                      | --remove-passkey <person id> <passkey> [--last-passkey]
                      | --make-admin <person id> | --revoke-admin <person id>
                      | --enrol <person id> [--enrol-minutes <n>] [--enrol-file <file>]
                      [--state-dir <dir>] [--key-file]
       ferris-idea serve --audit-head [--state-dir <dir>] [--key-file]
       ferris-idea serve --help
(ferris-idea-serve serve … takes the same arguments.)

The headless backend of a remote project.
modes:
  --stdio                     speak the session protocol on standard input and output (SSH)
  --pair                      listen for paired devices, encrypted; loopback unless allowed
  --wss                       serve browsers over secure WebSocket; TLS only, authenticated
  --attach <session>          bridge standard input and output to a waiting session, or with
                              the name workspace to the backend of --workspace
  --workspace                 the backend inside a self-hosted server's container; listens only on
                              a socket in the new folder --run-dir and starts no AI agent
several folders are served as separate workspaces (at most 16); a session opens one of them
workspaces of a running --pair or --wss process:
  --add-workspace <folder>    serve one more folder (the process of --listen, or the only one)
  --remove-workspace <id>     stop serving a workspace (its id or folder); its sessions end
options:
  --state-dir <dir>           folder of the key store and the audit log (default: settings folder)
  --run-dir <dir>             folder of the reattach sockets
  --reattach-minutes <n>      how long a session waits to be reattached, 1 to 60
  --listen <addr>:<port>      address to listen on (--pair, --wss)
  --allow-network             allow an address other than loopback
  --new-device                open a pairing window although devices are paired
  --grant <rights>            rights of the device paired now (default: view)
  --grant-workspaces <ids>    workspaces the device paired now may open (several folders)
  --key-file                  keep keys in a file instead of the system keychain (pairing,
                              identity and audit), on the same disk as the data they protect
  --qr                        also show the pairing link as a QR code
  --relay <host>:<port>       also accept paired devices through this self-hosted relay
                              (ferris-idea-relay; none unless given)
  --relay-key <hex>           the relay's public key, 64 hex digits (with --relay)
  --wss-cert <file>           certificate chain (PEM)
  --wss-key <file>            private key (PEM), readable by its owner only
  --wss-origin <origin>       an https origin browsers may connect from (repeatable)
  --wss-rights <rights>       rights of browser sessions (default: view). A person who signs in
                              has view only where a folder has no project room; in a room
                              their role decides, within these rights
  --wss-secret-file <file>    write the web access secret to this owner-only file instead of
                              the terminal (needed when standard error is not a terminal)
devices:
  --devices                   list the paired devices
  --revoke <fingerprint>      forget a paired device
  --rights <fingerprint> <rights>  set a device's rights
  --grant-workspace <fingerprint> <folder> <rights>  let a device open a workspace
  --revoke-workspace <fingerprint> <folder>  take a workspace from a device
  --device-log                show the newest lines of the access log
  --device-log-of <fingerprint>    the same for one device
  --access-off                switch remote access off; a running listener closes everything
people who sign in to --wss with a passkey (only the owner of the state folder; all recorded):
  --people                    list the people: id, passkeys, name, administrator or not
  --add-person <name>         add a person and print their id
  --passkeys <person id>      list a person's passkeys: name in the audit log, last use, own name
  --remove-passkey <person id> <passkey>  remove one; the person is signed out everywhere at once
  --last-passkey              with --remove-passkey: also when it is the person's only one
  --remove-person <person id> remove a person; they are signed out at once and cannot come back
  --make-admin <person id>    make a person an administrator of the organisation
  --revoke-admin <person id>  take that back; they are signed out at once. The last one stays
  --enrol <person id>         show a code, once, that lets the person register one passkey
  --enrol-minutes <n>         how long the code works, 1 to 1440 (default 60)
  --enrol-file <file>         write the code to this owner-only file instead of the terminal
files the server keeps encrypted (only the owner of the state folder; recorded):
  --rekey                     a new key and new data keys for everything, when a key may have leaked;
                              also beside a running server
  --accept-room <folder>      take the files of the project's room as they are now, after it was
                              refused: restored from an older backup, or removed on purpose
  --yes                       with --accept-room: do it, not only say what was found
audit (listeners and device actions are written to a sealed audit log in the state folder):
  --audit-head                check the audit log and print its newest record's number and hash
  -h, --help                  print this help
";

struct Options {
    help: bool,
    folders: Vec<PathBuf>,
    stdio: bool,
    add_workspace: Option<PathBuf>,
    remove_workspace: Option<String>,
    attach: Option<String>,
    workspace: bool,
    state_dir: Option<PathBuf>,
    run_dir: Option<PathBuf>,
    reattach_minutes: Option<u64>,
    pair: bool,
    listen: Option<std::net::SocketAddr>,
    allow_network: bool,
    new_device: bool,
    grant: Option<Vec<ferris_idea_session::Right>>,
    grant_workspaces: Option<Vec<String>>,
    grant_workspace: Option<(String, PathBuf, Vec<ferris_idea_session::Right>)>,
    revoke_workspace: Option<(String, PathBuf)>,
    key_file: bool,
    devices: bool,
    revoke: Option<String>,
    qr: bool,
    rights: Option<(String, Vec<ferris_idea_session::Right>)>,
    device_log: Option<Option<String>>,
    access_off: bool,
    audit_head: bool,
    people: bool,
    add_person: Option<String>,
    passkeys: Option<String>,
    remove_passkey: Option<(String, String)>,
    last_passkey: bool,
    rekey: bool,
    accept_room: Option<PathBuf>,
    yes: bool,
    remove_person: Option<String>,
    admin: Option<(String, bool)>,
    enrol: Option<String>,
    enrol_minutes: Option<u64>,
    enrol_file: Option<PathBuf>,
    wss: bool,
    wss_cert: Option<PathBuf>,
    wss_key: Option<PathBuf>,
    wss_origins: Vec<String>,
    wss_rights: Option<Vec<ferris_idea_session::Right>>,
    wss_secret_file: Option<PathBuf>,
    relay: Option<String>,
    relay_key: Option<String>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        help: false,
        folders: Vec::new(),
        stdio: false,
        add_workspace: None,
        remove_workspace: None,
        attach: None,
        workspace: false,
        state_dir: None,
        run_dir: None,
        reattach_minutes: None,
        pair: false,
        listen: None,
        allow_network: false,
        new_device: false,
        grant: None,
        grant_workspaces: None,
        grant_workspace: None,
        revoke_workspace: None,
        key_file: false,
        devices: false,
        revoke: None,
        qr: false,
        rights: None,
        device_log: None,
        access_off: false,
        audit_head: false,
        people: false,
        add_person: None,
        passkeys: None,
        remove_passkey: None,
        last_passkey: false,
        rekey: false,
        accept_room: None,
        yes: false,
        remove_person: None,
        admin: None,
        enrol: None,
        enrol_minutes: None,
        enrol_file: None,
        wss: false,
        wss_cert: None,
        wss_key: None,
        wss_origins: Vec::new(),
        wss_rights: None,
        wss_secret_file: None,
        relay: None,
        relay_key: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match a.as_str() {
            // The help wins over everything after it; nothing is started.
            "-h" | "--help" => {
                o.help = true;
                return Ok(o);
            }
            "--stdio" => o.stdio = true,
            "--workspace" => o.workspace = true,
            "--wss" => o.wss = true,
            "--wss-cert" => o.wss_cert = Some(PathBuf::from(value("--wss-cert")?)),
            "--wss-key" => o.wss_key = Some(PathBuf::from(value("--wss-key")?)),
            "--wss-origin" => o.wss_origins.push(value("--wss-origin")?),
            "--wss-rights" => o.wss_rights = Some(pair::parse_rights(&value("--wss-rights")?)?),
            "--wss-secret-file" => {
                o.wss_secret_file = Some(PathBuf::from(value("--wss-secret-file")?));
            }
            "--pair" => o.pair = true,
            "--relay" => o.relay = Some(value("--relay")?),
            "--relay-key" => o.relay_key = Some(value("--relay-key")?),
            "--allow-network" => o.allow_network = true,
            "--new-device" => o.new_device = true,
            "--key-file" => o.key_file = true,
            "--devices" => o.devices = true,
            "--revoke" => o.revoke = Some(value("--revoke")?),
            "--qr" => o.qr = true,
            "--access-off" => o.access_off = true,
            "--audit-head" => o.audit_head = true,
            "--people" => o.people = true,
            "--add-person" => o.add_person = Some(value("--add-person")?),
            "--passkeys" => o.passkeys = Some(value("--passkeys")?),
            "--remove-passkey" => {
                let person = value("--remove-passkey")?;
                o.remove_passkey = Some((person, value("--remove-passkey")?));
            }
            "--last-passkey" => o.last_passkey = true,
            "--rekey" => o.rekey = true,
            "--accept-room" => o.accept_room = Some(value("--accept-room")?.into()),
            "--yes" => o.yes = true,
            "--remove-person" => o.remove_person = Some(value("--remove-person")?),
            "--make-admin" => o.admin = Some((value("--make-admin")?, true)),
            "--revoke-admin" => o.admin = Some((value("--revoke-admin")?, false)),
            "--enrol" => o.enrol = Some(value("--enrol")?),
            "--enrol-minutes" => {
                let n = value("--enrol-minutes")?.parse().ok();
                let n = n.filter(|n| (1..=1440).contains(n));
                o.enrol_minutes = Some(n.ok_or("--enrol-minutes is between 1 and 1440")?);
            }
            "--enrol-file" => o.enrol_file = Some(PathBuf::from(value("--enrol-file")?)),
            "--device-log" => {
                o.device_log = Some(None);
            }
            "--device-log-of" => o.device_log = Some(Some(value("--device-log-of")?)),
            "--rights" => {
                let fingerprint = value("--rights")?;
                let list = pair::parse_rights(&value("--rights")?)?;
                o.rights = Some((fingerprint, list));
            }
            "--grant" => o.grant = Some(pair::parse_rights(&value("--grant")?)?),
            "--grant-workspaces" => {
                o.grant_workspaces = Some(
                    value("--grant-workspaces")?
                        .split(',')
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_owned)
                        .collect(),
                );
            }
            "--grant-workspace" => {
                let fingerprint = value("--grant-workspace")?;
                let folder = PathBuf::from(value("--grant-workspace")?);
                let rights = pair::parse_rights(&value("--grant-workspace")?)?;
                o.grant_workspace = Some((fingerprint, folder, rights));
            }
            "--revoke-workspace" => {
                let fingerprint = value("--revoke-workspace")?;
                o.revoke_workspace =
                    Some((fingerprint, PathBuf::from(value("--revoke-workspace")?)));
            }
            "--listen" => {
                let text = value("--listen")?;
                o.listen = Some(
                    text.parse()
                        .map_err(|_| format!("--listen takes <address>:<port>, not {text}"))?,
                );
            }
            "--attach" => o.attach = Some(value("--attach")?),
            "--add-workspace" => {
                o.add_workspace = Some(PathBuf::from(value("--add-workspace")?));
            }
            "--remove-workspace" => o.remove_workspace = Some(value("--remove-workspace")?),
            "--state-dir" => o.state_dir = Some(PathBuf::from(value("--state-dir")?)),
            "--run-dir" => o.run_dir = Some(PathBuf::from(value("--run-dir")?)),
            "--reattach-minutes" => {
                let n: u64 = value("--reattach-minutes")?
                    .parse()
                    .map_err(|_| "--reattach-minutes takes a number".to_owned())?;
                if !(1..=60).contains(&n) {
                    return Err("--reattach-minutes is between 1 and 60".into());
                }
                o.reattach_minutes = Some(n);
            }
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            folder => o.folders.push(PathBuf::from(folder)),
        }
    }
    if o.yes && o.accept_room.is_none() {
        return Err("--yes belongs to --accept-room".into());
    }
    if o.last_passkey && o.remove_passkey.is_none() {
        return Err("--last-passkey belongs to --remove-passkey <person id> <passkey>".into());
    }
    if o.enrol.is_none() && (o.enrol_minutes.is_some() || o.enrol_file.is_some()) {
        return Err("--enrol-minutes and --enrol-file belong to --enrol <person id>".into());
    }
    Ok(o)
}

/// The peer as the audit log names it: `ssh:<user>@<window host>` behind SSH.
pub(crate) fn peer() -> String {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    match std::env::var("SSH_CLIENT") {
        Ok(c) => format!(
            "ssh:{user}@{}",
            c.split_whitespace().next().unwrap_or("unknown")
        ),
        Err(_) => format!("local:{user}"),
    }
}

/// Runs `ferris-idea serve …`.
pub fn serve_cli(args: &[String]) -> ExitCode {
    let o = match parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            ferris_idea_core::terminal_text::eprint_text(SERVE_USAGE);
            return ExitCode::from(2);
        }
    };
    if o.help {
        ferris_idea_core::terminal_text::print_text(SERVE_USAGE);
        return ExitCode::SUCCESS;
    }
    // `SPEC-0324` v6 behaviour 7g: the relay belongs to `--pair` only.
    if let Err(e) = pair::relay_route(o.relay.as_deref(), o.relay_key.as_deref(), o.pair) {
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }
    let run_dir = o
        .run_dir
        .clone()
        .or_else(ferris_idea_session::reattach::default_run_dir);
    if let Some(id) = &o.attach {
        let Some(dir) = run_dir else {
            eprintln!("error: no folder for reattach sockets (HOME unset)");
            return ExitCode::from(2);
        };
        #[cfg(unix)]
        {
            return match ferris_idea_session::reattach::bridge_stdio(&dir, id) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: session {id} cannot be reattached: {e}");
                    ExitCode::from(3)
                }
            };
        }
        #[cfg(not(unix))]
        {
            let _ = (dir, id);
            eprintln!("error: reattaching needs a Unix host");
            return ExitCode::FAILURE;
        }
    }
    if o.add_workspace.is_some() || o.remove_workspace.is_some() {
        return change_workspaces(&o, run_dir.as_deref());
    }
    let Some(state) = o
        .state_dir
        .clone()
        .or_else(ferris_idea_core::user_config_dir)
    else {
        eprintln!("error: no folder for the key store and the audit log (HOME unset)");
        return ExitCode::from(2);
    };
    if o.audit_head {
        return identity::print_head(&state, o.key_file);
    }
    if o.rekey {
        return rooms::rekey(&state, o.key_file);
    }
    if let Some(folder) = &o.accept_room {
        return rooms::accept(&state, o.key_file, folder, o.yes);
    }
    if o.people {
        return people::list(&state, o.key_file);
    }
    if let Some(name) = &o.add_person {
        return people::add(&state, o.key_file, name);
    }
    if let Some(person) = &o.passkeys {
        return people::passkeys(&state, o.key_file, person);
    }
    if let Some((person, passkey)) = &o.remove_passkey {
        return people::remove_passkey(&state, o.key_file, person, passkey, o.last_passkey);
    }
    if let Some(person) = &o.remove_person {
        return people::remove(&state, o.key_file, person);
    }
    if let Some((person, admin)) = &o.admin {
        return people::set_admin(&state, o.key_file, person, *admin);
    }
    if let Some(person) = &o.enrol {
        let options = people::Enrol {
            person: person.clone(),
            minutes: o.enrol_minutes.unwrap_or(60),
            file: o.enrol_file.clone(),
        };
        return people::enrol(&state, o.key_file, &options);
    }
    if o.devices {
        return pair::list_devices(&state, o.key_file);
    }
    // Device actions are records of the audit log (`SPEC-0385` behaviour 52).
    use identity::Kind::{Gives, TakesAway};
    let audited = |kind, action: &str, target: String, run: &dyn Fn() -> ExitCode| {
        identity::device_action(&state, o.key_file, kind, action, &target, run)
    };
    if let Some(fingerprint) = &o.revoke {
        return audited(TakesAway, "device.revoke", fingerprint.clone(), &|| {
            pair::revoke(&state, fingerprint, o.key_file)
        });
    }
    if let Some((fingerprint, rights)) = &o.rights {
        let target = format!("{fingerprint} rights {}", rights_text(rights));
        // Taking away does not depend on the log (`SPEC-0321` v15 behaviour 19).
        let only_take = pair::only_takes(&state, fingerprint, rights, o.key_file);
        let kind = if only_take { TakesAway } else { Gives };
        return audited(kind, "device.rights", target, &|| {
            pair::set_rights(&state, fingerprint, rights, only_take, o.key_file)
        });
    }
    if let Some((fingerprint, folder, rights)) = &o.grant_workspace {
        let target = format!(
            "{fingerprint} {} rights {}",
            folder.display(),
            rights_text(rights)
        );
        return audited(Gives, "device.grant_workspace", target, &|| {
            pair::grant_workspace(&state, fingerprint, folder, rights, o.key_file)
        });
    }
    if let Some((fingerprint, folder)) = &o.revoke_workspace {
        let target = format!("{fingerprint} {}", folder.display());
        return audited(TakesAway, "device.revoke_workspace", target, &|| {
            pair::revoke_workspace(&state, fingerprint, folder, o.key_file)
        });
    }
    if let Some(fingerprint) = &o.device_log {
        return pair::show_log(&state, fingerprint.as_deref());
    }
    if o.access_off {
        return audited(TakesAway, "access.off", String::new(), &|| {
            pair::switch_off(&state, o.key_file)
        });
    }
    if !o.workspace && !o.stdio && !o.pair && !o.wss {
        eprintln!("error: ferris-idea serve needs --stdio, --pair or --wss");
        return ExitCode::from(2);
    }
    // From here on it can host agents, and every way it ends goes through this (`SPEC-0393`
    // behaviour 14).
    let _leaving = match leaving::agents_end_with_this_program() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    if o.workspace {
        return match (o.folders.as_slice(), &o.run_dir, o.stdio || o.pair || o.wss) {
            ([folder], Some(dir), false) => inner::run(folder, dir),
            _ => {
                eprintln!(
                    "error: --workspace takes one folder and --run-dir, and no other mode with it"
                );
                ExitCode::from(2)
            }
        };
    }
    if [o.stdio, o.pair, o.wss].into_iter().filter(|m| *m).count() > 1 {
        eprintln!("error: --stdio, --pair and --wss exclude each other");
        return ExitCode::from(2);
    }
    let mut config = BackendConfig {
        build: ferris_idea_core::release::version_line(),
        folder: o.folders.first().cloned(),
        state_dir: o
            .state_dir
            .clone()
            .or_else(ferris_idea_core::user_config_dir),
        run_dir: run_dir.clone(),
        peer: peer(),
        registry: ferris_idea_editor::documents::DocumentRegistry::global().clone(),
        ..BackendConfig::default()
    };
    config.reattach = reattach_period(o.reattach_minutes, cfg!(unix), config.reattach);
    // Untrusted host projects run nothing until the window trusts them (SPEC-0318 behaviour 5).
    ferris_idea_core::trust::enforce();
    // Git over SSH on the host follows the host's own settings (SPEC-0318 v5 behaviour 33).
    if let Some(file) = ferris_idea_core::ide_settings_file() {
        let settings = ferris_idea_core::load_ide_settings(&file);
        ferris_idea_remote::set_azure_classic_kex(
            settings.git.ssh.allow_classic_kex_for_azure_devops,
        );
        ferris_idea_remote::set_own_proxy_command(settings.ssh.allow_own_proxy_command);
    }
    // A listener opens the identity first: its audit lines go to the sealed log, and without a key
    // store it does not start (`SPEC-0385` behaviours 40 and 52).
    if o.pair || o.wss {
        match identity::start(&state, o.key_file) {
            Ok(opened) => {
                config.rooms = Some(Arc::new(rooms::Sealed(opened.rooms())));
                config.audit = Some(Arc::new(identity::IdentitySink(opened)));
            }
            Err(code) => return code,
        }
    } else {
        config.rooms = Some(Arc::new(rooms::OverSsh {
            state: state.clone(),
            key_file: o.key_file,
        }));
    }
    if o.pair {
        let relay = match pair::relay_route(o.relay.as_deref(), o.relay_key.as_deref(), true) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        let options = pair::PairOptions {
            addr: o.listen.unwrap_or_else(pair::default_address),
            allow_network: o.allow_network,
            new_device: o.new_device,
            grant: o.grant.clone(),
            grant_workspaces: o.grant_workspaces.clone(),
            key_file: o.key_file,
            qr: o.qr,
            has_folder: !o.folders.is_empty(),
            run_dir: run_dir.clone(),
            relay,
        };
        if !options.has_folder {
            return pair::run(None, &state, options);
        }
        let set = match workspace_set(&o.folders, &config) {
            Ok(set) => set,
            Err(code) => return code,
        };
        return pair::run(Some(set), &state, options);
    }
    if o.wss {
        let set = if o.folders.is_empty() {
            let backend = Backend::new(config);
            bind_host(&backend);
            WorkspaceSet::from(backend)
        } else {
            match workspace_set(&o.folders, &config) {
                Ok(set) => set,
                Err(code) => return code,
            }
        };
        return wss::run(
            set,
            wss::WssOptions {
                addr: o.listen,
                allow_network: o.allow_network,
                cert: o.wss_cert.clone(),
                key: o.wss_key.clone(),
                origins: o.wss_origins.clone(),
                rights: o.wss_rights.clone(),
                secret_file: o.wss_secret_file.clone(),
                has_folder: !o.folders.is_empty(),
                run_dir: run_dir.clone(),
                identity: identity::opened(),
                providers: Vec::new(),
                documents: None,
                #[cfg(unix)]
                previews: None,
            },
        );
    }
    // Several folders: the owner's hello chooses one of them (SPEC-0364 v2 behaviour 17).
    if o.folders.len() > 1 {
        let set = match workspace_set(&o.folders, &config) {
            Ok(set) => set,
            Err(code) => return code,
        };
        let watcher = set.clone();
        set.serve_owner(Transport {
            reader: Box::new(std::io::stdin()),
            writer: Box::new(std::io::stdout()),
            closer: Arc::new(move || {
                if watcher.sessions() == 0 {
                    leaving::leave(ferris_idea_core::agent_host::ending::Grace::QUIT);
                }
            }),
        });
        set.wait_idle(Duration::from_secs(u64::MAX / 4));
        ferris_idea_languages::pool::shutdown();
        return ExitCode::SUCCESS;
    }
    let backend = Backend::new(config);
    bind_host(&backend);
    let watcher = backend.clone();
    let transport = Transport {
        reader: Box::new(std::io::stdin()),
        writer: Box::new(std::io::stdout()),
        // Standard input cannot be interrupted; without any session the process ends instead.
        closer: Arc::new(move || {
            if watcher.sessions() == 0 {
                leaving::leave(ferris_idea_core::agent_host::ending::Grace::QUIT);
            }
        }),
    };
    backend.serve(transport);
    // Standard input ended (bye or a broken channel): wait for the session to end.
    backend.wait_idle(Duration::from_secs(u64::MAX / 4));
    ferris_idea_languages::pool::shutdown();
    ExitCode::SUCCESS
}

/// Rights as the audit record names them.
fn rights_text(rights: &[ferris_idea_session::Right]) -> String {
    rights
        .iter()
        .map(|r| r.name())
        .collect::<Vec<_>>()
        .join(",")
}

/// Opens the control socket of a listener on `port` (`SPEC-0364` v2 behaviour 19); without one
/// the process serves its folders as given, and says why.
fn control_socket(
    run_dir: Option<&std::path::Path>,
    port: u16,
    set: WorkspaceSet,
    published: Option<control::Published>,
) -> Option<impl Drop> {
    #[cfg(unix)]
    {
        let opened = run_dir
            .ok_or_else(|| "no run folder (HOME unset)".to_owned())
            .and_then(|dir| control::open(dir, port, set, published));
        match opened {
            Ok(guard) => Some(guard),
            Err(e) => {
                eprintln!("ferris-idea serve: workspaces cannot be added while running: {e}");
                None
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (run_dir, port, set, published);
        eprintln!(
            "ferris-idea serve: workspaces cannot be added while running: the control socket needs \
             a Unix system"
        );
        // Any type with a destructor: there is never a socket to close here.
        None::<Box<()>>
    }
}

/// `--add-workspace` and `--remove-workspace`: one command to the running process.
fn change_workspaces(o: &Options, run_dir: Option<&std::path::Path>) -> ExitCode {
    let line = if let Some(folder) = &o.add_workspace {
        match std::fs::canonicalize(folder) {
            Ok(root) => serde_json::json!({ "add": root.display().to_string() }),
            Err(e) => {
                eprintln!("error: {}: {e}", folder.display());
                return ExitCode::from(2);
            }
        }
    } else {
        serde_json::json!({ "remove": o.remove_workspace.clone().unwrap_or_default() })
    };
    #[cfg(unix)]
    {
        let Some(dir) = run_dir else {
            eprintln!("error: no run folder (HOME unset)");
            return ExitCode::from(2);
        };
        match control::send(dir, o.listen.map(|a| a.port()), &line.to_string()) {
            Ok(answer) if answer["ok"] == true => {
                let id = answer["workspace"].as_str().unwrap_or_default();
                if o.add_workspace.is_some() {
                    println!("workspace {id} added");
                } else {
                    println!("workspace {id} removed");
                }
                ExitCode::SUCCESS
            }
            Ok(answer) => {
                eprintln!("error: {}", answer["error"].as_str().unwrap_or("refused"));
                ExitCode::from(2)
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(3)
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (line, run_dir);
        eprintln!(
            "error: this host has no control socket; restart ferris-idea serve with the new \
             folder list"
        );
        ExitCode::from(2)
    }
}

/// The workspace set of `folders`, each folder a workspace with its host families and its room
/// (SPEC-0364 behaviour 1); a refused list is reported and ends the start.
pub(crate) fn workspace_set(
    folders: &[PathBuf],
    config: &BackendConfig,
) -> Result<WorkspaceSet, ExitCode> {
    WorkspaceSet::build(folders, config, bind_host).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

/// [`workspace_set`] for `selfhost`: its projects are read, and nobody starts a program for one
/// (`SPEC-0386` v3.6 behaviour 10b).
pub(crate) fn reading_set(
    folders: &[PathBuf],
    config: &BackendConfig,
) -> Result<WorkspaceSet, ExitCode> {
    WorkspaceSet::build(folders, config, bind_reading).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })
}

/// Binds what a server offers that only reads its projects.
pub(crate) fn bind_reading(backend: &Backend) {
    ferris_idea_host::bind_without_programs(backend);
    ferris_idea_session::room::bind(backend, ferris_idea_session::room::RoomConfig::default());
}

/// Binds the host's method families and the project room to `backend` (SPEC-0318, SPEC-0323).
fn bind_host(backend: &Backend) {
    // Language servers, search, Git, terminals, runs, ports, the debug-adapter start and the
    // host's MCP tools (SPEC-0318).
    ferris_idea_host::bind(
        backend,
        ferris_idea_host::HostOptions {
            #[cfg(feature = "mcp")]
            mcp: Some(Arc::new(ServeMcp::default())),
            ..ferris_idea_host::HostOptions::default()
        },
    );
    // The project room of this folder, if it has one (SPEC-0323); nothing more listens.
    ferris_idea_session::room::bind(backend, ferris_idea_session::room::RoomConfig::default());
}

/// How long a session whose connection broke waits to be resumed. Only a reattach socket can
/// resume it (`serve --attach`), and those are Unix domain sockets: on a host without them
/// (Windows) nothing can ever come back, so the session ends with its connection instead of
/// keeping an orphaned backend alive for the reattach period (`SPEC-0321` behaviour 8; the
/// window recovers with a new backend and reconciles the documents).
fn reattach_period(minutes: Option<u64>, reattach_socket: bool, default: Duration) -> Duration {
    if !reattach_socket {
        return Duration::ZERO;
    }
    minutes.map_or(default, |m| Duration::from_secs(m * 60))
}

/// `mcp <folder>`: the MCP server over standard input and output.
#[cfg(feature = "mcp")]
pub fn mcp_stdio(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let workspace = ferris_idea_core::Workspace::open(path)?;
    // Untrusted projects are served in safe mode (SPEC-0278 behaviour 11).
    ferris_idea_core::trust::enforce();
    // A server inside a hosted agent starts no agent (SPEC-0349 v2.2 behaviour 3a).
    {
        use ferris_idea_core::agent_host::nested;
        if let Some(why) = nested::nested_reason(false, nested::default_registry().as_deref()) {
            nested::refuse_starts(why);
        }
    }
    let leaving = leaving::agents_end_with_this_program()?;
    let runtime = tokio::runtime::Runtime::new()?;
    ferris_idea_languages::pool::enable();
    let served = runtime.block_on(ferris_idea_mcp::serve_stdio(workspace));
    // Before the runtime, which would wait for calls that wait for an agent.
    drop(leaving);
    ferris_idea_languages::pool::shutdown();
    served.map_err(|e| e.to_string().into())
}

/// The host's MCP tools for `mcp.*` (SPEC-0318 behaviour 29): Ferris IDEA's MCP server for the host
/// project, with that project's agent rights and safe mode.
#[cfg(feature = "mcp")]
#[derive(Default)]
struct ServeMcp {
    /// In a workspace: the server's agents (`SPEC-0386` behaviour 67b).
    agents: Option<inner::Agents>,
}

#[cfg(feature = "mcp")]
fn mcp_runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RT: std::sync::OnceLock<Option<tokio::runtime::Runtime>> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("serve-mcp")
            .enable_all()
            .build()
            .ok()
    })
    .as_ref()
    .ok_or_else(|| "no runtime for MCP tools".to_owned())
}

#[cfg(feature = "mcp")]
impl ferris_idea_host::McpBridge for ServeMcp {
    fn tools(&self, root: &std::path::Path) -> Result<serde_json::Value, String> {
        let ws = ferris_idea_core::Workspace::open(root).map_err(|e| e.to_string())?;
        mcp_runtime()?.block_on(ferris_idea_mcp::call::list_tools(mcp_server(ws)))
    }

    fn call(
        &self,
        root: &std::path::Path,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        use ferris_idea_mcp::call::{Answer, call_once};
        let ws = ferris_idea_core::Workspace::open(root).map_err(|e| e.to_string())?;
        keep_agent_host(ws.root());
        let server = mcp_server(ws).for_person();
        match mcp_runtime()?.block_on(call_once(server, tool, arguments))? {
            Answer::Ok(v) => Ok(v),
            Answer::ToolError(m) => Err(m),
        }
    }

    /// In a workspace: open documents change on the server (`SPEC-0386` behaviour 65).
    fn call_editing(
        &self,
        root: &std::path::Path,
        caller: &str,
        tool: &str,
        arguments: serde_json::Value,
        editors: ferris_idea_host::mirror::Editors,
    ) -> Result<serde_json::Value, String> {
        let agents = self.agents.as_ref().map(|a| a.of(&editors));
        let editors = std::sync::Arc::new(inner::ServersEditors(editors));
        let with = |server: ferris_idea_mcp::IdeServer| {
            let server = server.with_editors(editors);
            match agents {
                Some(agents) => server.with_agents_outside(std::sync::Arc::new(agents)),
                None => server,
            }
        };
        call_as_peer(root, caller, tool, arguments, with)
    }

    /// As the MCP client `caller` (`SPEC-0324` v9 behaviour 9b): a device's agents are its own.
    fn call_as(
        &self,
        root: &std::path::Path,
        caller: &str,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        call_as_peer(root, caller, tool, arguments, |server| server)
    }

    /// A device's answer to a hosted agent's request (`SPEC-0324` v11 behaviour 9c).
    fn answer_agent(
        &self,
        root: &std::path::Path,
        caller: &str,
        id: &str,
        request: u64,
        seen: &str,
        approve: bool,
    ) -> Result<serde_json::Value, String> {
        let ws = ferris_idea_core::Workspace::open(root).map_err(|e| e.to_string())?;
        keep_agent_host(ws.root());
        let mut server = mcp_server(ws);
        if self.agents.is_some() {
            server = server.with_agents_granted();
        }
        mcp_runtime()?.block_on(server.answer_for_device(caller, id, request, seen, approve))
    }

    /// A capability id or alias through the registry (`SPEC-0361` v2 behaviours 17 and 19); a tool
    /// name is no capability id here.
    fn capability(&self, name: &str) -> Option<serde_json::Value> {
        // Ids and aliases are `domain.verb`; tool names have no dot.
        if !name.contains('.') {
            return None;
        }
        let found = ferris_idea_mcp::capabilities::resolve(name)?;
        let c = found.capability;
        let mut v = serde_json::json!({
            "id": c.id,
            "tool": c.tool,
            "version": c.version.to_string(),
        });
        if let Some(notice) = found.deprecated() {
            v["deprecated"] = notice;
        }
        Some(v)
    }

    /// The contract a device call is checked against (`SPEC-0324` v8 behaviour 9a): the
    /// capability of a tool name or of a capability id, from the registry.
    fn contract(&self, name: &str) -> Option<serde_json::Value> {
        contract_of(name)
    }
}

/// The MCP server of `ws`, answering the identity tools from this process's identity
/// (`SPEC-0385` behaviour 49).
#[cfg(feature = "mcp")]
fn mcp_server(ws: ferris_idea_core::Workspace) -> ferris_idea_mcp::IdeServer {
    let server = ferris_idea_mcp::IdeServer::new(ws);
    match identity::opened() {
        Some(opened) => server.with_identity(opened),
        None => server,
    }
}

/// Calls `tool` as the peer `caller`, on the server `with` makes of its own.
#[cfg(feature = "mcp")]
fn call_as_peer(
    root: &std::path::Path,
    caller: &str,
    tool: &str,
    arguments: serde_json::Value,
    with: impl FnOnce(ferris_idea_mcp::IdeServer) -> ferris_idea_mcp::IdeServer,
) -> Result<serde_json::Value, String> {
    use ferris_idea_mcp::call::{Answer, call_response_as, interpret};
    let ws = ferris_idea_core::Workspace::open(root).map_err(|e| e.to_string())?;
    keep_agent_host(ws.root());
    let server = with(mcp_server(ws).for_peer(caller));
    let version = env!("CARGO_PKG_VERSION");
    let response =
        mcp_runtime()?.block_on(call_response_as(server, caller, version, tool, arguments))?;
    match interpret(&response) {
        Answer::Ok(v) => Ok(v),
        Answer::ToolError(m) => Err(m),
    }
}

/// Keeps the agent host of `root` for the life of this process (`SPEC-0324` v9 behaviour 9b): a
/// host stops its agents with its last holder, and each call's MCP server is dropped when the call
/// returns, so without this an agent a device started would end with the call that started it.
#[cfg(feature = "mcp")]
fn keep_agent_host(root: &std::path::Path) {
    type Kept = std::sync::Mutex<Vec<std::sync::Arc<ferris_idea_core::agent_host::AgentHost>>>;
    static KEPT: std::sync::LazyLock<Kept> = std::sync::LazyLock::new(Kept::default);
    let host = ferris_idea_core::agent_host::shared(root);
    let mut kept = KEPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !kept.iter().any(|h| std::sync::Arc::ptr_eq(h, &host)) {
        kept.push(host);
    }
}

/// `{id, rights, changes}` of the capability `name` names, a tool name or a capability id.
#[cfg(feature = "mcp")]
fn contract_of(name: &str) -> Option<serde_json::Value> {
    let c = ferris_idea_mcp::capabilities::resolve(name)?.capability;
    Some(serde_json::json!({"id": c.id, "rights": c.rights, "changes": c.changes}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0324 v9 AK-22: the agent host of a project outlives the call that used it, and a call
    /// as a device reaches the agent log under the device's name.
    #[cfg(feature = "mcp")]
    #[test]
    fn agents_outlive_their_call_and_a_device_calls_as_itself() {
        use ferris_idea_host::McpBridge;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let caller = "device:ab12:phone";
        let _ = ServeMcp::default().call_as(
            &root,
            caller,
            "create_file",
            serde_json::json!({"dir": "", "name": "b.txt", "dry_run": false}),
        );
        // Kept beside this one: the host is held by this process, not only by the call.
        let host = ferris_idea_core::agent_host::shared(&root);
        assert!(std::sync::Arc::strong_count(&host) >= 2);
        let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
        // The client name as SPEC-0349 behaviour 1 writes it: `mcp:device-ab12-phone`.
        let identity = ferris_idea_core::agent_control::client_identity(caller);
        assert_eq!(identity, "mcp:device-ab12-phone");
        assert!(log.contains(&format!("\"caller\":\"{identity}\"")), "{log}");
    }

    /// SPEC-0324 v12 AK-29: over the bridge that `serve` gives its devices (`--pair`, `--wss`), an
    /// agent is its device's, in every later call; the backend's own user steers it too. In a
    /// process of its own, because the settings folder comes from the environment.
    #[cfg(all(feature = "mcp", unix))]
    #[test]
    fn v12_an_agent_belongs_to_its_device_and_the_owner_steers_all() {
        use ferris_idea_core::{GRANT_FILE, Grant, add_grant, agent_host};
        use ferris_idea_host::McpBridge;
        use serde_json::json;
        const ME: &str = "tests::v12_an_agent_belongs_to_its_device_and_the_owner_steers_all";
        const INSIDE: &str = "FERRIS_IDEA_TEST_AGENT_OWNER";
        let Some(dir) = std::env::var_os(INSIDE) else {
            let dir = tempfile::tempdir().unwrap();
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", ME, "--nocapture"])
                .env(INSIDE, dir.path())
                .env("FERRIS_IDEA_CONFIG_DIR", dir.path().join("settings"))
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success() && said.contains("1 passed"),
                "{said}{}",
                String::from_utf8_lossy(&out.stderr)
            );
            return;
        };
        if let Err(why) = agent_host::sandbox_ready() {
            if cfg!(target_os = "macos") {
                panic!("macOS always has a sandbox: {why}");
            }
            eprintln!("no agent is started here: {why}");
            return;
        }
        let dir = PathBuf::from(dir).canonicalize().unwrap();
        let (root, settings) = (dir.join("project"), dir.join("settings"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&settings).unwrap();
        let grants = settings.join(GRANT_FILE);
        add_grant(&grants, &root, Grant::Agents).unwrap();
        std::fs::write(
            agent_host::host_file(&grants),
            "[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"cat >/dev/null\"]\n",
        )
        .unwrap();
        let (phone, tablet) = ("device:aa11:Phone", "device:bb22:Tablet");
        let started = ServeMcp::default()
            .call_as(
                &root,
                phone,
                "agent_host_start",
                json!({"agent": "fake", "dry_run": false, "wait_seconds": 0}),
            )
            .unwrap();
        let id = json!({"id": started["hosted"]["id"]});
        let read =
            |who: &str| ServeMcp::default().call_as(&root, who, "agent_host_read", id.clone());
        let e = read(tablet).unwrap_err();
        assert!(e.contains("is conducted by"), "{e}");
        let e = ServeMcp::default()
            .answer_agent(&root, tablet, id["id"].as_str().unwrap(), 1, "x", false)
            .unwrap_err();
        assert!(e.contains("is conducted by"), "{e}");
        read("device:aa11:Phone, again").unwrap();
        ServeMcp::default()
            .call(&root, "agent_host_read", id.clone())
            .expect("the backend's own user");
        ServeMcp::default()
            .call_as(&root, tablet, "agent_host_stop", id.clone())
            .expect("every device stops it");
    }

    /// SPEC-0324 v8 AK-20: a device call is checked against the registry's contract, by tool name
    /// and by capability id; a name the registry does not know has none.
    #[cfg(feature = "mcp")]
    #[test]
    fn device_calls_are_checked_against_the_registry() {
        let c = contract_of("create_file").unwrap();
        assert_eq!(c["id"], "workspace.create_file");
        assert_eq!(c["rights"], serde_json::json!(["write"]));
        let push = contract_of("git.stash_push").unwrap();
        assert_eq!(push["id"], "git.stash_push");
        assert!(contract_of("no_such_tool").is_none());
        assert_eq!(
            ferris_idea_host::device_grants(&["write".into()], &["files".into()]),
            Ok(vec![ferris_idea_session::Right::Edit])
        );
    }

    #[test]
    fn without_a_reattach_socket_a_broken_session_ends_at_once() {
        let ten = Duration::from_secs(600);
        assert_eq!(reattach_period(None, true, ten), ten);
        assert_eq!(
            reattach_period(Some(5), true, ten),
            Duration::from_secs(300)
        );
        // Windows: no Unix domain socket, so no `serve --attach` can resume the session.
        assert_eq!(reattach_period(None, false, ten), Duration::ZERO);
        assert_eq!(reattach_period(Some(5), false, ten), Duration::ZERO);
    }

    #[test]
    fn options_are_parsed_and_checked() {
        let args = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let o = parse(&args(
            "/srv/p --stdio --state-dir /s --run-dir /r --reattach-minutes 5",
        ))
        .unwrap();
        assert_eq!(o.folders, [PathBuf::from("/srv/p")]);
        assert!(o.stdio);
        assert_eq!(o.reattach_minutes, Some(5));
        assert_eq!(
            parse(&args("--attach abc")).unwrap().attach.as_deref(),
            Some("abc")
        );
        assert!(parse(&args("--reattach-minutes 0")).is_err());
        assert!(parse(&args("--reattach-minutes 61")).is_err());
        assert!(parse(&args("--listen 0.0.0.0")).is_err());
        let p = parse(&args(
            "--pair --listen 127.0.0.1:9 --grant edit --new-device",
        ))
        .unwrap();
        assert!(p.pair && p.new_device);
        assert_eq!(p.listen.unwrap().port(), 9);
        assert!(parse(&args("--grant root")).is_err());
        // Several folders (SPEC-0364): parsed; only --pair accepts them.
        assert_eq!(parse(&args("a b --pair")).unwrap().folders.len(), 2);
        let g = parse(&args(
            "--grant-workspace ab12 /srv/p edit --revoke-workspace cd34 /srv/q --grant-workspaces a,b",
        ))
        .unwrap();
        assert_eq!(g.grant_workspace.unwrap().2.len(), 2);
        assert_eq!(g.revoke_workspace.unwrap().1, PathBuf::from("/srv/q"));
        assert_eq!(g.grant_workspaces.unwrap(), ["a", "b"]);
        assert!(parse(&args("--grant-workspace ab12 /srv/p root")).is_err());
        assert!(parse(&args("--attach")).is_err());
        let w = parse(&args(
            "/p --wss --wss-cert /c --wss-key /k --wss-origin https://a.test --wss-rights edit",
        ))
        .unwrap();
        assert!(w.wss);
        assert_eq!(w.wss_origins, ["https://a.test"]);
        assert!(parse(&args("--wss-rights root")).is_err());
    }

    /// `SPEC-0321` v6 behaviour 1a, AK-23.
    #[test]
    fn help_is_asked_for_anywhere_among_the_options() {
        let args = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        for line in ["--help", "-h", "--pair --help", "/p --stdio -h"] {
            let o = parse(&args(line)).unwrap();
            assert!(o.help, "{line}");
        }
        assert!(!parse(&args("--stdio")).unwrap().help);
        assert!(is_help("--help") && is_help("-h") && !is_help("--helpful"));
    }

    /// Every option the parser accepts is in the usage.
    #[test]
    fn usage_names_every_option() {
        let source = include_str!("lib.rs");
        let parser =
            &source[source.find("fn parse(").unwrap()..source.find("/// The peer").unwrap()];
        let mut seen = 0;
        for piece in parser.split('"').skip(1).step_by(2) {
            if piece.starts_with('-') && piece.len() > 1 && !piece.contains(' ') {
                assert!(
                    SERVE_USAGE.contains(piece),
                    "{piece} is missing in the usage"
                );
                seen += 1;
            }
        }
        assert!(seen >= 25, "only {seen} options found");
    }
}
