//! `SPEC-0387` AK-21 (behaviours 24 to 26) in the server, on the fake engine (M18.5): a workspace's
//! short-lived OIDC tokens, from its start to its end.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ferris_idea_identity::jose;
use ferris_idea_operations::org::Role;
use ferris_idea_operations::selfhost::Audience;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::workspaces::{Tokens, tokens};
use serde_json::{Value, json};

use crate::workspace_start::{PEER, RUNNER, Setup, WAIT, gateway, selfhost_of, setup};

/// Half the life of a token, in seconds.
const HALF: u64 = 150;

/// A server whose workspaces get a token for two audiences.
fn with_tokens() -> (Setup, Arc<Tokens>) {
    let s = setup(&gateway(), None);
    let mut config = selfhost_of(s.dir.path(), &gateway());
    config.max_role = Role::Runner;
    config.origin = Some("https://ide.example.org".into());
    config.oidc_audiences = [
        ("aws", "sts.amazonaws.com"),
        ("gcp", "//iam.googleapis.com/p"),
    ]
    .map(|(file, audience)| Audience {
        file: file.into(),
        audience: audience.into(),
    })
    .to_vec();
    let made = tokens(&config, now(&s)).unwrap().expect("an issuer");
    s.server.tokens(Arc::clone(&made));
    (s, made)
}

fn now(s: &Setup) -> u64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() + s.ahead.load(Ordering::SeqCst)
}

/// The tokens written so far, each with its path.
fn written(s: &Setup) -> Vec<(String, String)> {
    let all = s.engine.secrets().into_iter();
    all.map(|(path, value)| (path, String::from_utf8(value).unwrap()))
        .collect()
}

/// The claims of `token`, checked as one that takes it would: by the published key that it names.
fn claims(token: &str, issuer: &Tokens, at: u64) -> Value {
    let keys = issuer.document("/oidc/jwks", at).unwrap();
    let keys = jose::parse_jwks(keys.as_bytes()).unwrap();
    let token = jose::parse(token).unwrap();
    let key = token.key(&keys).unwrap();
    token.verify(&key.key).unwrap();
    serde_json::from_slice(&token.payload).unwrap()
}

#[test]
fn a_workspace_has_its_tokens_from_the_first_command_until_its_end() {
    let (s, issuer) = with_tokens();
    let file = s.dir.path().join("data/projects/shop/.devcontainer");
    let file = file.join("devcontainer.json");
    let mut plan: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    plan["postCreateCommand"] = json!("echo first");
    std::fs::write(&file, plan.to_string()).unwrap();
    s.run();

    let first = written(&s);
    let paths: Vec<_> = first.iter().map(|(p, _)| p.as_str()).collect();
    let dir = "/run/ferris-idea/secrets/oidc";
    assert_eq!(paths, [format!("{dir}/aws"), format!("{dir}/gcp")]);
    let (aws, gcp) = (
        claims(&first[0].1, &issuer, now(&s)),
        claims(&first[1].1, &issuer, now(&s)),
    );
    assert_eq!(
        (&aws["aud"], &gcp["aud"]),
        (
            &json!("sts.amazonaws.com"),
            &json!("//iam.googleapis.com/p")
        )
    );
    assert_eq!(aws["iss"], "https://ide.example.org/oidc");
    let workspace = aws["workspace"].as_str().unwrap();
    assert!(s.list().contains(workspace), "{}", s.list());
    assert_eq!(
        aws["sub"],
        format!("org:acme:project:shop:workspace:{workspace}")
    );
    let life = aws["exp"].as_u64().unwrap() - aws["iat"].as_u64().unwrap();
    assert_eq!(life, 2 * HALF);

    // Before the first command of the project, and in no request, record or list.
    let bodies = s.engine.bodies();
    let at = |what: &str| bodies.iter().position(|b| b.contains(what)).expect("asked");
    assert!(at("oidc") < at("echo first"));
    let records = s.records.lock().unwrap().join("\n");
    assert!(records.contains("OIDC tokens aws gcp, "), "{records}");
    for (_, token) in &first {
        for said in [&bodies.join("\n"), &records, &s.list()] {
            assert!(!said.contains(token.as_str()), "a token is shown");
        }
    }

    // Nothing new in the first half of their life, new ones in the second.
    s.ahead.fetch_add(HALF - 60, Ordering::SeqCst);
    s.server.look();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(written(&s).len(), 2);
    s.ahead.fetch_add(60, Ordering::SeqCst);
    s.server.look();
    let since = Instant::now();
    while written(&s).len() < 4 {
        assert!(since.elapsed() < WAIT, "no new tokens");
        std::thread::sleep(Duration::from_millis(20));
    }
    let next = written(&s).split_off(2);
    assert_eq!(next[0].0, first[0].0);
    let renewed = claims(&next[0].1, &issuer, now(&s));
    assert_eq!(renewed["sub"], aws["sub"]);
    assert!(renewed["iat"].as_u64() >= aws["iat"].as_u64().map(|t| t + HALF));
    assert_ne!(renewed["jti"], aws["jti"]);

    // None for a workspace that ended.
    assert!(s.project.stop_for(PEER, &RUNNER).unwrap());
    s.until("stopped", |s| *s == State::Stopped);
    s.ahead.fetch_add(2 * HALF, Ordering::SeqCst);
    s.server.look();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(written(&s).len(), 4);
}

/// Behaviour 31: a first token that does not arrive ends the start, and nothing is left.
#[test]
fn a_workspace_without_its_tokens_does_not_start() {
    let (s, _) = with_tokens();
    s.engine.misbehave("a secret arrives cut off");
    assert_eq!(s.ask(&RUNNER), "workspace-starting");
    let failed = s.until("failed", |s| matches!(s, State::Failed(_)));
    assert!(format!("{failed:?}").contains("oidc/aws"), "{failed:?}");
    s.until("gone", |_| !s.list().contains("shop"));
    s.nothing_left();
}

/// Two projects must never share a `sub`, so a name that cannot be in one gets no token and no start.
#[test]
fn a_project_whose_name_cannot_be_in_a_token_does_not_start() {
    let (s, _) = with_tokens();
    let root = s.dir.path().canonicalize().unwrap().join("data/projects");
    let odd = root.join("a:b");
    std::fs::create_dir_all(odd.join(".devcontainer")).unwrap();
    let file = ".devcontainer/devcontainer.json";
    let text = std::fs::read_to_string(root.join("shop").join(file)).unwrap();
    let mut plan: Value = serde_json::from_str(&text).unwrap();
    let object = plan.as_object_mut().unwrap();
    object.remove("workspaceFolder");
    object.remove("workspaceMount");
    std::fs::write(odd.join(file), plan.to_string()).unwrap();
    let project = s.server.project(&odd);
    let since = Instant::now();
    // Asked once the engine is cleared, and only once: a request after a failure starts again.
    while project.start_for(PEER, &RUNNER).unwrap_err().message != "workspace-starting" {
        assert!(since.elapsed() < WAIT, "it was not taken");
        std::thread::sleep(Duration::from_millis(20));
    }
    let why = loop {
        if let State::Failed(why) = project.state() {
            break why;
        }
        assert!(since.elapsed() < WAIT, "{:?}", project.state());
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(why.contains("the project `a:b` must be"), "{why}");
    assert!(written(&s).is_empty());
}
