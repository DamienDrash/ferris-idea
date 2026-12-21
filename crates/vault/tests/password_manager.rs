//! SPEC-0353 v9 AK-15: a reference entry reads its value through the password manager's program
//! at each use, stores no value, and never writes to the manager.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

use ferris_idea_vault::password_manager::{Manager, Source, use_program_for_tests};
use ferris_idea_vault::{
    Agent, Kind, MemoryKeyStore, NewEntry, Scope, Use, UseRequest, Vault, VaultError,
};

/// A stand-in for the manager's program: it writes its arguments and the names of its
/// environment to `calls`, and prints a value made for the test (not a credential) for the one
/// reference it knows.
fn fake_program(dir: &Path) -> std::path::PathBuf {
    let program = dir.join("op");
    let calls = dir.join("calls");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\n\
             printf '%s|' \"$@\" >> '{calls}'\n\
             env | cut -d= -f1 | sort | tr '\\n' ',' >> '{calls}'\n\
             printf '\\n' >> '{calls}'\n\
             if [ \"$4\" = 'op://Work/shop-db/password' ]; then printf 'dummy-from-manager-0123'; exit 0; fi\n\
             echo 'item not found' >&2; exit 1\n",
            calls = calls.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    program
}

fn entry(name: &str) -> NewEntry {
    NewEntry {
        name: name.into(),
        kind: Kind::Password,
        scope: Scope {
            projects: vec!["/work/shop".into()],
            uses: vec![Use::Database],
            hosts: vec!["127.0.0.1:5432".into()],
        },
        created_by: Agent {
            session: "s1".into(),
            client: "test-client".into(),
        },
        expires_in_days: None,
    }
}

fn db_use(dest: &str) -> UseRequest {
    UseRequest {
        project: "/work/shop".into(),
        form: Use::Database,
        destination: Some(dest.into()),
    }
}

#[test]
fn a_reference_entry_reads_its_value_at_each_use_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    use_program_for_tests(Some(fake_program(dir.path())));
    let vault = Vault::new(
        dir.path().join("vault"),
        Arc::new(MemoryKeyStore::default()),
    );
    let m = Manager::OnePassword;

    let meta = vault
        .put_reference(
            entry("shop-db"),
            Source::new(m, "op://Work/shop-db/password").unwrap(),
            100,
        )
        .unwrap();
    assert!(!meta.seen_by_agent, "the agent never held the value");
    assert_eq!(meta.source.as_ref().unwrap().manager, m);
    assert!(
        !dir.path().join("calls").exists(),
        "storing a reference does not run the manager's program"
    );
    let listed = vault.list().unwrap();
    assert_eq!(
        listed[0].source, meta.source,
        "the reference survives a reopen"
    );

    // Out of scope: refused before the manager is asked.
    assert!(matches!(
        vault.value_for_use(&meta.handle, &db_use("db.example.test:5432"), 101),
        Err(VaultError::Refused(_))
    ));
    assert!(!dir.path().join("calls").exists());

    // In scope: the value comes from the manager, each time.
    for now in [102, 103] {
        let (_, value) = vault
            .value_for_use(&meta.handle, &db_use("127.0.0.1:5432"), now)
            .unwrap();
        assert_eq!(value.as_str(), "dummy-from-manager-0123");
    }
    let file = std::fs::read_to_string(dir.path().join("vault").join("vault.json")).unwrap();
    assert!(
        !file.contains("dummy-from-manager"),
        "the vault keeps no value"
    );

    let calls = std::fs::read_to_string(dir.path().join("calls")).unwrap();
    let lines: Vec<&str> = calls.lines().collect();
    assert_eq!(lines.len(), 2, "{calls}");
    for line in &lines {
        assert!(
            line.starts_with("read|--no-newline|--|op://Work/shop-db/password|"),
            "only `op read` of the reference: {line}"
        );
        for name in line.rsplit('|').next().unwrap().split(',') {
            assert!(
                name.is_empty()
                    || [
                        "HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "PWD", "SHLVL", "_"
                    ]
                    .contains(&name)
                    || name.starts_with("XDG_")
                    || name.starts_with("OP_"),
                "the program got `{name}`: {line}"
            );
        }
    }

    // A reference the manager cannot read: refused with the reason, nothing used.
    let missing = vault
        .put_reference(
            entry("gone"),
            Source::new(m, "op://Work/gone/password").unwrap(),
            104,
        )
        .unwrap();
    let e = vault
        .value_for_use(&missing.handle, &db_use("127.0.0.1:5432"), 105)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("1Password could not give the value") && e.contains("nothing was used"),
        "{e}"
    );
    assert!(
        !e.contains("item not found"),
        "the program's output stays inside: {e}"
    );

    // No program: refused with the reason.
    use_program_for_tests(Some(dir.path().join("no-such-program")));
    let e = vault
        .value_for_use(&meta.handle, &db_use("127.0.0.1:5432"), 106)
        .unwrap_err()
        .to_string();
    assert!(e.contains("did not start"), "{e}");
    use_program_for_tests(None);
}
