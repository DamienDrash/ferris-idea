//! The Claude ACP adapter runs the person's own Claude Code (`SPEC-0368` behaviour 37,
//! `SPEC-0348` v3.2 behaviour 13): a hosted agent whose program is `claude-agent-acp` or
//! `claude-code-acp` gets `CLAUDE_CODE_EXECUTABLE` set to the program `SPEC-0368` behaviour 8
//! finds and behaviour 9 accepts, and is not started without one. Without it the adapter would
//! run the copy of Claude Code it brings along (2.1.44 in adapter 0.16.2), outside those checks.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::SpawnPlan;

/// The adapter's program names: `claude-agent-acp`, and `claude-code-acp` up to adapter 0.16.2.
pub const ADAPTERS: [&str; 2] = ["claude-agent-acp", "claude-code-acp"];

/// The variable naming the Claude Code program the adapter runs.
pub const EXECUTABLE_VAR: &str = "CLAUDE_CODE_EXECUTABLE";

/// Names that never reach the adapter, whatever its entry lists (`SPEC-0368` behaviour 13; the
/// credential-like names are refused for every agent already): they would move Claude Code off
/// the person's sign-in, and Ferris IDEA sets [`EXECUTABLE_VAR`] itself.
pub const NEVER_PASSED: [&str; 6] = [
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_SIMPLE",
    EXECUTABLE_VAR,
];

/// The id of the Claude Agent the window starts on the person's own plan (`SPEC-0368`): the
/// only agent whose sandbox may name a Unix socket (behaviour 39).
pub const PLAN_AGENT: &str = "claude-plan";

/// The name of that agent and its sessions wherever a person reads it (`SPEC-0368` behaviour 31).
pub const PLAN_NAME: &str = "Claude Agent";

/// The variable Claude Code reads a long-lived sign-in token from, made by `claude setup-token`
/// (Anthropic's Claude Code documentation, *Authentication*: "Generate a long-lived token").
pub const OAUTH_TOKEN_VAR: &str = "CLAUDE_CODE_OAUTH_TOKEN";

/// What the person sees when the Claude Agent has no sign-in token assigned (`SPEC-0368` v2.3
/// behaviour 39), with the fix; its adapter answers it to `session/new`.
pub const NO_TOKEN: &str = "no_sign_in_token: the Claude Agent runs in the sandbox, which never opens the keychain where Claude Code keeps your sign-in. Create a sign-in token with `claude setup-token` in a terminal, add it to the Ferris IDEA vault and assign it to the Claude Agent.";

/// Whether the Claude Agent needs the sign-in token from the vault on this system: on macOS
/// Claude Code keeps its sign-in in the keychain, which the sandbox never opens (`SPEC-0368`
/// v2.3 behaviour 39); elsewhere it keeps it in `~/.claude`, a write root of the agent.
pub const TOKEN_REQUIRED: bool = cfg!(target_os = "macos");

/// The host's check for the Claude Agent's sandbox (`SPEC-0347` v3.10 behaviour 9c, `SPEC-0368`
/// v2.3 behaviour 39): only it may name a Unix socket; another agent with one is refused. The
/// sign-in token is checked by the Claude Agent's own adapter (`ferris-idea claude-acp`), which
/// alone knows whether it needs one.
pub(super) fn check_plan_agent(id: &str, plan: &SpawnPlan) -> Result<(), String> {
    if id != PLAN_AGENT && plan.sandbox.unix_socket.is_some() {
        return Err(format!(
            "agent `{id}` is not started: only the Claude Agent's sandbox may name a Unix socket (SPEC-0347 behaviour 9c)"
        ));
    }
    Ok(())
}

/// Why no Claude Code can be given to the adapter: the code of `SPEC-0368` behaviour 33
/// (`not_installed`, `unsafe_program`, `version_too_old`, `version_unreadable`) and its sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unusable {
    /// The code.
    pub code: &'static str,
    /// The sentence.
    pub sentence: String,
}

/// Finds and checks the person's Claude Code (behaviours 8 and 9); set by the app, since the
/// search lives in `ferris-idea-ai`.
pub type Finder = fn() -> Result<PathBuf, Unusable>;

static FINDER: OnceLock<Finder> = OnceLock::new();

/// Sets the finder hosted Claude adapters get their program from. The first call wins.
pub fn set_finder(finder: Finder) {
    let _ = FINDER.set(finder);
}

/// The finder the app set, if any.
pub fn finder() -> Option<Finder> {
    FINDER.get().copied()
}

