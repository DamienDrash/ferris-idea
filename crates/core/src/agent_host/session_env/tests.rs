//! `SPEC-0365` v3 AK-7 and AK-8: the runtime environment and test database of each session.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::*;
use crate::agent_host::{
    AgentDef, AgentHost, AgentState, OUTPUT_ENTRIES, plan, sandbox_ready, test_folder,
};

const SEED_BYTES: &[u8] = b"SQLite format 3\0seed-of-the-test";

fn fake_agent() -> AgentDef {
    AgentDef {
        id: "fake".into(),
        name: None,
        command: PathBuf::from("/bin/sh"),
        args: vec![format!(
            "{}/tests/fixtures/fake-acp-agent.sh",
            env!("CARGO_MANIFEST_DIR")
        )],
        // The person names their database connection: it still never reaches the agent.
        env: vec!["DATABASE_URL".into(), "PGHOST".into()],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: false,
        adapter: Default::default(),
    }
}

fn workspace(tag: &str) -> PathBuf {
    test_folder(&format!("ferris-idea-session-env-{tag}"))
        .canonicalize()
        .unwrap()
}

fn seeded(root: &Path, bytes: &[u8]) -> PathBuf {
    let seed = root.join(SEED);
    std::fs::create_dir_all(seed.parent().unwrap()).unwrap();
    std::fs::write(&seed, bytes).unwrap();
    seed
}

fn hostable(host: &AgentHost) -> bool {
    if sandbox_ready().is_ok() {
        return true;
    }
    if cfg!(target_os = "macos") {
        panic!("macOS always has a sandbox");
    }
    host.unconfined_where_no_sandbox();
    true
}

/// The person's environment as the plan reads it: their database connection is set.
fn lookup(name: &str) -> Option<std::ffi::OsString> {
    match name {
        "DATABASE_URL" => Some("postgres://shared.example/prod".into()),
        "PGHOST" => Some("shared.example".into()),
        _ => std::env::var_os(name),
    }
}

fn ask(host: &AgentHost, id: &str, text: &str) -> String {
    host.prompt(id, text).unwrap();
    let s = host
        .wait(id, Duration::from_secs(30), |s| {
            s.state != AgentState::Working
        })
        .unwrap();
    assert_eq!(s.state, AgentState::Idle, "{s:?}");
    let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
    entries
        .iter()
        .rev()
        .find(|e| e.kind == "message")
        .map(|e| e.text.clone())
        .unwrap_or_default()
}

fn field<'a>(said: &'a str, key: &str) -> &'a str {
    said.split(' ')
        .find_map(|w| w.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("no {key} in {said}"))
}

fn start(host: &AgentHost, root: &Path) -> String {
    let def = fake_agent();
    let p = plan(&def, root, lookup).unwrap();
    assert!(
        !p.env
            .iter()
            .any(|(k, _)| k == "DATABASE_URL" || k == "PGHOST"),
        "{:?}",
        p.env_names()
    );
    let id = host.start(&def, p, 4).unwrap();
    host.wait(&id, Duration::from_secs(10), |s| {
        s.state == AgentState::WaitingForInput
    })
    .unwrap();
    id
}

fn gone_after_stop(host: &AgentHost, id: &str, database: &Path) {
    host.stop(id).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while database.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!database.exists(), "{}", database.display());
}

