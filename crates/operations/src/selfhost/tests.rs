use super::*;

const MINIMAL: &str = r#"
[server]
tls_cert = "/etc/ferris/cert.pem"
tls_key = "/etc/ferris/key.pem"
data_dir = "/var/lib/ferris"

[organisation]
id = "acme"
"#;

fn keys(problems: &[Problem]) -> Vec<&str> {
    problems.iter().map(|p| p.key.as_str()).collect()
}

/// SPEC-0386 AK-1: the defaults of a minimal file are the secure ones.
#[test]
fn a_minimal_file_gets_the_secure_defaults() {
    let c = parse(MINIMAL).expect("minimal file");
    assert_eq!(c.listen, DEFAULT_LISTEN);
    assert!(!c.allow_network && c.origin.is_none());
    assert_eq!(c.isolation, Isolation::Gvisor);
    assert!(c.egress_allow.is_empty());
    assert_eq!((c.idle_minutes, c.max_hours), (30, 12));
    assert_eq!(c.organisation.ai, AiMode::Off);
    assert_eq!(c.organisation.public_urls, PublicUrls::Off);
    assert!(c.organisation.budgets.is_unlimited());
    assert_eq!(
        c.owner_secret_file(),
        Path::new("/var/lib/ferris/secrets/owner-secret")
    );
    let summary = c.summary();
    assert!(
        summary.contains(&"server.listen = 127.0.0.1:7443 (default)".to_string()),
        "{summary:?}"
    );
    assert!(
        summary.contains(&"organisation.ai = off (default)".to_string()),
        "{summary:?}"
    );
    assert!(
        summary.iter().all(|l| !l.ends_with("(loosened)")),
        "{summary:?}"
    );
}

/// SPEC-0386 AK-1: every problem is reported at once, with its key.
#[test]
fn every_problem_is_reported_at_once() {
    let text = r#"
telemetry = true
[server]
listen = "0.0.0.0:443"
tls_cert = "cert.pem"
data_dir = "/srv/ferris"
colour = "blue"
[workspaces]
idle_minutes = 600
[organisation]
id = "Acme"
"#;
    let problems = parse(text).expect_err("problems");
    let found = keys(&problems);
    for k in [
        "telemetry",
        "server.listen",
        "server.tls_cert",
        "server.tls_key",
        "server.colour",
        "workspaces.idle_minutes",
        "organisation.id",
    ] {
        assert!(found.contains(&k), "{k} missing in {problems:?}");
    }
    let network = parse(&MINIMAL.replace(
        "[server]",
        "[server]\nallow_network = true\nlisten = \"0.0.0.0:443\"",
    ));
    assert_eq!(
        keys(&network.expect_err("origin needed")),
        ["server.origin"]
    );
    let http = MINIMAL.replace(
        "[server]",
        "[server]\nallow_network = true\norigin = \"http://ide.example\"",
    );
    assert_eq!(
        keys(&parse(&http).expect_err("https only")),
        ["server.origin"]
    );
    let ok = MINIMAL.replace("[server]", "[server]\nallow_network = true\nlisten = \"0.0.0.0:443\"\norigin = \"https://ide.example\"");
    let c = parse(&ok).expect("network with origin");
    assert!(
        c.summary()
            .contains(&"server.allow_network = true (loosened)".to_string())
    );
}

