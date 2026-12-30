//! The integration tests of `ferris-idea-serve` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.

mod capabilities_stdio;
mod every_host;
mod help_cli;
#[cfg(unix)]
mod leaving;
mod oidc_process;
mod operations_cli;
mod people_cli;
mod relay_serve;
mod room_stdio;
#[cfg(unix)]
mod rooms_sealed;
mod selfhost_programs;
#[cfg(unix)]
mod workspace_agent_relay;
#[cfg(unix)]
mod workspace_agents;
#[cfg(unix)]
mod workspace_ai;
#[cfg(unix)]
mod workspace_documents;
#[cfg(unix)]
mod workspace_ending;
#[cfg(unix)]
mod workspace_inner;
#[cfg(unix)]
mod workspace_limits;
#[cfg(unix)]
mod workspace_network;
#[cfg(unix)]
mod workspace_previews;
#[cfg(unix)]
mod workspace_process;
#[cfg(unix)]
mod workspace_real;
#[cfg(unix)]
mod workspace_served;
#[cfg(unix)]
mod workspace_start;
#[cfg(unix)]
mod workspace_tokens;
#[cfg(unix)]
mod workspace_told;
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

/// The program that a server of these tests keeps for its workspaces, a small file. A server copies it at
/// each start and reads it whole before each container and each agent. A debug build of the real one has
/// 640 MB: with four such tests at once a small machine did little else, and starts of a second took over
/// 30. What runs in a workspace is the real one all the same: the fake engine starts what
/// `run_locally(BACKEND, ..)` names. On a real engine the real one is kept.
#[cfg(unix)]
fn kept_backend() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/kept_backend.sh")
}
