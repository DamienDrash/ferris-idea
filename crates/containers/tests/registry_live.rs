//! SPEC-0371 AK-13: a pinned feature from ghcr.io through the real path, HTTPS with the system TLS,
//! the anonymous pull token, the redirect to the blob host and both digests. Ignored by default so
//! no check depends on the network; run on demand with
//! `cargo test -p ferris-idea-containers --test registry_live -- --ignored`. The start also needs
//! `FERRIS_IDEA_TEST_DOCKER` (see `live.rs`).
#![cfg(unix)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use ferris_idea_containers::DockerHost;
use ferris_idea_containers::devcontainer::Feature;
use ferris_idea_containers::devcontainer::install::{Https, Reply, Transport, fetch};

/// `ghcr.io/devcontainers/features/common-utils:2` as published (version 2.7.2), pinned.
const DIGEST: &str = "sha256:08e5a6ad4b672301c2010944217aeea4f428a87f4349d9bbf8bc97211238674b";
const REPOSITORY: &str = "devcontainers/features/common-utils";

fn feature(digest: &str) -> Feature {
    Feature {
        reference: format!("ghcr.io/{REPOSITORY}:2@{digest}"),
        registry: "ghcr.io".into(),
        repository: REPOSITORY.into(),
        digest: digest.into(),
        options: BTreeMap::new(),
    }
}

/// The real transport, remembering which host got an `Authorization` header and its value (in
/// memory, only to prove it never leaks).
#[derive(Default)]
struct Watched {
    sent: RefCell<Vec<(String, String)>>,
}

impl Transport for Watched {
    fn get(&self, url: &str, headers: &[(String, String)], limit: usize) -> Result<Reply, String> {
        for (k, v) in headers {
            if k.eq_ignore_ascii_case("authorization") {
                let host = url.trim_start_matches("https://").split('/').next();
                let host = host.unwrap_or_default().to_owned();
                self.sent.borrow_mut().push((host, v.clone()));
            }
        }
        Https.get(url, headers, limit)
    }
}

fn no_token_in(watched: &Watched, texts: &[String]) {
    let sent = watched.sent.borrow();
    assert!(!sent.is_empty(), "ghcr.io asks for an anonymous token");
    for (host, value) in sent.iter() {
        assert_eq!(host, "ghcr.io", "the token goes to the registry only");
        let token = value.trim_start_matches("Bearer ");
        assert!(texts.iter().all(|t| !t.contains(token)), "the token leaked");
    }
}

#[test]
#[ignore = "network: fetches from ghcr.io"]
fn a_pinned_feature_from_ghcr() {
    let watched = Watched::default();
    let mut log = Vec::new();
    let got = fetch(&watched, &feature(DIGEST), &mut |l| log.push(l)).unwrap();
    eprintln!("{log:#?}");
    assert_eq!(got.metadata["id"], "common-utils");
    assert_eq!(got.metadata["version"], "2.7.2");
    assert!(
        log.iter()
            .any(|l| l.contains("anonymous pull token from ghcr.io")),
        "{log:?}"
    );
    assert!(log.iter().any(|l| l.contains("redirected to")), "{log:?}");
    assert!(
        log.iter().any(|l| l.contains("match their digests")),
        "{log:?}"
    );
    no_token_in(&watched, &log);

    // Another manifest's digest under this path: the registry or the digest check refuses it.
    let other = "sha256:bd7ab48a832228f633239277552c30b353867fef2e5b037e064b4e64f0b843f2";
    let watched = Watched::default();
    let mut log = Vec::new();
    let err = fetch(&watched, &feature(other), &mut |l| log.push(l)).unwrap_err();
    eprintln!("refused: {err}");
    log.push(err);
    no_token_in(&watched, &log);
}

#[test]
#[ignore = "network: fetches from ghcr.io and needs FERRIS_IDEA_TEST_DOCKER"]
fn a_workspace_with_a_feature_from_ghcr() {
    use ferris_idea_containers::devcontainer::private::Network;
    use ferris_idea_containers::devcontainer::up::{Isolation, down, up};
    let Some(host) = ferris_idea_core::product_var("FERRIS_IDEA_TEST_DOCKER")
        .ok()
        .and_then(|a| DockerHost::parse(&a, Vec::new()))
    else {
        panic!("FERRIS_IDEA_TEST_DOCKER is needed for this test");
    };
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let project = home
        .join(".cache")
        .join(format!("ferris-idea-live-feature-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join(".devcontainer")).unwrap();
    let file = project.join(".devcontainer/devcontainer.json");
    let text = serde_json::json!({
        "image": "alpine:3.20",
        "features": {format!("ghcr.io/{REPOSITORY}:2@{DIGEST}"): {
            "installZsh": false, "installOhMyZsh": false, "installOhMyZshConfig": false,
            "upgradePackages": false, "username": "none"}},
        "postCreateCommand": "bash --version | head -n 1"
    });
    std::fs::write(&file, text.to_string()).unwrap();
    let plan = ferris_idea_containers::devcontainer::plan(&project, &file)
        .unwrap()
        .with_registries(&["ghcr.io/devcontainers/features".to_owned()]);
    let started = up(&host, &plan, Isolation::Prefer, &Network::Open).unwrap();
    eprintln!("{:#?}", started.features);
    assert_eq!(started.features.last().unwrap(), "1 feature(s) installed");
    // alpine has no bash; common-utils installs it.
    assert!(
        started.steps[0].output.contains("GNU bash"),
        "{:?}",
        started.steps
    );
    assert!(down(&host, &plan).unwrap());
    let _ = std::fs::remove_dir_all(&project);
}
