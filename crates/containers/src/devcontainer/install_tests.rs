use std::cell::RefCell;
use std::collections::VecDeque;

use serde_json::json;

use super::*;

const TOKEN: &str = "anon-pull-token-7f3c9e";
const REPO: &str = "devcontainers/features/node";

type Answers = VecDeque<Result<Reply, String>>;
type Headers = Vec<(String, String)>;

/// Answers by URL prefix, in order, and records each request.
#[derive(Default)]
struct Fake {
    answers: RefCell<Vec<(String, Answers)>>,
    seen: RefCell<Vec<(String, Headers)>>,
}

impl Fake {
    fn on(self, prefix: &str, answers: Vec<Result<Reply, String>>) -> Self {
        self.answers
            .borrow_mut()
            .push((prefix.to_owned(), answers.into()));
        self
    }
    fn auth_to(&self, prefix: &str) -> Vec<Option<String>> {
        let seen = self.seen.borrow();
        let hits = seen.iter().filter(|(u, _)| u.starts_with(prefix));
        hits.map(|(_, h)| {
            h.iter()
                .find(|(k, _)| k == "Authorization")
                .map(|(_, v)| v.clone())
        })
        .collect()
    }
}

impl Transport for Fake {
    fn get(&self, url: &str, headers: &[(String, String)], _: usize) -> Result<Reply, String> {
        self.seen
            .borrow_mut()
            .push((url.to_owned(), headers.to_vec()));
        let mut answers = self.answers.borrow_mut();
        let found = answers
            .iter_mut()
            .find(|(p, _)| url.starts_with(p.as_str()));
        let queue = &mut found.unwrap_or_else(|| panic!("unexpected {url}")).1;
        if queue.len() > 1 {
            queue.pop_front().unwrap()
        } else {
            queue[0].clone()
        }
    }
}

fn ok(body: &[u8]) -> Result<Reply, String> {
    Ok(Reply {
        status: 200,
        headers: Vec::new(),
        body: body.to_vec(),
    })
}

fn status(code: u16, headers: &[(&str, &str)]) -> Result<Reply, String> {
    let headers = headers
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    Ok(Reply {
        status: code,
        headers,
        body: Vec::new(),
    })
}

fn tar_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in entries {
        append_file(&mut out, name, 0o755, data).unwrap();
    }
    out.resize(out.len() + 1024, 0);
    out
}

fn layer() -> Vec<u8> {
    tar_of(&[
        (
            "./devcontainer-feature.json",
            br#"{"id": "node", "options": {"version": {"default": "lts"}}}"#,
        ),
        ("./install.sh", b"#!/bin/sh\necho node\n"),
    ])
}

fn manifest(layer: &[u8], size: usize) -> Vec<u8> {
    json!({"schemaVersion": 2, "layers": [{"mediaType": LAYER_MEDIA, "digest": sha256(layer), "size": size}]})
        .to_string()
        .into_bytes()
}

fn feature(manifest: &[u8]) -> Feature {
    Feature {
        reference: format!("ghcr.io/{REPO}:1@{}", sha256(manifest)),
        registry: "ghcr.io".into(),
        repository: REPO.into(),
        digest: sha256(manifest),
        options: BTreeMap::new(),
    }
}

fn manifests() -> String {
    format!("https://ghcr.io/v2/{REPO}/manifests/")
}

fn blobs() -> String {
    format!("https://ghcr.io/v2/{REPO}/blobs/")
}

fn challenge() -> Result<Reply, String> {
    status(
        401,
        &[(
            "WWW-Authenticate",
            r#"Bearer realm="https://ghcr.io/token",service="ghcr.io",scope="x""#,
        )],
    )
}

