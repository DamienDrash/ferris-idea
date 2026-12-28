//! `ferris-idea-serve`: the headless backend for hosts (`SPEC-0321` behaviour 1).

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

use std::process::ExitCode;

const USAGE: &str = "usage: ferris-idea-serve serve [<folder>] --stdio | --attach <session> | --pair | --wss | --devices | --revoke <fingerprint> | --rights <fingerprint> <list> | --device-log | --access-off; ferris-idea-serve device …; ferris-idea-serve mcp <folder>; ferris-idea-serve selfhost --config <file>; ferris-idea-serve export --config <file> --out <archive>; ferris-idea-serve gateway …; ferris-idea-serve --deprecations; ferris-idea-serve --version; ferris-idea-serve <command> --help";

const GATEWAY: &str = "usage: ferris-idea-serve gateway --within <range> --port <port> [--allow <host:port>]… | --within <range> --port <port> --check | --within <range> --to <address> --connect <port> (selfhost runs it in a container of its own; not for use by hand)";

fn gateway(args: &[String]) -> ExitCode {
    if args.iter().any(|a| ferris_idea_serve::is_help(a)) {
        println!("{GATEWAY}");
        return ExitCode::SUCCESS;
    }
    match ferris_idea_netguard::gateway::run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    // Ferris IDEA's Git credential helper (SPEC-0353 v4 behaviour 12c), run by a Git command that
    // Ferris IDEA started: before anything reads settings or the environment.
    #[cfg(feature = "mcp")]
    {
        let mut raw = std::env::args().skip(1);
        if raw.next().as_deref() == Some("vault") && raw.next().as_deref() == Some("git-credential")
        {
            let rest: Vec<String> = raw.collect();
            return ExitCode::from(ferris_idea_mcp::vault_git_credential(
                &rest,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            ));
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The program of a workspace's egress gateway (`SPEC-0387` behaviour 34), alone in a container
    // that is read-only: it reads no settings and moves none.
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "gateway"
    {
        return gateway(rest);
    }
    // The first program of an AI agent in its container (`SPEC-0386` behaviour 67g).
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "agent-run"
    {
        return ferris_idea_containers::devcontainer::agent_run::run(rest);
    }
    // The settings folder of the product's former name moves once (`SPEC-0356` behaviour 1).
    if let Some(line) = ferris_idea_core::takeover::take_over_user_config().message() {
        eprintln!("{line}");
    }
    match args.as_slice() {
        [flag] if flag == "--version" => {
            println!("{}", ferris_idea_core::release::version_line());
            ExitCode::SUCCESS
        }
        // `SPEC-0386` v2 behaviour 44.
        [flag] if flag == "--deprecations" => ferris_idea_serve::operations::deprecations(),
        // `SPEC-0321` v6 behaviour 1a.
        [flag] if ferris_idea_serve::is_help(flag) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        [cmd, flag] if cmd == "mcp" && ferris_idea_serve::is_help(flag) => {
            println!("usage: ferris-idea-serve mcp <folder>");
            ExitCode::SUCCESS
        }
        [cmd, rest @ ..] if cmd == "serve" => ferris_idea_serve::serve_cli(rest),
        // `SPEC-0386` v2 behaviours 1 and 30.
        [cmd, rest @ ..] if cmd == "selfhost" => ferris_idea_serve::operations::selfhost_cli(rest),
        [cmd, rest @ ..] if cmd == "export" => ferris_idea_serve::operations::export_cli(rest),
        [cmd, rest @ ..] if cmd == "device" => ferris_idea_serve::device::run(rest),
        #[cfg(feature = "mcp")]
        [cmd, folder] if cmd == "mcp" => match ferris_idea_serve::mcp_stdio(folder.as_ref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
