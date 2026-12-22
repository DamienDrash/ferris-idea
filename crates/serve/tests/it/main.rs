//! The integration tests of `ferris-idea-serve` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod capabilities_stdio;
mod every_host;
mod help_cli;
mod oidc_process;
mod operations_cli;
mod people_cli;
mod relay_serve;
mod room_stdio;
mod selfhost_programs;
mod workspaces_cli;
mod wss_serve;

/// The records of the sealed audit log of `state` (`SPEC-0385` behaviour 52), one per line; a
/// listener writes no plain `remote/audit.jsonl` beside it.
fn sealed_audit(state: &std::path::Path) -> String {
    assert!(!state.join("remote/audit.jsonl").exists());
    let identity = ferris_idea_serve::identity::open(state, false).unwrap();
    let query = ferris_idea_identity::service::Query {
        limit: Some(500),
        ..Default::default()
    };
    identity
        .query(&query)
        .unwrap()
        .iter()
        .map(|r| serde_json::to_string(r).unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}