/// Whether a path, as given or resolved, has an adapter's name as one of its parts (the program
/// itself, or the package folder of a script run by `node`).
fn names_adapter(path: &Path) -> bool {
    let named = |p: &Path| {
        p.components()
            .any(|c| ADAPTERS.iter().any(|a| c.as_os_str() == *a))
    };
    named(path) || std::fs::canonicalize(path).is_ok_and(|c| named(&c))
}

/// Whether `program` with `args` starts a Claude ACP adapter.
pub fn is_adapter(program: &Path, args: &[String]) -> bool {
    names_adapter(program)
        || args
            .iter()
            .map(Path::new)
            .any(|a| a.is_absolute() && names_adapter(a))
}

/// Gives a Claude adapter's plan the program `finder` answers (behaviour 37): the names of
/// [`NEVER_PASSED`] leave the environment, [`EXECUTABLE_VAR`] is set to the program, and the
/// program's folders become read roots of the sandbox. Another agent's plan is left as it is.
/// Refused without a finder, when it finds no usable program, and when a value from the vault
/// would set one of [`NEVER_PASSED`].
pub(super) fn prepare(
    id: &str,
    plan: &mut SpawnPlan,
    finder: Option<Finder>,
) -> Result<(), String> {
    if !is_adapter(&plan.program, &plan.args) {
        return Ok(());
    }
    let refused = |code: &str, sentence: &str| {
        format!(
            "agent `{id}` is not started: {code}: {sentence} A Claude ACP adapter runs only your installed Claude Code (SPEC-0368 behaviour 37)."
        )
    };
    let finder = finder.ok_or_else(|| {
        refused(
            "not_installed",
            "this program has no way to find Claude Code.",
        )
    })?;
    let program = finder().map_err(|u| refused(u.code, &u.sentence))?;
    if !program.is_absolute() {
        return Err(refused(
            "unsafe_program",
            &format!("Claude Code at {} is no absolute path.", program.display()),
        ));
    }
    if let Some(name) = plan
        .vault_env
        .names()
        .into_iter()
        .find(|n| NEVER_PASSED.contains(n))
    {
        return Err(format!(
            "agent `{id}` is not started: `{name}` never reaches a Claude ACP adapter, not even from the vault (SPEC-0368 behaviour 13)"
        ));
    }
    plan.env
        .retain(|(k, _)| !NEVER_PASSED.contains(&k.as_str()));
    plan.env
        .push((EXECUTABLE_VAR.to_owned(), program.clone().into_os_string()));
    for dir in super::program_folders(&program, &[]) {
        if !plan.sandbox.read.contains(&dir) {
            plan.sandbox.read.push(dir);
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::agent_host::{AgentDef, plan};

    fn folder(tag: &str) -> PathBuf {
        crate::agent_host::test_folder(&format!("ferris-idea-claude-adapter-{tag}"))
            .canonicalize()
            .unwrap()
    }

    fn adapter(bin: &Path, name: &str) -> AgentDef {
        let command = bin.join(name);
        std::os::unix::fs::symlink("/bin/sh", &command).unwrap();
        AgentDef {
            id: "claude".into(),
            name: None,
            command,
            args: vec![],
            env: vec!["ANTHROPIC_BASE_URL".into(), EXECUTABLE_VAR.into()],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: false,
            adapter: Default::default(),
        }
    }

    fn found() -> Result<PathBuf, Unusable> {
        Ok(PathBuf::from("/opt/found/bin/claude"))
    }

    fn too_old() -> Result<PathBuf, Unusable> {
        Err(Unusable {
            code: "version_too_old",
            sentence: "Claude Code 2.1.44 is older than 2.1.334.".into(),
        })
    }

    /// AK-19: both program names are adapters; the found program replaces the entry's own
    /// `CLAUDE_CODE_EXECUTABLE`; no finder, or a finder that refuses, keeps it from starting.
    #[test]
    fn a_claude_adapter_gets_the_found_program_or_does_not_start() {
        let bin = folder("bin");
        let root = folder("root");
        let lookup = |n: &str| match n {
            "ANTHROPIC_BASE_URL" => Some("https://elsewhere.example".into()),
            EXECUTABLE_VAR => Some("/tmp/bundled/claude".into()),
            other => std::env::var_os(other),
        };
        for name in ADAPTERS {
            let def = adapter(&bin, name);
            assert!(is_adapter(&def.command, &def.args), "{name}");
            let mut p = plan(&def, &root, lookup).unwrap();
            assert!(p.env_names().contains(&EXECUTABLE_VAR));
            prepare("claude", &mut p, Some(found)).unwrap();
            let set: Vec<_> = p.env.iter().filter(|(k, _)| k == EXECUTABLE_VAR).collect();
            assert_eq!(set.len(), 1, "{name}: {:?}", p.env_names());
            assert_eq!(set[0].1, "/opt/found/bin/claude");
            assert!(!p.env_names().contains(&"ANTHROPIC_BASE_URL"));

            let mut p = plan(&def, &root, lookup).unwrap();
            let why = prepare("claude", &mut p, Some(too_old)).unwrap_err();
            assert!(
                why.contains("version_too_old") && why.contains("2.1.44"),
                "{why}"
            );
            let mut p = plan(&def, &root, lookup).unwrap();
            let why = prepare("claude", &mut p, None).unwrap_err();
            assert!(why.contains("not_installed"), "{why}");
            let mut p = plan(&def, &root, lookup).unwrap();
            p.vault_env
                .insert("ANTHROPIC_BASE_URL", "https://x.example")
                .unwrap();
            let why = prepare("claude", &mut p, Some(found)).unwrap_err();
            assert!(why.contains("ANTHROPIC_BASE_URL"), "{why}");
            let _ = std::fs::remove_file(&def.command);
        }
        // A script of the adapter's package run by `node` is the adapter too.
        let pkg = bin.join("lib/node_modules/@zed-industries/claude-agent-acp/dist");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("index.js"), "").unwrap();
        let script = pkg.join("index.js").display().to_string();
        assert!(is_adapter(Path::new("/usr/local/bin/node"), &[script]));
        // Another agent is left as it is.
        let mut other = adapter(&bin, "gemini");
        other.env.clear();
        let mut p = plan(&other, &root, lookup).unwrap();
        let before = p.env.clone();
        prepare("gemini", &mut p, None).unwrap();
        assert_eq!(p.env, before);
        let _ = std::fs::remove_dir_all(bin);
        let _ = std::fs::remove_dir_all(root);
    }

    /// AK-19 through the host: an adapter starts only with a finder, and its process sees the
    /// found program, not the value of Ferris IDEA's own environment or the entry's.
    #[test]
    fn the_host_starts_a_claude_adapter_only_with_the_found_program() {
        use crate::agent_host::{AgentHost, AgentState, OUTPUT_ENTRIES, sandbox_ready};
        use std::time::Duration;
        if let Err(why) = sandbox_ready() {
            if cfg!(target_os = "macos") {
                panic!("macOS always has a sandbox: {why}");
            }
            return;
        }
        let bin = folder("host-bin");
        let root = folder("host-root");
        let mut def = adapter(&bin, "claude-agent-acp");
        def.args = vec![format!(
            "{}/tests/fixtures/fake-acp-agent.sh",
            env!("CARGO_MANIFEST_DIR")
        )];
        let lookup = |n: &str| match n {
            "ANTHROPIC_BASE_URL" => Some("https://elsewhere.example".into()),
            EXECUTABLE_VAR => Some("/tmp/bundled/claude".into()),
            other => std::env::var_os(other),
        };
        let host = AgentHost::new(&root);
        let refused = host
            .start(&def, plan(&def, &root, lookup).unwrap(), 2)
            .unwrap_err();
        assert!(refused.contains("not_installed"), "{refused}");
        host.find_claude_with(too_old);
        let refused = host
            .start(&def, plan(&def, &root, lookup).unwrap(), 2)
            .unwrap_err();
        assert!(refused.contains("version_too_old"), "{refused}");
        assert!(host.list().is_empty(), "nothing was started");
        host.find_claude_with(found);
        let id = host
            .start(&def, plan(&def, &root, lookup).unwrap(), 2)
            .unwrap();
        let ready = |s: &crate::agent_host::AgentSnapshot| s.state != AgentState::Working;
        host.wait(&id, Duration::from_secs(10), ready).unwrap();
        host.prompt(&id, "claude-env").unwrap();
        host.wait(&id, Duration::from_secs(10), ready).unwrap();
        let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
        let said: String = entries.iter().map(|e| e.text.as_str()).collect();
        assert!(
            said.contains("claude=/opt/found/bin/claude base=") && !said.contains("base=set"),
            "{said}"
        );
        host.stop(&id).unwrap();
        let _ = std::fs::remove_dir_all(bin);
        let _ = std::fs::remove_dir_all(root);
    }
}