// SPEC-0365/AK-7 (v3): a runtime folder with CARGO_TARGET_DIR and a test database from the seed,
// owner-only; the person's DATABASE_URL and PGHOST do not reach the agent; the database goes with
// the session; without a seed it is empty. Also AK-9's reset at the host.
#[test]
fn each_session_has_its_runtime_folder_and_a_throwaway_test_database() {
    let root = workspace("seeded");
    seeded(&root, SEED_BYTES);
    let host = AgentHost::new(&root);
    if !hostable(&host) {
        return;
    }
    let p = plan(&fake_agent(), &root, lookup).unwrap();
    let report = crate::agent_host::sandbox_report(&p).session_env;
    assert!(
        report.contains("as a copy of .ferris-idea/test-database.sqlite"),
        "{report}"
    );
    let id = start(&host, &root);
    let said = ask(&host, &id, "session-env");
    let dir = PathBuf::from(field(&said, "dir"));
    let db = PathBuf::from(field(&said, "db"));
    assert_eq!(PathBuf::from(field(&said, "target")), dir.join("target"));
    assert_eq!(db, dir.join("db").join("test.sqlite"));
    assert_eq!(field(&said, "url"), format!("sqlite://{}", db.display()));
    assert_eq!(field(&said, "pg"), "", "{said}");
    assert_eq!(std::fs::read(&db).unwrap(), SEED_BYTES);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&db).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let mode = std::fs::metadata(db.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
    }

    // The agent can change its database inside its sandbox; the host lists and resets it.
    assert_eq!(ask(&host, &id, "db-write"), "db-written");
    let listed = host.session_envs(None).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].env.database, db);
    assert_eq!(listed[0].env.seed, SEED);
    assert_eq!(
        listed[0].database_bytes,
        Some(SEED_BYTES.len() as u64 + "changed".len() as u64)
    );
    let reset = host.reset_test_database(&id).unwrap();
    assert_eq!(reset.database_bytes, Some(SEED_BYTES.len() as u64));
    assert_eq!(std::fs::read(&db).unwrap(), SEED_BYTES);
    assert!(host.reset_test_database("nobody-1").is_err());

    gone_after_stop(&host, &id, &db);
    let err = host.reset_test_database(&id).unwrap_err();
    assert!(err.contains("has ended"), "{err}");
    assert!(host.session_envs(None).unwrap().is_empty());

    // Without a seed the database starts empty.
    std::fs::remove_file(root.join(SEED)).unwrap();
    let id = start(&host, &root);
    let said = ask(&host, &id, "session-env");
    let db = PathBuf::from(field(&said, "db"));
    assert_eq!(std::fs::metadata(&db).unwrap().len(), 0);
    assert_eq!(host.session_envs(Some(&id)).unwrap()[0].env.seed, "empty");
    gone_after_stop(&host, &id, &db);
    let _ = std::fs::remove_dir_all(&root);
}

// SPEC-0365/AK-8 (v3): a seed that is a link, has a `-wal` file beside it or lacks the SQLite
// header refuses the start, naming why.
#[test]
fn a_seed_that_is_not_a_plain_sqlite_file_refuses_the_start() {
    let root = workspace("refused");
    assert!(open_seed(&root).unwrap().is_none());

    let seed = seeded(&root, b"not a database at all, just text");
    let err = open_seed(&root).unwrap_err();
    assert!(err.contains("SQLite header"), "{err}");

    std::fs::write(&seed, SEED_BYTES).unwrap();
    assert!(open_seed(&root).unwrap().is_some());
    let wal = root.join(format!("{SEED}-wal"));
    std::fs::write(&wal, b"x").unwrap();
    let err = open_seed(&root).unwrap_err();
    assert!(err.contains("-wal file beside it"), "{err}");
    std::fs::remove_file(&wal).unwrap();

    #[cfg(unix)]
    {
        let outside = workspace("outside");
        std::fs::write(outside.join("real.sqlite"), SEED_BYTES).unwrap();
        std::fs::remove_file(&seed).unwrap();
        std::os::unix::fs::symlink(outside.join("real.sqlite"), &seed).unwrap();
        let err = open_seed(&root).unwrap_err();
        assert!(err.contains("is a link"), "{err}");

        // The host starts nothing and names why.
        let host = AgentHost::new(&root);
        if hostable(&host) {
            let def = fake_agent();
            let p = plan(&def, &root, lookup).unwrap();
            let err = host.start(&def, p, 4).unwrap_err();
            assert!(
                err.contains("is not started") && err.contains("is a link"),
                "{err}"
            );
            assert!(host.list().is_empty());
        }
        let _ = std::fs::remove_dir_all(&outside);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_persons_database_connection_never_passes() {
    for name in [
        "DATABASE_URL",
        "PGHOST",
        "PGDATABASE",
        "MYSQL_HOST",
        "CARGO_TARGET_DIR",
    ] {
        assert!(!passes(name), "{name}");
    }
    for name in ["PATH", "HOME", "LANG", "RUST_LOG"] {
        assert!(passes(name), "{name}");
    }
}
