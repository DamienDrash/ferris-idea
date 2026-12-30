//! `SPEC-0393` AK-4: `ferris-idea mcp` leaves no agent and nothing an agent started when it ends.
//! `ferris-idea serve` is the program of `crates/serve`, whose tests show the same for it.

#[path = "../../../serve/tests/common/leaving_agents.rs"]
mod leaving_agents;

#[test]
fn mcp_ends_its_agents_however_it_ends() {
    leaving_agents::an_mcp_server_ends_its_agents(|scene| {
        let mut c = scene.command(env!("CARGO_BIN_EXE_ferris-idea"));
        c.arg("mcp").arg(&scene.project);
        c
    });
}
