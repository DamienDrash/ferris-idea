//! The vault's Git credential helper as a program of its own (`SPEC-0353` v4 behaviour 12c): the
//! same as `ferris-idea vault git-credential <action>`, for the crate's tests and for hosts that
//! run the MCP server without the app.

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::ExitCode::from(ferris_idea_vault::git_credential::helper_main(
        &args,
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    ))
}
