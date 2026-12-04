//! `ferris-idea serve` (`SPEC-0317` v2 detail 6, `ADR-0026`, M10.3): the headless backend of a
//! remote project. `--stdio` speaks the session protocol on standard input and output (the SSH
//! channel); standard error carries log lines only. `--attach <session>` bridges standard input
//! and output to a waiting session's reattach socket. `--pair` (`SPEC-0321`) starts the encrypted
//! listener for hosts without SSH, on loopback unless the network is explicitly allowed; without it
//! nothing listens on the network. `--wss` (`SPEC-0325`) starts the secure WebSocket endpoint for
//! browsers: TLS only, authenticated, on loopback unless the network is explicitly allowed.

pub mod device;
pub mod pair;
pub mod wss;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_session::{Backend, BackendConfig, Transport};

/// Whether `arg` asks for the usage: `--help` or `-h` (`SPEC-0321` v6 behaviour 1a).
pub fn is_help(arg: &str) -> bool {
    matches!(arg, "-h" | "--help")
}

/// The usage of `ferris-idea serve` (and `ferris-idea-serve serve`), printed by `--help`
/// (`SPEC-0321` v6 behaviour 1a): every option the parser accepts.
pub const SERVE_USAGE: &str = "\
usage: ferris-idea serve [<folder>] --stdio [--state-dir <dir>] [--run-dir <dir>] [--reattach-minutes <n>]
       ferris-idea serve <folder>… --pair [--listen <addr>:<port>] [--allow-network] [--new-device]
                      [--grant <rights>] [--grant-workspaces <ids>] [--key-file] [--qr]
       ferris-idea serve [<folder>] --wss --wss-cert <file> --wss-key <file> --wss-origin <origin>…
                      [--wss-rights <rights>] [--wss-secret-file <file>] [--listen <addr>:<port>]
                      [--allow-network]
       ferris-idea serve --attach <session> [--run-dir <dir>]
       ferris-idea serve --devices | --revoke <fingerprint> | --rights <fingerprint> <rights>
                      | --device-log | --device-log-of <fingerprint> | --access-off  [--key-file]
       ferris-idea serve --grant-workspace <fingerprint> <folder> <rights>
                      | --revoke-workspace <fingerprint> <folder>  [--key-file]
       ferris-idea serve --help
(ferris-idea-serve serve … takes the same arguments.)

The headless backend of a remote project.
modes:
  --stdio                     speak the session protocol on standard input and output (SSH)
  --pair                      listen for paired devices, encrypted; loopback unless allowed;
                              several folders are served as separate workspaces (at most 16)
  --wss                       serve browsers over secure WebSocket; TLS only, authenticated
  --attach <session>          bridge standard input and output to a waiting session
options:
  --state-dir <dir>           folder of the key store and the audit log (default: settings folder)
  --run-dir <dir>             folder of the reattach sockets
  --reattach-minutes <n>      how long a session waits to be reattached, 1 to 60
  --listen <addr>:<port>      address to listen on (--pair, --wss)
  --allow-network             allow an address other than loopback
  --new-device                open a pairing window although devices are paired
  --grant <rights>            rights of the device paired now (default: view)
  --grant-workspaces <ids>    workspaces the device paired now may open (several folders)
  --key-file                  keep keys in a file instead of the system keychain
  --qr                        also show the pairing link as a QR code
  --wss-cert <file>           certificate chain (PEM)
  --wss-key <file>            private key (PEM), readable by its owner only
  --wss-origin <origin>       an https origin browsers may connect from (repeatable)
  --wss-rights <rights>       rights of browser sessions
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
  -h, --help                  print this help
";

struct Options {
    help: bool,
    folders: Vec<PathBuf>,
    stdio: bool,
    attach: Option<String>,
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
    wss: bool,
    wss_cert: Option<PathBuf>,
    wss_key: Option<PathBuf>,
    wss_origins: Vec<String>,
    wss_rights: Option<Vec<ferris_idea_session::Right>>,
    wss_secret_file: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        help: false,
        folders: Vec::new(),
        stdio: false,
        attach: None,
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
        wss: false,
        wss_cert: None,
        wss_key: None,
        wss_origins: Vec::new(),
        wss_rights: None,
        wss_secret_file: None,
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
            "--wss" => o.wss = true,
            "--wss-cert" => o.wss_cert = Some(PathBuf::from(value("--wss-cert")?)),
            "--wss-key" => o.wss_key = Some(PathBuf::from(value("--wss-key")?)),
            "--wss-origin" => o.wss_origins.push(value("--wss-origin")?),
            "--wss-rights" => o.wss_rights = Some(pair::parse_rights(&value("--wss-rights")?)?),
            "--wss-secret-file" => {
                o.wss_secret_file = Some(PathBuf::from(value("--wss-secret-file")?));
            }
            "--pair" => o.pair = true,
            "--allow-network" => o.allow_network = true,
            "--new-device" => o.new_device = true,
            "--key-file" => o.key_file = true,
            "--devices" => o.devices = true,
            "--revoke" => o.revoke = Some(value("--revoke")?),
            "--qr" => o.qr = true,
            "--access-off" => o.access_off = true,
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
    Ok(o)
}

