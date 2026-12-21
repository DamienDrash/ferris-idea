use super::*;
use crate::claude_plan::{FoundBy, Program, SignIn, Version};
use std::path::PathBuf;

fn settings(subscription: &str, backend: ClaudeBackend, endpoint: &str) -> AiSettings {
    AiSettings {
        enabled: true,
        subscription: subscription.into(),
        claude_backend: Some(backend),
        endpoint: endpoint.into(),
        model: "m".into(),
        ..AiSettings::default()
    }
}

fn found(version: Result<Version, Reason>, sign_in: Option<SignInState>) -> Check {
    Check {
        program: Ok(Program {
            path: PathBuf::from("/Users/someone/.local/bin/claude"),
            found_by: FoundBy::Path,
        }),
        version: Some(version),
        sign_in: sign_in.map(|state| SignIn {
            state,
            expires_at: None,
        }),
    }
}

const NEW: Version = Version(2, 1, 341);

fn plan(name: &str) -> Option<SignInState> {
    Some(SignInState::Plan(Some(name.into())))
}

/// `SPEC-0368` v2.5 behaviour 3's table, on macOS and elsewhere: headline, both lines and one
/// next step; no line carries a reason code, a path or a variable name (AK-29).
#[test]
fn every_state_has_one_next_step() {
    let on_plan = settings("claude", ClaudeBackend::Plan, "");
    let missing = Check {
        program: Err(Reason::NotInstalled),
        version: None,
        sign_in: None,
    };
    let old = found(Err(Reason::VersionTooOld(Version(2, 1, 200))), None);
    let out = found(Ok(NEW), Some(SignInState::NotSignedIn));
    let console = found(Ok(NEW), Some(SignInState::Console));
    let max = found(Ok(NEW), plan("Max"));
    type Row<'a> = (
        &'a Check,
        TokenState,
        bool,
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        Option<NextStep>,
    );
    let rows: [Row; 9] = [
        (
            &missing,
            TokenState::Missing,
            true,
            "Claude Code is not installed.",
            None,
            None,
            Some(NextStep::Install),
        ),
        (
            &old,
            TokenState::Missing,
            true,
            "Claude Code 2.1.200 is too old. Version 2.1.334 or newer is needed.",
            None,
            None,
            Some(NextStep::Update),
        ),
        (
            &out,
            TokenState::Missing,
            true,
            "Claude Code is installed but not signed in.",
            Some("Sign in first."),
            Some("Sign in first."),
            Some(NextStep::SignIn),
        ),
        (
            &console,
            TokenState::Missing,
            true,
            "Signed in to the Anthropic Console — use is billed to that account, not to a plan.",
            Some("Uses the Console account."),
            Some("Needs your Claude plan."),
            Some(NextStep::SignInWithPlan),
        ),
        (
            &max,
            TokenState::Missing,
            true,
            "Signed in with your Claude plan (Max).",
            Some("Ready."),
            Some("Needs its own sign-in token."),
            Some(NextStep::Connect),
        ),
        (
            &max,
            TokenState::Assigned,
            true,
            "Signed in with your Claude plan (Max).",
            Some("Ready."),
            Some("Ready, with a sign-in token for this project."),
            None,
        ),
        (
            &max,
            TokenState::Missing,
            false,
            "Signed in with your Claude plan (Max).",
            Some("Ready."),
            Some("Ready."),
            None,
        ),
        (
            &max,
            TokenState::Assigned,
            false,
            "Signed in with your Claude plan (Max).",
            Some("Ready."),
            Some("Ready."),
            None,
        ),
        (
            &max,
            TokenState::Refused,
            true,
            "Signed in with your Claude plan (Max).",
            Some("Ready."),
            Some("Its sign-in token no longer works."),
            Some(NextStep::ReplaceToken),
        ),
    ];
    for (check, token, mac, headline, chat, agent, next) in rows {
        let s = state(&on_plan, Some(check), token, mac, false);
        assert_eq!(s.headline.as_deref(), Some(headline), "{headline}");
        assert_eq!(s.chat.as_ref().map(|l| l.text.as_str()), chat, "{headline}");
        assert_eq!(
            s.agent.as_ref().map(|l| l.text.as_str()),
            agent,
            "{headline}"
        );
        assert_eq!(s.next, next, "{headline} {token:?} {mac}");
        for text in [s.headline.clone()]
            .into_iter()
            .flatten()
            .chain(s.chat.iter().map(|l| l.text.clone()))
            .chain(s.agent.iter().map(|l| l.text.clone()))
        {
            assert!(text.ends_with('.'), "{text}");
            for word in [
                "/",
                "CLAUDE_CODE_",
                "process-env",
                "setup-token",
                "no_sign_in_token",
                "_",
            ] {
                assert!(!text.contains(word), "{text} holds {word}");
            }
        }
    }
    // Before the first check nothing is said.
    let s = state(&on_plan, None, TokenState::Missing, true, false);
    assert_eq!(
        (s.headline, s.chat, s.agent, s.next),
        (None, None, None, None)
    );
}