/// SPEC-0386 AK-3: credentials never stand in the file and are never echoed.
#[test]
fn credentials_are_refused_by_key_and_never_echoed() {
    let text = MINIMAL.replace("id = \"acme\"", "id = \"acme\"\nai = \"capped\"\nai_key = \"sk-ant-secret123\"\nai_cap_per_month = 10\nai_cap_per_person = 5\nai_providers = [\"anthropic\"]");
    let problems = parse(&text).expect_err("credential");
    assert!(
        keys(&problems).contains(&"organisation.ai_key"),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .all(|p| !p.to_string().contains("secret123")),
        "{problems:?}"
    );
    let broken = "[server]\ntls_key = sk-unquoted-secret\n";
    let problems = parse(broken).expect_err("not TOML");
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].message.starts_with("not valid TOML at line 2"),
        "{problems:?}"
    );
    assert!(!problems[0].to_string().contains("secret"), "{problems:?}");

    let capped = text.replace("sk-ant-secret123", "vault:ai/anthropic");
    let c = parse(&capped).expect("capped with a reference");
    assert!(c.summary().iter().any(|l| {
        l.starts_with("organisation.ai = capped with vault:ai/anthropic")
            && l.ends_with("(loosened)")
    }));
    let own = MINIMAL.replace(
        "id = \"acme\"",
        "id = \"acme\"\nai = \"own_key\"\nai_key = \"vault:x\"\nai_providers = [\"anthropic\"]",
    );
    assert_eq!(
        keys(&parse(&own).expect_err("no key with own_key")),
        ["organisation.ai_key"]
    );
    let no_providers = MINIMAL.replace("id = \"acme\"", "id = \"acme\"\nai = \"own_key\"");
    assert_eq!(
        keys(&parse(&no_providers).expect_err("providers")),
        ["organisation.ai_providers"]
    );
}

/// SPEC-0386 AK-3: outgoing destinations that workspaces must never reach are refused.
#[test]
fn egress_refuses_wildcards_loopback_and_metadata() {
    assert_eq!(
        parse_egress("github.com:443"),
        Ok(Egress {
            host: "github.com".into(),
            port: 443
        })
    );
    assert!(parse_egress("[2001:db8::1]:22").is_ok());
    for bad in [
        "*",
        "*.example.com:443",
        "github.com:0",
        "github.com",
        "127.0.0.1:80",
        "localhost:80",
        "[::1]:80",
        "0.0.0.0:80",
        "169.254.169.254:80",
        "169.254.1.1:80",
        "100.100.100.200:80",
        "[fd00:ec2::254]:80",
        "[fe80::1]:80",
        "metadata.google.internal:80",
        "GitHub.com:443",
    ] {
        assert!(parse_egress(bad).is_err(), "{bad}");
    }
    let text = format!(
        "{MINIMAL}\n[workspaces]\nisolation = \"container\"\negress_allow = [\"crates.io:443\", \"169.254.169.254:80\"]\n"
    );
    let problems = parse(&text).expect_err("metadata");
    assert_eq!(keys(&problems), ["workspaces.egress_allow[1]"]);
    assert!(!problems[0].to_string().contains("169.254"), "{problems:?}");
    let c = parse(&text.replace(", \"169.254.169.254:80\"", "")).expect("valid");
    let summary = c.summary();
    assert!(
        summary.contains(&"workspaces.isolation = container (loosened)".to_string()),
        "{summary:?}"
    );
    assert!(
        summary.contains(&"workspaces.egress_allow = crates.io:443 (loosened)".to_string()),
        "{summary:?}"
    );
}

/// SPEC-0386 AK-2: the file, the TLS key and the data folder must be the user's own.
#[cfg(unix)]
#[test]
fn files_and_the_data_folder_must_be_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let key = dir.path().join("key.pem");
    std::fs::write(&key, "key").expect("write");
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    let data = dir.path().join("data");
    let config = dir.path().join("ferris.toml");
    let text = MINIMAL
        .replace("/etc/ferris/key.pem", &key.display().to_string())
        .replace("/var/lib/ferris", &data.display().to_string());
    std::fs::write(&config, &text).expect("write");
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o640)).expect("chmod");

    let problems = load(&config).expect_err("group-readable file");
    assert_eq!(keys(&problems), ["file"]);
    assert!(problems[0].message.contains("0640"), "{problems:?}");
    std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    let problems = load(&config).expect_err("readable key");
    assert_eq!(keys(&problems), ["server.tls_key"]);
    assert!(problems[0].message.contains("0644"), "{problems:?}");
    assert!(
        !data.exists(),
        "no folder is created while a problem stands"
    );

    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    load(&config).expect("valid");
    let mode = std::fs::metadata(&data)
        .expect("created")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o700);
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let problems = load(&config).expect_err("open folder");
    assert_eq!(keys(&problems), ["server.data_dir"]);
    assert!(problems[0].message.contains("0755"), "{problems:?}");
}