/// The peer as the audit log names it: `ssh:<user>@<window host>` behind SSH.
fn peer() -> String {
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
            eprint!("{SERVE_USAGE}");
            return ExitCode::from(2);
        }
    };
    if o.help {
        print!("{SERVE_USAGE}");
        return ExitCode::SUCCESS;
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
    let Some(state) = o
        .state_dir
        .clone()
        .or_else(ferris_idea_core::user_config_dir)
    else {
        eprintln!("error: no folder for the key store and the audit log (HOME unset)");
        return ExitCode::from(2);
    };
    if o.devices {
        return pair::list_devices(&state, o.key_file);
    }
    if let Some(fingerprint) = &o.revoke {
        return pair::revoke(&state, fingerprint, o.key_file);
    }
    if let Some((fingerprint, rights)) = &o.rights {
        return pair::set_rights(&state, fingerprint, rights, o.key_file);
    }
    if let Some((fingerprint, folder, rights)) = &o.grant_workspace {
        return pair::grant_workspace(&state, fingerprint, folder, rights, o.key_file);
    }
    if let Some((fingerprint, folder)) = &o.revoke_workspace {
        return pair::revoke_workspace(&state, fingerprint, folder, o.key_file);
    }
    if let Some(fingerprint) = &o.device_log {
        return pair::show_log(&state, fingerprint.as_deref());
    }
    if o.access_off {
        return pair::switch_off(&state, o.key_file);
    }
    if !o.stdio && !o.pair && !o.wss {
        eprintln!("error: ferris-idea serve needs --stdio, --pair or --wss");
        return ExitCode::from(2);
    }
    if [o.stdio, o.pair, o.wss].into_iter().filter(|m| *m).count() > 1 {
        eprintln!("error: --stdio, --pair and --wss exclude each other");
        return ExitCode::from(2);
    }
    // Several folders are a workspace set behind the pairing listener (SPEC-0364 behaviour 17).
    if o.folders.len() > 1 && !o.pair {
        eprintln!(
            "error: several folders are served only with --pair; --stdio and --wss serve one folder"
        );
        return ExitCode::from(2);
    }
    let mut config = BackendConfig {
        build: ferris_idea_core::release::version_line(),
        folder: o.folders.first().cloned(),
        state_dir: o
            .state_dir
            .clone()
            .or_else(ferris_idea_core::user_config_dir),
        run_dir,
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
    if o.pair {
        let options = pair::PairOptions {
            addr: o.listen.unwrap_or_else(pair::default_address),
            allow_network: o.allow_network,
            new_device: o.new_device,
            grant: o.grant.clone(),
            grant_workspaces: o.grant_workspaces.clone(),
            key_file: o.key_file,
            qr: o.qr,
            has_folder: !o.folders.is_empty(),
        };
        if !options.has_folder {
            return pair::run(None, &state, options);
        }
        // Each folder is a workspace of its own: its host families and its room (SPEC-0364
        // behaviour 1).
        let set = match ferris_idea_session::WorkspaceSet::build(&o.folders, &config, bind_host) {
            Ok(set) => set,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        return pair::run(Some(set), &state, options);
    }
    let backend = Backend::new(config);
    bind_host(&backend);
    if o.wss {
        return wss::run(
            backend,
            wss::WssOptions {
                addr: o.listen,
                allow_network: o.allow_network,
                cert: o.wss_cert.clone(),
                key: o.wss_key.clone(),
                origins: o.wss_origins.clone(),
                rights: o.wss_rights.clone(),
                secret_file: o.wss_secret_file.clone(),
                has_folder: !o.folders.is_empty(),
            },
        );
    }
    let watcher = backend.clone();
    let transport = Transport {
        reader: Box::new(std::io::stdin()),
        writer: Box::new(std::io::stdout()),
        // Standard input cannot be interrupted; without any session the process ends instead.
        closer: Arc::new(move || {
            if watcher.sessions() == 0 {
                std::process::exit(0);
            }
        }),
    };
    backend.serve(transport);
    // Standard input ended (bye or a broken channel): wait for the session to end.
    backend.wait_idle(Duration::from_secs(u64::MAX / 4));
    ferris_idea_languages::pool::shutdown();
    ExitCode::SUCCESS
}

/// Binds the host's method families and the project room to `backend` (SPEC-0318, SPEC-0323).
fn bind_host(backend: &Backend) {
    // Language servers, search, Git, terminals, runs, ports, the debug-adapter start and the
    // host's MCP tools (SPEC-0318).
    ferris_idea_host::bind(
        backend,
        ferris_idea_host::HostOptions {
            #[cfg(feature = "mcp")]
            mcp: Some(Arc::new(ServeMcp)),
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
    let runtime = tokio::runtime::Runtime::new()?;
    ferris_idea_languages::pool::enable();
    let served = runtime.block_on(ferris_idea_mcp::serve_stdio(workspace));
    ferris_idea_languages::pool::shutdown();
    served.map_err(|e| e.to_string().into())
}

/// The host's MCP tools for `mcp.*` (SPEC-0318 behaviour 29): Ferris IDEA's MCP server for the host
/// project, with that project's agent rights and safe mode.
#[cfg(feature = "mcp")]
struct ServeMcp;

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
        let server = ferris_idea_mcp::IdeServer::new(ws);
        mcp_runtime()?.block_on(ferris_idea_mcp::call::list_tools(server))
    }

    fn call(
        &self,
        root: &std::path::Path,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        use ferris_idea_mcp::call::{Answer, call_once};
        let ws = ferris_idea_core::Workspace::open(root).map_err(|e| e.to_string())?;
        let server = ferris_idea_mcp::IdeServer::new(ws);
        match mcp_runtime()?.block_on(call_once(server, tool, arguments))? {
            Answer::Ok(v) => Ok(v),
            Answer::ToolError(m) => Err(m),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
