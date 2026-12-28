//! `ferris-idea serve --pair`, `--devices` and `--revoke` (`SPEC-0321` behaviours 13, 17–20), and
//! `--relay`/`--relay-key` (`SPEC-0324` v6 behaviour 7g).

use ferris_idea_core::terminal_text::{eprint_text, one_line, print_json};
use std::io::{BufRead, IsTerminal, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ferris_idea_pairing::relay::RelayRoute;
use ferris_idea_pairing::{
    Console, EXIT_REFUSED, KeyError, Limits, ListenError, ListenOptions, Side, Store, Timing,
    fingerprint, listen,
};
use ferris_idea_session::{Right, WorkspaceSet};

/// The address `--pair` binds without `--listen`.
pub fn default_address() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], ferris_idea_pairing::DEFAULT_PORT))
}

/// Rights named on the command line; `view` is always among them.
pub fn parse_rights(text: &str) -> Result<Vec<Right>, String> {
    let mut out = vec![Right::View];
    for name in text.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let right = Right::ALL
            .iter()
            .copied()
            .find(|r| r.name() == name)
            .ok_or_else(|| {
                format!(
                    "unknown right {name}; the rights are {}",
                    Right::ALL.map(Right::name).join(", ")
                )
            })?;
        if !out.contains(&right) {
            out.push(right);
        }
    }
    Ok(out)
}

/// The console of `serve --pair`: standard error for text, standard input for answers.
struct Terminal {
    grant: Option<Vec<Right>>,
    workspaces: Option<Vec<String>>,
}

/// The name a device gave itself, as a question at a terminal shows it: in quotes and
/// shortened (`SPEC-0366` v7 behaviour 21).
fn named(device: &str, terminal: bool) -> String {
    if !terminal {
        return device.to_owned();
    }
    let name = one_line(device);
    let short: String = name.chars().take(60).collect();
    let more = if short.len() < name.len() { "…" } else { "" };
    format!("{:?}", short + more)
}

fn ask(question: &str) -> String {
    eprint!("{question}");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    line.trim().to_owned()
}

impl Console for Terminal {
    fn show(&self, line: &str) {
        eprintln!("{line}");
    }

    fn confirm(&self, device: &str, fingerprint: &str, digits: &str) -> bool {
        let device = named(device, std::io::stderr().is_terminal());
        eprintln!("Device {device} ({fingerprint}) wants to pair. Digits: {digits}");
        if !std::io::stdin().is_terminal() {
            eprintln!("standard input is not a terminal; the pairing is declined (SPEC-0324)");
            return false;
        }
        matches!(
            ask("Do these digits match the ones in the window? [y/N] ")
                .to_lowercase()
                .as_str(),
            "y" | "yes"
        )
    }

    fn pairing_link(&self, link: &str) {
        eprint_text(&(qr_text(link) + "\n"));
        eprintln!("Pairing link: {link}");
    }

    fn workspaces(&self, device: &str, offered: &[String]) -> Vec<String> {
        if let Some(w) = &self.workspaces {
            return w.clone();
        }
        // Nobody to ask: none (SPEC-0364 behaviour 13).
        if !std::io::stdin().is_terminal() {
            return Vec::new();
        }
        let device = named(device, std::io::stderr().is_terminal());
        let answer = ask(&format!(
            "Workspaces {device} may open (comma separated, from {}; none if empty): ",
            offered.join(", ")
        ));
        answer
            .split(',')
            .map(str::trim)
            .filter(|n| offered.iter().any(|o| o == n))
            .map(str::to_owned)
            .collect()
    }

    fn rights(&self, device: &str, offered: &[Right]) -> Vec<Right> {
        if let Some(g) = &self.grant {
            return g.clone();
        }
        let names: Vec<&str> = offered.iter().map(|r| r.name()).collect();
        let device = named(device, std::io::stderr().is_terminal());
        let answer = ask(&format!(
            "Rights for {device} (view is always granted; `agents` includes what the project's agent tools may do; more, comma separated, from {}): ",
            names.join(", ")
        ));
        parse_rights(&answer).unwrap_or_else(|e| {
            eprintln!("{e}; granting view only");
            vec![Right::View]
        })
    }
}

