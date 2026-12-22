//! The egress gateway's program alone, for the tests with a real engine
//! (`crates/containers/tests/workspace_live.rs`): `gateway --within … --port … [--allow …]`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((first, rest)) if first == "gateway" => ferris_idea_netguard::gateway::run(rest),
        _ => Err("the only command is gateway".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