/// The Claude Agent does not depend on what the chat uses; with the API key it needs the plan,
/// and the chat line follows Chat uses (`SPEC-0368` v2.5 behaviour 5, `SPEC-0160` v4).
#[test]
fn the_agent_is_independent_of_what_the_chat_uses() {
    let max = found(Ok(NEW), plan("Max"));
    let ollama = settings("", ClaudeBackend::Plan, "http://localhost:11434/v1");
    let s = state(&ollama, Some(&max), TokenState::Assigned, true, false);
    assert_eq!(s.chat_uses, ChatUses::Endpoint);
    assert!(s.agent_ready());
    assert_eq!(s.chat.as_ref().unwrap().state, LineState::NotUsed);
    assert_eq!(agent_blocked(&ollama, &s), None);

    let key = settings(
        "claude",
        ClaudeBackend::ApiKey,
        "https://api.anthropic.com/v1",
    );
    let s = state(&key, Some(&max), TokenState::Missing, true, true);
    assert_eq!(s.chat_uses, ChatUses::ClaudeApiKey);
    assert_eq!(s.chat.as_ref().unwrap().text, "Ready.");
    assert_eq!(s.agent.as_ref().unwrap().text, "Needs your Claude plan.");
    assert_eq!(s.next, None);
    assert_eq!(
        agent_blocked(&key, &s),
        Some(("Needs your Claude plan — Set up…", AgentFix::ClaudeSettings))
    );
    let s = state(&key, Some(&max), TokenState::Missing, true, false);
    assert_eq!(s.chat.unwrap().text, "Needs an Anthropic API key.");

    // A saved Anthropic template without a subscription is the same single state.
    let template = settings("", ClaudeBackend::ApiKey, "https://api.anthropic.com/v1");
    assert_eq!(ChatUses::of(&template), ChatUses::ClaudeApiKey);
    assert_eq!(
        ChatUses::of(&settings("", ClaudeBackend::ApiKey, " ")),
        ChatUses::NotSetUp
    );
    assert_eq!(
        ChatUses::of(&settings("codex", ClaudeBackend::Plan, "")),
        ChatUses::Codex
    );

    // AI features off blocks the agent first.
    let mut off = ollama.clone();
    off.enabled = false;
    let s = state(&off, Some(&max), TokenState::Assigned, true, false);
    assert_eq!(
        agent_blocked(&off, &s),
        Some(("AI features are off", AgentFix::UseAiFeatures))
    );
    let out = found(Ok(NEW), Some(SignInState::NotSignedIn));
    let s = state(&ollama, Some(&out), TokenState::Missing, true, false);
    assert_eq!(agent_blocked(&ollama, &s).unwrap().1, AgentFix::SignIn);
    let s = state(&ollama, Some(&max), TokenState::Missing, true, false);
    assert_eq!(
        agent_blocked(&ollama, &s),
        Some(("Needs a sign-in token — Connect…", AgentFix::Connect))
    );
    assert!(claude_agent_offered(Some(&max)));
    let missing = Check {
        program: Err(Reason::NotInstalled),
        version: None,
        sign_in: None,
    };
    assert!(!claude_agent_offered(Some(&missing)));
    let s = state(&ollama, Some(&missing), TokenState::Missing, true, false);
    assert_eq!(agent_blocked(&ollama, &s).unwrap().1, AgentFix::Install);
}

/// The error card's sentence for a start without a token holds no code, command or variable
/// (`SPEC-0368` v2.5 behaviour 39).
#[test]
fn no_token_sentence_has_no_code() {
    let wire = ferris_idea_core::agent_host::claude_adapter::NO_TOKEN;
    assert_eq!(person_sentence(wire), Some(NO_TOKEN_SENTENCE));
    assert_eq!(person_sentence("program_exited: 1"), None);
    for word in [
        "no_sign_in_token",
        "setup-token",
        "CLAUDE_CODE_",
        "process-env",
        "`",
    ] {
        assert!(!NO_TOKEN_SENTENCE.contains(word), "{word}");
    }
}