fn refused(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(EXIT_REFUSED)
}

/// The store folder below the state folder.
pub fn store_dir(state: &Path) -> PathBuf {
    state.join("remote")
}

/// `--devices`: the paired devices, one per line.
pub fn list_devices(state: &Path, allow_file: bool) -> ExitCode {
    let store = match Store::open(Side::Serve, &store_dir(state), allow_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    match store.devices() {
        Ok(list) => {
            for d in list {
                let workspaces = match &d.workspaces {
                    None => "workspaces: as paired before grants (only a single served folder)"
                        .to_owned(),
                    Some(g) if g.is_empty() => "workspaces: none".to_owned(),
                    Some(g) => format!(
                        "workspaces: {}",
                        g.iter()
                            .map(|w| format!("{} ({})", w.folder, w.rights.join(",")))
                            .collect::<Vec<_>>()
                            .join("; ")
                    ),
                };
                println!(
                    "{}  {}  {}  {workspaces}",
                    d.fingerprint,
                    d.name,
                    d.rights.join(",")
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => refused(&e.0),
    }
}

/// `--revoke <fingerprint>`.
pub fn revoke(state: &Path, fingerprint: &str, allow_file: bool) -> ExitCode {
    let store = match Store::open(Side::Serve, &store_dir(state), allow_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    match store.revoke(fingerprint, "command line") {
        Ok(true) => {
            eprintln!(
                "revoked {fingerprint}; a running listener closes its sessions within a second"
            );
            ExitCode::SUCCESS
        }
        Ok(false) => {
            eprintln!("{fingerprint} was not paired; it is on the revocation list now");
            ExitCode::SUCCESS
        }
        Err(e) => refused(&e.0),
    }
}

/// What `--pair` was given.
pub struct PairOptions {
    /// Address to bind.
    pub addr: SocketAddr,
    /// `--allow-network`.
    pub allow_network: bool,
    /// `--new-device`.
    pub new_device: bool,
    /// `--grant`.
    pub grant: Option<Vec<Right>>,
    /// `--grant-workspaces`.
    pub grant_workspaces: Option<Vec<String>>,
    /// `--key-file`.
    pub key_file: bool,
    /// `--qr`.
    pub qr: bool,
    /// A `<folder>` was given.
    pub has_folder: bool,
    /// The run folder of the control socket (`SPEC-0364` v2 behaviour 19).
    pub run_dir: Option<PathBuf>,
    /// `--relay` with `--relay-key` (`SPEC-0324` v6 behaviour 7g).
    pub relay: Option<RelayRoute>,
}

/// `--relay` and `--relay-key` as a route (`SPEC-0324` v6 behaviour 7g): both or neither, only
/// with `--pair`. There is no default relay. Errors never repeat the key.
pub fn relay_route(
    address: Option<&str>,
    key: Option<&str>,
    pair: bool,
) -> Result<Option<RelayRoute>, String> {
    let (address, key) = match (address, key) {
        (None, None) => return Ok(None),
        (Some(_), None) => {
            return Err(
                "--relay needs --relay-key <hex>, the relay's public key as \
                        `ferris-idea-relay key` prints it"
                    .into(),
            );
        }
        (None, Some(_)) => return Err("--relay-key needs --relay <host>:<port>".into()),
        (Some(a), Some(k)) => (a, k),
    };
    if !pair {
        return Err(
            "--relay and --relay-key need --pair: only the paired listener uses a relay".into(),
        );
    }
    let port_ok = address
        .rsplit_once(':')
        .is_some_and(|(host, port)| !host.is_empty() && port.parse::<u16>().is_ok_and(|p| p > 0));
    if !port_ok {
        return Err(format!("--relay takes <host>:<port>, not {address}"));
    }
    let key = parse_key(key).ok_or(
        "--relay-key takes the relay's public key as 64 hex digits (`ferris-idea-relay key` \
         prints it)",
    )?;
    Ok(Some(RelayRoute {
        address: address.to_owned(),
        key,
    }))
}

fn parse_key(text: &str) -> Option<[u8; 32]> {
    let text = text.trim().as_bytes();
    if text.len() != 64 {
        return None;
    }
    let mut key = [0u8; 32];
    for (byte, pair) in key.iter_mut().zip(text.chunks(2)) {
        let pair = std::str::from_utf8(pair).ok()?;
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(key)
}

/// The relay status file in the key store folder (`SPEC-0324` v7 behaviour 7i).
pub const RELAY_STATUS_FILE: &str = "relay-status.json";
const STATUS_REFRESH: std::time::Duration = std::time::Duration::from_secs(5);

/// Writes `status` owner-only and atomically: a temporary file, then a rename.
fn write_relay_status(
    path: &Path,
    status: &ferris_idea_pairing::RelayStatus,
) -> std::io::Result<()> {
    let updated = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let text = serde_json::json!({
        "relay": status.address,
        "relay_key_fingerprint": status.key_fingerprint,
        "waiting_hops": status.waiting,
        "joined": status.joined,
        "last_error": status.last_error,
        "updated": updated,
    })
    .to_string();
    let tmp = path.with_extension("json.tmp");
    let _ = std::fs::remove_file(&tmp);
    ferris_idea_core::private_fs::create_new(&tmp)?.write_all(text.as_bytes())?;
    std::fs::rename(&tmp, path)
}

/// `link` as a QR code in block characters (`ADR-0025` §2); the link is printed beside it.
pub fn qr_text(link: &str) -> String {
    match qrcode::QrCode::new(link.as_bytes()) {
        Ok(code) => code
            .render::<qrcode::render::unicode::Dense1x2>()
            .quiet_zone(true)
            .build(),
        Err(e) => format!("(no QR code: {e})"),
    }
}

/// Whether `--rights` with these takes rights from the device and gives none.
pub fn only_takes(state: &Path, fingerprint: &str, rights: &[Right], allow_file: bool) -> bool {
    let devices = Store::open(Side::Serve, &store_dir(state), allow_file).and_then(|s| s.devices());
    devices.is_ok_and(|all| {
        all.iter().any(|d| {
            d.fingerprint == fingerprint
                && rights
                    .iter()
                    .all(|r| d.rights.iter().any(|h| h == r.name()))
        })
    })
}

/// `--rights <fingerprint> <list>`. `only_take`: a right the device does not have by now is
/// refused, as the sealed log may lack the record.
pub fn set_rights(
    state: &Path,
    fingerprint: &str,
    rights: &[Right],
    only_take: bool,
    allow_file: bool,
) -> ExitCode {
    let store = match Store::open(Side::Serve, &store_dir(state), allow_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    let names: Vec<String> = rights.iter().map(|r| r.name().to_owned()).collect();
    let changed = store.change_rights(fingerprint, "command line", |now| {
        if only_take && names.iter().any(|n| !now.contains(n)) {
            return Err(KeyError(
                "the device's rights were changed meanwhile; nothing was changed, try again".into(),
            ));
        }
        Ok(names.clone())
    });
    match changed {
        Ok(Some(_)) => {
            eprintln!(
                "{fingerprint} now has {}; a running listener applies this within a second",
                names.join(",")
            );
            ExitCode::SUCCESS
        }
        Ok(None) => {
            eprintln!("error: {fingerprint} is not a paired device");
            ExitCode::from(2)
        }
        Err(e) => refused(&e.0),
    }
}

/// `--grant-workspace <fingerprint> <folder> <rights>` (`SPEC-0364` behaviour 14).
pub fn grant_workspace(
    state: &Path,
    fingerprint: &str,
    folder: &Path,
    rights: &[Right],
    allow_file: bool,
) -> ExitCode {
    let root = match std::fs::canonicalize(folder) {
        Ok(r) if r.is_dir() => r,
        Ok(_) => {
            eprintln!("error: {} is not a folder", folder.display());
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("error: {}: {e}", folder.display());
            return ExitCode::from(2);
        }
    };
    let store = match Store::open(Side::Serve, &store_dir(state), allow_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    let names: Vec<String> = rights.iter().map(|r| r.name().to_owned()).collect();
    match store.grant_workspace(fingerprint, &root.display().to_string(), &names) {
        Ok(true) => {
            eprintln!(
                "{fingerprint} may open {} with {}; a running listener applies this within a second",
                root.display(),
                names.join(",")
            );
            ExitCode::SUCCESS
        }
        Ok(false) => {
            eprintln!("error: {fingerprint} is not a paired device");
            ExitCode::from(2)
        }
        Err(e) => refused(&e.0),
    }
}

/// `--revoke-workspace <fingerprint> <folder>` (`SPEC-0364` behaviour 14).
pub fn revoke_workspace(
    state: &Path,
    fingerprint: &str,
    folder: &Path,
    allow_file: bool,
) -> ExitCode {
    // A folder that is gone is matched as written.
    let root = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let store = match Store::open(Side::Serve, &store_dir(state), allow_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    match store.revoke_workspace(fingerprint, &root.display().to_string()) {
        Ok(true) => {
            eprintln!(
                "{fingerprint} may no longer open {}; a running listener ends its sessions there \
                 within a second",
                root.display()
            );
            ExitCode::SUCCESS
        }
        Ok(false) => {
            eprintln!("{fingerprint} had no grant for {}", root.display());
            ExitCode::SUCCESS
        }
        Err(e) => refused(&e.0),
    }
}

/// `--device-log`: the newest lines of the log, one JSON object per line.
pub fn show_log(state: &Path, fingerprint: Option<&str>) -> ExitCode {
    for line in ferris_idea_pairing::audit::read_log(state, fingerprint, 200) {
        print_json(&line.to_string());
    }
    ExitCode::SUCCESS
}

/// `--access-off`: a running listener closes everything within a second.
pub fn switch_off(state: &Path, allow_file: bool) -> ExitCode {
    let store = match Store::open(Side::Serve, &store_dir(state), allow_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    match store.set_access_off(true) {
        Ok(()) => {
            eprintln!("remote access is off; a running listener closes within a second");
            ExitCode::SUCCESS
        }
        Err(e) => refused(&e.0),
    }
}

/// Runs the listener until the process ends.
pub fn run(set: Option<WorkspaceSet>, state: &Path, o: PairOptions) -> ExitCode {
    let store = match Store::open(Side::Serve, &store_dir(state), o.key_file) {
        Ok(s) => s,
        Err(e) => return refused(&e.0),
    };
    // A key that cannot be read refuses the start before anything listens.
    if let Err(e) = store.identity() {
        return refused(&e.0);
    }
    // A device opens only the folders it was granted (`SPEC-0324` behaviour 2, `SPEC-0364`).
    let Some(set) = set.filter(|_| o.has_folder) else {
        eprintln!(
            "error: --pair needs a folder: a paired device opens only the folders served \
             (ferris-idea serve <folder>… --pair)"
        );
        return ExitCode::from(2);
    };
    let served = set.workspaces();
    if let Some(ids) = &o.grant_workspaces
        && let Some(unknown) = ids.iter().find(|id| served.iter().all(|w| &w.id != *id))
    {
        let known: Vec<&str> = served.iter().map(|w| w.id.as_str()).collect();
        eprintln!(
            "error: --grant-workspaces names {unknown}, which is not served; the workspaces are {}",
            known.join(", ")
        );
        return ExitCode::from(2);
    }
    for w in &served {
        if let Some(root) = &w.root {
            eprintln!("workspace {}: {}", w.id, root.display());
        }
    }
    let options = ListenOptions {
        addr: o.addr,
        allow_network: o.allow_network,
        new_device: o.new_device,
        qr: o.qr,
        timing: Timing::default(),
        limits: Limits::default(),
    };
    let console = Arc::new(Terminal {
        grant: o.grant,
        workspaces: o.grant_workspaces,
    });
    let control_set = set.clone();
    match listen(options, store, set, console) {
        Ok(running) => {
            let _control =
                crate::control_socket(o.run_dir.as_deref(), running.addr.port(), control_set, None);
            let status_file = store_dir(state).join(RELAY_STATUS_FILE);
            if let Some(route) = o.relay {
                eprintln!(
                    "relay {}: relay key fingerprint {}",
                    route.address,
                    fingerprint(&route.key)
                );
                running.attach_relay(route);
            }
            let (mut written, mut at) = (None, std::time::Instant::now());
            while !running.stopped() {
                if let Some(now) = running.relay_status()
                    && (written.as_ref() != Some(&now) || at.elapsed() >= STATUS_REFRESH)
                {
                    if let Err(e) = write_relay_status(&status_file, &now) {
                        eprintln!("relay status not written: {e}");
                    }
                    (written, at) = (Some(now), std::time::Instant::now());
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            if written.is_some() {
                let _ = std::fs::remove_file(&status_file);
            }
            ExitCode::SUCCESS
        }
        Err(ListenError::Keys(e)) => refused(&e.0),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0366 v7 AK-17: the name in the questions of a pairing is one short line in quotes at a
    /// terminal, and as the device sent it elsewhere.
    #[test]
    fn a_device_is_named_in_quotes_at_a_terminal() {
        let name = "pad\u{1b}[2J\nDigits: \"1\"\u{202e}";
        assert_eq!(
            named(name, true),
            "\"pad\u{fffd}↵Digits: \\\"1\\\"\u{fffd}\""
        );
        assert_eq!(named(name, false), name);
        assert_eq!(named(&"x".repeat(9000), true).chars().count(), 63);
        // The picture of the link holds nothing the cleaner takes out.
        let qr = qr_text("ferris-idea-pair://example");
        assert_eq!(ferris_idea_core::terminal_text::clean(&qr), qr);
    }

    #[test]
    fn rights_always_hold_view_and_refuse_unknown_names() {
        assert_eq!(parse_rights("").unwrap(), [Right::View]);
        assert_eq!(
            parse_rights("edit, run").unwrap(),
            [Right::View, Right::Edit, Right::Run]
        );
        assert!(parse_rights("root").unwrap_err().contains("unknown right"));
    }

    #[test]
    fn relay_options_come_in_pairs_with_pair_and_a_64_digit_key() {
        let key = "ab".repeat(32);
        assert_eq!(relay_route(None, None, false), Ok(None));
        let route = relay_route(Some("relay.example:47200"), Some(&key.to_uppercase()), true)
            .unwrap()
            .unwrap();
        assert_eq!(route.key, [0xab; 32]);
        assert!(
            relay_route(Some("r:1"), None, true)
                .unwrap_err()
                .contains("--relay-key")
        );
        assert!(
            relay_route(None, Some(&key), true)
                .unwrap_err()
                .contains("--relay ")
        );
        assert!(
            relay_route(Some("r:1"), Some(&key), false)
                .unwrap_err()
                .contains("--pair")
        );
        for bad in ["ab12", &"zz".repeat(32), &"a".repeat(65), &"é".repeat(32)] {
            let e = relay_route(Some("r:1"), Some(bad), true).unwrap_err();
            assert!(e.contains("64 hex digits") && !e.contains(bad), "{e}");
        }
        for bad in ["relay", ":47200", "relay:0", "relay:port"] {
            assert!(
                relay_route(Some(bad), Some(&key), true)
                    .unwrap_err()
                    .contains("<host>:<port>")
            );
        }
    }

    #[test]
    fn the_default_address_is_loopback() {
        assert!(default_address().ip().is_loopback());
    }
}
