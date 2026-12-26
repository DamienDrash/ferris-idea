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

/// SPEC-0385 behaviour 40 v2: `identity.allow_key_file` is off unless set, and set it is marked
/// as a loosening; another key of the section is a problem.
#[test]
fn the_key_file_of_identity_is_a_named_loosening() {
    assert!(!parse(MINIMAL).expect("minimal").allow_key_file);
    let c = parse(&format!("{MINIMAL}\n[identity]\nallow_key_file = true\n")).expect("file");
    assert!(c.allow_key_file);
    assert!(
        c.summary()
            .contains(&"identity.allow_key_file = true (loosened)".to_string()),
        "{:?}",
        c.summary()
    );
    let e = parse(&format!("{MINIMAL}\n[identity]\nkey_file = true\n")).expect_err("unknown");
    assert_eq!(keys(&e), ["identity.key_file"]);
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

/// SPEC-0386 AK-16: another spelling of a refused address is refused with the message of the
/// address itself.
#[test]
fn egress_refuses_other_spellings_of_refused_addresses() {
    let local = "loopback, link-local and unspecified addresses are not allowed";
    let metadata = "the cloud metadata address is never allowed";
    let number = "a host name cannot end in a number; write an address as a.b.c.d or [v6]";
    let wrong: Vec<String> = [
        // IPv4-mapped.
        ("[::ffff:127.0.0.1]:80", local),
        ("[::ffff:7f00:1]:80", local),
        ("[::ffff:0.0.0.0]:80", local),
        ("[::ffff:169.254.1.1]:80", local),
        ("[::ffff:169.254.169.254]:80", metadata),
        ("[::ffff:100.100.100.200]:80", metadata),
        // IPv4-compatible.
        ("[::127.0.0.1]:80", local),
        ("[::169.254.169.254]:80", metadata),
        // NAT64: the well-known prefix holds the IPv4 address, the local-use one hides it.
        ("[64:ff9b::127.0.0.1]:80", local),
        ("[64:ff9b::a9fe:a9fe]:80", metadata),
        (
            "[64:ff9b:1::a9fe:a9fe]:80",
            "a local-use NAT64 address (64:ff9b:1::/48) hides which address it reaches",
        ),
        // 6to4 holds the IPv4 address after its prefix, Teredo hides it.
        ("[2002:7f00:1::]:80", local),
        ("[2002:a9fe:a9fe::1]:80", metadata),
        (
            "[2001:0:4136:e378:8000:63bf:3fff:fdd2]:80",
            "a Teredo address (2001::/32) hides which address it reaches",
        ),
        // Numbers the resolver reads as an address: short, decimal, hexadecimal, octal.
        ("127.1:80", number),
        ("2130706433:80", number),
        ("0x7f.1:80", number),
        ("0x7f000001:80", number),
        ("127.0.0x1:80", number),
        ("0177.0.0.1:80", number),
        ("0:80", number),
    ]
    .into_iter()
    .filter_map(|(entry, message)| {
        let got = parse_egress(entry);
        (got != Err(message)).then(|| format!("{entry}: {got:?}"))
    })
    .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// SPEC-0386 AK-16: ordinary addresses and names stay allowed, an address in its canonical
/// form, so that the gateway compares one spelling.
#[test]
fn egress_keeps_ordinary_hosts_and_stores_the_canonical_address() {
    for (entry, host) in [
        ("[2001:db8::1]:443", "2001:db8::1"),
        ("[2001:DB8:0:0::1]:443", "2001:db8::1"),
        ("[::ffff:192.0.2.7]:443", "192.0.2.7"),
        ("[64:ff9b::192.0.2.7]:443", "64:ff9b::c000:207"),
        // A 6to4 address with an ordinary address inside stays allowed, as it was written.
        ("[2002:c000:207::1]:443", "2002:c000:207::1"),
        ("[2001:4860:4860::8888]:443", "2001:4860:4860::8888"),
        ("192.0.2.7:443", "192.0.2.7"),
        ("1password.com:443", "1password.com"),
        ("s3.eu-1.example.com:443", "s3.eu-1.example.com"),
        ("0x7f.example.com:443", "0x7f.example.com"),
        ("node1:443", "node1"),
    ] {
        assert_eq!(
            parse_egress(entry).map(|e| e.host),
            Ok(host.to_owned()),
            "{entry}"
        );
    }
    // The start summary tells the operator the stored form.
    let summary = parse(&format!(
        "{MINIMAL}\n[workspaces]\negress_allow = [\"[::ffff:192.0.2.7]:443\"]\n"
    ))
    .expect("valid")
    .summary();
    assert!(
        summary.contains(&"workspaces.egress_allow = 192.0.2.7:443 (loosened)".to_string()),
        "{summary:?}"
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

/// SPEC-0385 behaviours 1, 4 and 28: no provider by default; one is https only, its secret a
/// reference, its rules read, an unknown key and a value that is a secret refused.
#[test]
fn identity_providers_are_off_strict_and_never_hold_a_secret() {
    let c = parse(MINIMAL).unwrap();
    assert!(c.providers.is_empty());
    let none = "identity.provider = none: nobody signs in through a provider (default)";
    assert!(c.summary().contains(&none.to_string()), "{:?}", c.summary());

    let provider = |body: &str| parse(&format!("{MINIMAL}\n[identity.provider.corp]\n{body}"));
    let base = "issuer = \"https://id.example/realms/a\"\nclient_id = \"ide\"\n";
    let c = provider(base).unwrap();
    assert!(!c.providers[0].allow_classic_tls && c.providers[0].client_secret.is_none());
    assert!(c.summary().iter().any(|l| l.contains("admits nobody")));
    let c = provider(&format!(
        "{base}client_secret = \"file:/etc/ferris/oidc\"\nallow_classic_tls = true\n\
         subjects = [\"42\"]\nemail_domains = [\"example.org\"]\nemail_tenant = \"tid=t1\"\n\
         claims = [\"groups=ide\"]"
    ))
    .unwrap();
    let p = &c.providers[0];
    assert_eq!(
        p.client_secret,
        Some(SecretRef::File("/etc/ferris/oidc".into()))
    );
    assert_eq!(
        p.admits,
        [
            Admits::Subjects(vec!["42".into()]),
            Admits::EmailDomains {
                domains: vec!["example.org".into()],
                tenant: Some(("tid".into(), "t1".into())),
            },
            Admits::Claim {
                name: "groups".into(),
                value: "ide".into(),
            },
        ]
    );
    let loosened = "identity.provider.corp.allow_classic_tls = true (loosened)";
    assert!(c.summary().contains(&loosened.to_string()));

    for (body, key) in [
        ("client_id = \"ide\"".to_owned(), "issuer"),
        (base.replace("https", "http"), "issuer"),
        (base.replace("id.example", "u@id.example"), "issuer"),
        (base.replace("realms/a", "a?x=1"), "issuer"),
        (base.replace("\"ide\"", "\"\""), "client_id"),
        (
            format!("{base}client_secret = \"hunter2\""),
            "client_secret",
        ),
        (format!("{base}scope = \"x\""), "scope"),
        (format!("{base}subjects = []"), "subjects"),
        (
            format!("{base}email_domains = [\"*.org\"]"),
            "email_domains",
        ),
        (format!("{base}email_tenant = \"tid=1\""), "email_tenant"),
        (format!("{base}claims = [\"groups\"]"), "claims[0]"),
    ] {
        let problems = provider(&body).expect_err(&body);
        let key = format!("identity.provider.corp.{key}");
        assert_eq!(keys(&problems), [key.as_str()], "{body}");
        assert!(!problems[0].to_string().contains("hunter2"));
    }
    let twice = format!("{base}[identity.provider.other]\n{base}");
    let problems = provider(&twice).expect_err("one issuer, two providers");
    assert_eq!(keys(&problems), ["identity.provider.other.issuer"]);
}

/// SPEC-0385 behaviour 7: a secret is read from an owner-only file for each use; a file others can
/// read, an empty or a longer one and a vault entry are refused without showing content.
#[cfg(unix)]
#[test]
fn a_secret_is_read_only_from_an_owner_only_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("oidc");
    let write = |text: &str, mode: u32| {
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        SecretRef::File(path.clone()).read()
    };
    assert_eq!(write("s3cret\n", 0o600).unwrap(), "s3cret");
    for (text, mode) in [("s3cret\n", 0o640), ("\n", 0o600), ("s3cret\nmore", 0o600)] {
        let e = write(text, mode).unwrap_err();
        assert!(e.starts_with("file:/") && !e.contains("s3cret"), "{e}");
    }
    let e = SecretRef::Vault("oidc/corp".into()).read().unwrap_err();
    assert!(e.contains("vault:oidc/corp") && e.contains("file:"), "{e}");
}

/// SPEC-0386 AK-17: the gateway's image is pinned by digest and named in the summary as unused.
#[test]
fn the_gateway_image_is_pinned_by_digest() {
    let digest = "a".repeat(64);
    for good in [
        "ghcr.io/acme/ide",
        "localhost:5000/ide",
        "ghcr.io/acme/ide:1.2",
    ] {
        let r = format!("{good}@sha256:{digest}");
        assert_eq!(parse_gateway_image(&r), Ok(r.clone()));
    }
    for bad in [
        "ghcr.io/acme/ide:latest".to_string(),
        format!("acme/ide@sha256:{digest}"),
        format!("ghcr.io@sha256:{digest}"),
        format!("ghcr.io/../ide@sha256:{digest}"),
        format!("ghcr.io/acme/ide@sha256:{}", "A".repeat(64)),
        format!("ghcr.io/acme/ide@sha256:{}", "a".repeat(63)),
        format!("ghcr.io/ac me/ide@sha256:{digest}"),
    ] {
        assert!(parse_gateway_image(&bad).is_err(), "{bad}");
    }
    let none = parse(MINIMAL).unwrap();
    assert_eq!(none.gateway_image, None);
    let line = |c: &SelfHostConfig| {
        let s = c.summary();
        s.into_iter().find(|l| l.contains("gateway_image")).unwrap()
    };
    assert!(line(&none).contains("no workspace is started (default)"));
    let set =
        format!("{MINIMAL}\n[workspaces]\ngateway_image = \"ghcr.io/acme/ide@sha256:{digest}\"\n");
    let set = parse(&set).unwrap();
    assert!(line(&set).contains("not used:"), "{}", line(&set));
    let moved = format!("{MINIMAL}\n[workspaces]\ngateway_image = \"ghcr.io/acme/ide:1\"\n");
    assert!(
        parse(&moved)
            .unwrap_err()
            .iter()
            .any(|p| p.to_string().contains("gateway_image"))
    );
}

/// SPEC-0387 behaviour 41: the builder's image is pinned like the gateway's; without one the summary
/// says what is not started.
#[test]
fn the_builder_image_is_pinned_by_digest() {
    let none = parse(MINIMAL).unwrap();
    assert_eq!(none.builder_image, None);
    let line = summary_line(&none, "workspaces.builder_image");
    assert!(line.ends_with("is not started (default)"), "{line}");
    let image = format!("ghcr.io/acme/kaniko@sha256:{}", "a".repeat(64));
    let set = parse(&with(&format!("builder_image = \"{image}\""), "")).unwrap();
    assert_eq!(set.builder_image.as_deref(), Some(image.as_str()));
    let e = parse(&with("builder_image = \"ghcr.io/acme/kaniko:1\"", "")).unwrap_err();
    assert_eq!(keys(&e), ["workspaces.builder_image"]);
}

/// SPEC-0387 behaviour 41: previews are off, or have a domain, a certificate and a key of their own.
#[test]
fn previews_are_off_or_whole() {
    let none = parse(MINIMAL).unwrap();
    assert_eq!(none.previews, None);
    let line = summary_line(&none, "previews.domain");
    assert_eq!(
        line,
        "previews.domain = none: no port of a workspace is reachable (default)"
    );
    let file = |section: &str| {
        let origin = "origin = \"https://ide.example.org\"\n[organisation]";
        let server = MINIMAL.replacen("[organisation]", origin, 1);
        parse(&format!("{server}\n[previews]\n{section}"))
    };
    let whole = "domain = \"preview.example.net\"\ntls_cert = \"/p/c\"\ntls_key = \"/p/k\"\n";
    let set = file(whole).unwrap();
    let p = set.previews.as_ref().unwrap();
    assert_eq!(
        (p.domain.as_str(), &p.tls_key),
        ("preview.example.net", &PathBuf::from("/p/k"))
    );
    assert!(summary_line(&set, "previews.domain").ends_with("(set)"));
    for (section, key) in [
        (whole.replace("domain", "# "), "previews.domain"),
        (whole.replace("tls_cert", "# "), "previews.tls_cert"),
        (whole.replace("tls_key", "# "), "previews.tls_key"),
        (whole.replace("/p/k", "k"), "previews.tls_key"),
        (
            whole.replace(".net", ".net\\nserver.listen"),
            "previews.domain",
        ),
        (format!("{whole}public = true\n"), "previews.public"),
    ] {
        assert_eq!(keys(&file(&section).unwrap_err()), [key], "{section}");
    }
    let e = parse(&format!("{MINIMAL}\n[previews]\n{whole}")).unwrap_err();
    assert_eq!(keys(&e), ["previews.domain"], "without server.origin");
}

/// SPEC-0387 AK-21 (behaviour 24): each audience by the file its token gets, and nothing half right.
#[test]
fn oidc_audiences_name_a_file_each_and_need_an_origin() {
    let none = parse(MINIMAL).unwrap();
    assert!(none.oidc_audiences.is_empty());
    let line = summary_line(&none, "workspaces.oidc_audiences");
    assert!(line.contains("no workspace gets an OIDC token"), "{line}");
    let file = |entries: &str| {
        let origin = "origin = \"https://ide.example.org\"\n[organisation]";
        let server = MINIMAL.replacen("[organisation]", origin, 1);
        parse(&format!(
            "{server}\n[workspaces.oidc_audiences]\n{entries}\n"
        ))
    };
    let gcp =
        "//iam.googleapis.com/projects/1/locations/global/workloadIdentityPools/p/providers/f";
    let set = file(&format!("gcp = \"{gcp}\"\naws = \"sts.amazonaws.com\"")).unwrap();
    let all = set.oidc_audiences.iter();
    let all: Vec<_> = all
        .map(|a| (a.file.as_str(), a.audience.as_str()))
        .collect();
    assert_eq!(all, [("aws", "sts.amazonaws.com"), ("gcp", gcp)]);
    let line = summary_line(&set, "workspaces.oidc_audiences");
    assert!(
        line.contains("aws for sts.amazonaws.com, gcp for //iam"),
        "{line}"
    );
    assert!(line.ends_with("(set)"), "{line}");

    let key = "workspaces.oidc_audiences";
    let many: String = (0..9).map(|i| format!("a{i} = \"x\"\n")).collect();
    let long = format!("aws = \"{}\"", "x".repeat(256));
    let at = format!("{key}.aws");
    for (entries, says) in [
        ("\"../aws\" = \"x\"", key),
        ("\"..\" = \"x\"", key),
        ("\"\" = \"x\"", key),
        (many.as_str(), key),
        ("aws = \"\"", &at),
        ("aws = \"a b\"", &at),
        ("aws = \"a\\nb\"", &at),
        ("aws = 1", &at),
        (&long, &at),
    ] {
        assert_eq!(keys(&file(entries).unwrap_err()), [says], "{entries}");
    }
    let e = parse(&format!(
        "{MINIMAL}\n[workspaces.oidc_audiences]\naws = \"x\"\n"
    ));
    assert_eq!(keys(&e.unwrap_err()), [key], "without server.origin");
    let e = parse(&with("oidc_audiences = \"x\"", "")).unwrap_err();
    assert_eq!(keys(&e), [key], "no section");
}

/// The minimal file with lines added to `[workspaces]` and `[organisation]`.
fn with(workspaces: &str, organisation: &str) -> String {
    format!("{MINIMAL}{organisation}\n[workspaces]\n{workspaces}\n")
}

fn summary_line(c: &SelfHostConfig, key: &str) -> String {
    let start = format!("{key} = ");
    let mut lines = c.summary().into_iter().filter(|l| l.starts_with(&start));
    let line = lines.next().unwrap_or_else(|| panic!("no line for {key}"));
    assert!(lines.next().is_none(), "two lines for {key}");
    line
}

/// SPEC-0386 AK-18: the defaults of behaviours 49 and 50, each said to be unused.
#[cfg(unix)]
#[test]
fn workspaces_have_secure_defaults_that_say_nobody_starts_one() {
    let c = parse(MINIMAL).unwrap();
    let own = format!("/run/user/{}/docker.sock", nix::unistd::geteuid());
    assert_eq!(c.engine, Path::new(&own));
    assert_eq!((c.vcpus, c.memory_mib, c.max_running), (2, 4096, 4));
    assert_eq!(
        (c.default_image.as_deref(), c.max_role),
        (None, Role::Viewer)
    );
    let unused = ", not used: organisation.max_role lets nobody start a workspace (default)";
    for (key, value) in [
        ("workspaces.engine", own.as_str()),
        ("workspaces.vcpus", "2"),
        ("workspaces.memory_mib", "4096"),
        ("workspaces.max_running", "4"),
    ] {
        assert_eq!(summary_line(&c, key), format!("{key} = {value}{unused}"));
    }
    let role = summary_line(&c, "organisation.max_role");
    assert_eq!(role, "organisation.max_role = viewer (default)");
    assert!(summary_line(&c, "workspaces.default_image").contains("is not started (default)"));
}

/// SPEC-0386 AK-18: each limit holds at its ends, and one beyond is a problem.
#[test]
fn workspace_sizes_are_limited() {
    for (key, min, max) in [
        ("vcpus", 1, 64),
        ("memory_mib", 512, 1_048_576),
        ("max_running", 1, 16),
    ] {
        for good in [min, max] {
            let c = parse(&with(&format!("{key} = {good}"), "")).unwrap();
            let line = summary_line(&c, &format!("workspaces.{key}"));
            assert!(line.contains(&format!("= {good}, not used:")) && line.ends_with("(set)"));
        }
        for bad in [
            (min - 1).to_string(),
            (max + 1).to_string(),
            "-1".into(),
            "\"2\"".into(),
        ] {
            let e = parse(&with(&format!("{key} = {bad}"), "")).unwrap_err();
            assert_eq!(keys(&e), [format!("workspaces.{key}")], "{bad}");
        }
    }
}

/// SPEC-0386 AK-18: only a Unix socket in its plain spelling; an engine of the system is loosened.
#[test]
fn the_engine_is_a_local_socket() {
    let engine = |v: &str| parse(&with(&format!("engine = \"{v}\""), ""));
    for bad in [
        "tcp://127.0.0.1:2375",
        "ssh://root@host",
        "unix:///run/user/1/docker.sock",
        "docker.sock",
        "",
        "/",
        "/home/a/../../var/run/docker.sock",
        "/var//run/docker.sock",
        "/var/./run/docker.sock",
        "/tmp/a\\nserver.listen = x",
    ] {
        let e = engine(bad).expect_err(bad);
        assert_eq!(keys(&e), ["workspaces.engine"], "{bad}");
        assert!(bad.len() < 9 || !e[0].message.contains(bad), "{e:?}");
    }
    for (path, mark) in [
        ("/var/run/docker.sock", "(loosened)"),
        ("/run/docker.sock", "(loosened)"),
        ("/run/podman/podman.sock", "(loosened)"),
        ("/run/user/1000/docker.sock", "(set)"),
        ("/home/ferris/.docker/run/docker.sock", "(set)"),
    ] {
        let line = summary_line(&engine(path).expect(path), "workspaces.engine");
        assert!(line.contains(path) && line.ends_with(mark), "{line}");
    }
}

/// SPEC-0386 AK-18: the default image is pinned by digest like the gateway's.
#[test]
fn the_default_image_is_pinned_by_digest() {
    let image = |v: &str| parse(&with(&format!("default_image = \"{v}\""), ""));
    let e = image("ghcr.io/acme/dev:1").unwrap_err();
    assert_eq!(keys(&e), ["workspaces.default_image"]);
    let pinned = format!("ghcr.io/acme/dev@sha256:{}", "a".repeat(64));
    let c = image(&pinned).unwrap();
    assert_eq!(
        (c.default_image.as_ref(), c.gateway_image.as_ref()),
        (Some(&pinned), None)
    );
    assert!(summary_line(&c, "workspaces.default_image").contains("not used:"));
}

/// SPEC-0386 AK-18, behaviours 50 and 75: nobody runs anything unless the file says so. Each role
/// above `viewer` is marked as loosened, and only one that runs programs puts the workspaces to use.
#[test]
fn a_higher_role_is_a_loosening() {
    let role = |v: &str| parse(&with("", &format!("max_role = \"{v}\"")));
    let unused = |c: &SelfHostConfig| summary_line(c, "workspaces.engine").contains("not used:");
    let viewer = role("viewer").unwrap();
    assert!(summary_line(&viewer, "organisation.max_role").ends_with("viewer (set)"));
    assert!(unused(&viewer) && !viewer.starts_workspaces());
    for (higher, starts) in [
        (Role::Editor, false),
        (Role::Runner, true),
        (Role::Admin, true),
    ] {
        let c = role(higher.name()).unwrap();
        assert_eq!(c.max_role, higher);
        assert!(summary_line(&c, "organisation.max_role").ends_with("(loosened)"));
        assert_eq!((c.starts_workspaces(), unused(&c)), (starts, !starts));
    }
    for unknown in ["owner", "commenter", "Viewer", ""] {
        let e = role(unknown).unwrap_err();
        assert_eq!(keys(&e), ["organisation.max_role"], "{unknown}");
    }
}