#[test]
fn token_stays_with_the_registry_and_digests_are_checked() {
    let (layer, n) = (layer(), layer().len());
    let m = manifest(&layer, n);
    let fake = Fake::default()
        .on(&manifests(), vec![challenge(), ok(&m)])
        .on(
            "https://ghcr.io/token?",
            vec![ok(json!({"token": TOKEN}).to_string().as_bytes())],
        )
        .on(
            &blobs(),
            vec![status(
                307,
                &[("Location", "https://pkg.example.net/b?sig=s")],
            )],
        )
        .on("https://pkg.example.net/", vec![ok(&layer)]);
    let mut log = Vec::new();
    let got = fetch(&fake, &feature(&m), &mut |l| log.push(l)).unwrap();
    assert_eq!(got.metadata["id"], "node");
    assert_eq!(
        fake.auth_to(&manifests()),
        [None, Some(format!("Bearer {TOKEN}"))]
    );
    assert_eq!(fake.auth_to(&blobs()), [Some(format!("Bearer {TOKEN}"))]);
    assert_eq!(
        fake.auth_to("https://pkg.example.net/"),
        [None],
        "never along a redirect"
    );
    assert_eq!(fake.auth_to("https://ghcr.io/token?"), [None]);
    let token_url = &fake.seen.borrow()[1].0;
    assert!(
        token_url.contains("scope=repository%3Adevcontainers%2Ffeatures%2Fnode%3Apull"),
        "{token_url}"
    );
    assert!(
        log.iter()
            .any(|l| l.contains("redirected to pkg.example.net")),
        "{log:?}"
    );
    assert!(log.iter().all(|l| !l.contains(TOKEN)), "{log:?}");
}

#[test]
fn the_token_appears_in_no_log_line_and_no_error() {
    let (layer, n) = (layer(), layer().len());
    let m = manifest(&layer, n);
    let leak = format!("connection reset after Authorization: Bearer {TOKEN}");
    for answer in [Err(leak), status(500, &[])] {
        let fake = Fake::default()
            .on(&manifests(), vec![challenge(), ok(&m)])
            .on(
                "https://ghcr.io/token?",
                vec![ok(json!({"access_token": TOKEN}).to_string().as_bytes())],
            )
            .on(&blobs(), vec![answer]);
        let mut log = Vec::new();
        let err = fetch(&fake, &feature(&m), &mut |l| log.push(l)).unwrap_err();
        assert!(!err.contains(TOKEN), "{err}");
        assert!(log.iter().all(|l| !l.contains(TOKEN)), "{log:?}");
        assert!(
            log.iter()
                .any(|l| l.contains("anonymous pull token from ghcr.io")),
            "{log:?}"
        );
    }
}

#[test]
fn refusals_before_anything_is_unpacked() {
    let (layer, n) = (layer(), layer().len());
    let m = manifest(&layer, n);
    let run = |m: &[u8], f: &Feature, blob: Vec<Result<Reply, String>>| {
        let fake = Fake::default()
            .on(&manifests(), vec![ok(m)])
            .on(&blobs(), blob);
        fetch(&fake, f, &mut |_| {}).unwrap_err()
    };
    let other = manifest(b"x", 1);
    assert!(run(&other, &feature(&m), vec![ok(&layer)]).contains("manifest does not match"));
    let mut tampered = layer.clone();
    tampered[600] ^= 1;
    assert!(run(&m, &feature(&m), vec![ok(&tampered)]).contains("layer does not match"));
    let huge = manifest(&layer, LAYER_LIMIT + 1);
    assert!(run(&huge, &feature(&huge), vec![]).contains("larger than"));
    let http = vec![status(302, &[("Location", "http://pkg.example.net/b")])];
    assert!(run(&m, &feature(&m), http).contains("not https"));
    let looping = vec![status(302, &[("Location", "/v2/x")])];
    let fake = Fake::default()
        .on(&manifests(), vec![ok(&m)])
        .on(&blobs(), looping.clone())
        .on("https://ghcr.io/v2/x", looping);
    assert!(
        fetch(&fake, &feature(&m), &mut |_| {})
            .unwrap_err()
            .contains("more than 3 redirects")
    );
    let two =
        json!({"layers": [{"mediaType": LAYER_MEDIA}, {"mediaType": LAYER_MEDIA}]}).to_string();
    assert!(run(two.as_bytes(), &feature(two.as_bytes()), vec![]).contains("exactly one layer"));
    for (bad, why) in [
        (vec![0x1f, 0x8b, 8, 0], "compressed"),
        (
            tar_of(&[
                ("../install.sh", b"x"),
                ("devcontainer-feature.json", b"{}"),
            ]),
            "unsafe path",
        ),
        (
            tar_of(&[("devcontainer-feature.json", b"{}")]),
            "no install.sh",
        ),
        (
            tar_of(&[("install.sh", b"x")]),
            "no devcontainer-feature.json",
        ),
    ] {
        let m = manifest(&bad, bad.len());
        assert!(run(&m, &feature(&m), vec![ok(&bad)]).contains(why), "{why}");
    }
}

