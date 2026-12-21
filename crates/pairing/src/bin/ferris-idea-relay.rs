//! `ferris-idea-relay`: the optional relay the user hosts (`SPEC-0324` v5 behaviours 7a–7c,
//! `ADR-0040`). It forwards ciphertext between a host and a device whose keys are on its allow
//! list and holds no session key.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use ferris_idea_pairing::relay::{ALLOW_FILE, DEFAULT_RELAY_PORT, RelayOptions, run_relay};
use ferris_idea_pairing::{EXIT_REFUSED, Limits, Side, Store, Timing};

const USAGE: &str =
    "usage: ferris-idea-relay [--listen <addr>:<port>] [--allow-network] [--state <folder>]
       ferris-idea-relay key [--state <folder>]

  --listen <addr>:<port>  where to listen (default 127.0.0.1:47200)
  --allow-network         allow a non-loopback --listen address
  --state <folder>        the relay's key and allow list (default ~/.local/state/ferris-idea-relay)
  key                     print the relay's public key and end

Only endpoints whose keys are listed in <state>/allow (64 hex digits per line, 0600) can use the
relay. It never sees content: host and device encrypt end to end.";

fn default_state() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state/ferris-idea-relay"))
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut listen = SocketAddr::from(([127, 0, 0, 1], DEFAULT_RELAY_PORT));
    let (mut allow_network, mut key_only, mut state) = (false, false, default_state());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "key" => key_only = true,
            "--allow-network" => allow_network = true,
            "--listen" => match args.next().and_then(|v| v.parse().ok()) {
                Some(v) => listen = v,
                None => return usage("--listen needs <addr>:<port>"),
            },
            "--state" => match args.next() {
                Some(v) => state = Some(PathBuf::from(v)),
                None => return usage("--state needs a folder"),
            },
            other => return usage(&format!("unknown argument {other}")),
        }
    }
    let Some(state) = state else {
        return usage("no home folder; pass --state");
    };
    let identity = match Store::open_file(Side::Serve, &state).and_then(|s| s.identity()) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("ferris-idea-relay: {e}");
            return ExitCode::from(EXIT_REFUSED);
        }
    };
    if key_only {
        println!("{}", ferris_idea_pairing::relay::key_hex(&identity));
        return ExitCode::SUCCESS;
    }
    let options = RelayOptions {
        addr: listen,
        allow_network,
        allow: state.join(ALLOW_FILE),
        timing: Timing::default(),
        limits: Limits::default(),
        tap: None,
    };
    match run_relay(options, identity, Box::new(|line| eprintln!("{line}"))) {
        Ok(_running) => loop {
            std::thread::park();
        },
        Err(e) => {
            eprintln!("ferris-idea-relay: {e}");
            ExitCode::from(EXIT_REFUSED)
        }
    }
}

fn usage(why: &str) -> ExitCode {
    eprintln!("ferris-idea-relay: {why}\n{USAGE}");
    ExitCode::from(2)
}