fn fetched(repo: &str, metadata: Value, options: &[(&str, &str)]) -> Fetched {
    Fetched {
        feature: Feature {
            reference: format!(
                "ghcr.io/devcontainers/features/{repo}:1@sha256:{}",
                "0".repeat(64)
            ),
            registry: "ghcr.io".into(),
            repository: format!("devcontainers/features/{repo}"),
            digest: String::new(),
            options: options
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        },
        layer: tar_of(&[("install.sh", b"true")]),
        metadata,
    }
}

fn dockerfile(tar: &[u8]) -> String {
    let mut at = 0;
    while at + 512 <= tar.len() {
        let size = usize::from_str_radix(std::str::from_utf8(&tar[at + 124..at + 135]).unwrap(), 8)
            .unwrap();
        if tar[at..].starts_with(b"Dockerfile\0") {
            return String::from_utf8(tar[at + 512..at + 512 + size].to_vec()).unwrap();
        }
        at += 512 + size.div_ceil(512) * 512;
    }
    panic!("no Dockerfile")
}

#[test]
fn order_environment_and_the_dockerfile() {
    let node = fetched(
        "node",
        json!({"installsAfter": ["ghcr.io/devcontainers/features/common-utils"],
               "options": {"version": {"default": "lts"}, "install-tools": {"default": true}},
               "containerEnv": {"NVM_DIR": "/usr/local/share/nvm", "PATH": "${NVM_DIR}/bin:${PATH}"}}),
        &[("version", "it's 20")],
    );
    let utils = fetched("common-utils", json!({}), &[]);
    let list = vec![node.clone(), utils.clone()];
    assert_eq!(order(&list).unwrap(), [1, 0]);

    let env = env_file(&node, "dev", "root");
    assert_eq!(
        env,
        "INSTALL_TOOLS='true'\nVERSION='it'\\''s 20'\n_CONTAINER_USER='root'\n_REMOTE_USER='dev'\n"
    );

    let tar = feature_context("alpine:3", "", &list, "dev", "root").unwrap();
    let d = dockerfile(&tar);
    assert!(
        d.starts_with(
            "FROM alpine:3\nUSER root\nADD features/1.tar /tmp/ferris-idea-features/1/\n"
        ),
        "{d}"
    );
    assert!(d.contains("ENV PATH=\"${NVM_DIR}/bin:${PATH}\"\n"), "{d}");
    assert!(d.find("features/1.tar").unwrap() < d.find("features/0.tar").unwrap());
    assert!(
        d.ends_with("RUN rm -rf /tmp/ferris-idea-features\nUSER root\n"),
        "{d}"
    );
    assert!(!d.contains("it's"), "options stay in the environment files");

    let missing = fetched(
        "go",
        json!({"dependsOn": {"ghcr.io/other/thing:1": {}}}),
        &[],
    );
    assert!(order(&[missing]).unwrap_err().contains("does not name"));
    let a = fetched(
        "a",
        json!({"dependsOn": {"ghcr.io/devcontainers/features/b": {}}}),
        &[],
    );
    let b = fetched(
        "b",
        json!({"installsAfter": ["ghcr.io/devcontainers/features/a"]}),
        &[],
    );
    assert!(order(&[a, b]).unwrap_err().contains("circle"));
    for m in [
        json!({"privileged": true}),
        json!({"capAdd": ["SYS_ADMIN"]}),
        json!({"mounts": [{"source": "/"}]}),
    ] {
        assert!(feature_context("alpine:3", "", &[fetched("x", m, &[])], "root", "root").is_err());
    }
    let bad_env = fetched("y", json!({"containerEnv": {"A B": "1"}}), &[]);
    assert!(feature_context("alpine:3", "", &[bad_env], "root", "root").is_err());
}
