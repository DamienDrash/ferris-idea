//! `SPEC-0353` v6 behaviour 12e: the vault's Git credential for the window's own Git actions.
//! The window asks the person; here the answers are given directly, as the window passes them on.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ferris_idea_mcp::window_vault::{WINDOW_CLIENT, WindowVault};
use ferris_idea_vault::{Agent, KeyStore, Kind, MemoryKeyStore, NewEntry, Scope, Use, Vault};
use ferris_idea_vcs::{CredentialAnswer, CredentialSource};
use zeroize::Zeroizing;

/// A key store that counts how often it is read.
#[derive(Default)]
struct CountingKeys {
    inner: MemoryKeyStore,
    loads: AtomicUsize,
}

impl KeyStore for CountingKeys {
    fn name(&self) -> String {
        "counting".into()
    }
    fn load(&self) -> Result<Option<Zeroizing<String>>, String> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.inner.load()
    }
    fn store(&self, item: &str) -> Result<(), String> {
        self.inner.store(item)
    }
}

/// A new folder holding a project folder `shop`; removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn project() -> (Folder, PathBuf) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-window-vault-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("shop");
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    (Folder(dir), root)
}

fn store(vault: &Vault, root: &Path, name: &str, uses: Vec<Use>, hosts: &[&str]) -> String {
    let entry = NewEntry {
        name: name.into(),
        kind: Kind::Token,
        scope: Scope {
            projects: vec![root.to_string_lossy().into_owned()],
            uses,
            hosts: hosts.iter().map(|h| (*h).to_owned()).collect(),
        },
        created_by: Agent {
            session: "0011".into(),
            client: "test-agent".into(),
        },
        expires_in_days: None,
    };
    // A value made up for the test (not a credential of anything).
    let value = format!("dummy-{name}-value-0123456789");
    vault.put(entry, &value, 1_000).unwrap().handle
}

/// SPEC-0353 v6 AK-13: without a vault file no key store is read; the one entry of the project
/// that allows `git` for the remote's `host:port` is offered, over HTTPS and (v7) SSH, other
/// projects, forms and hosts are not, and two fitting entries offer none; *Deny* is recorded and holds for the
/// session; *Allow for This Session* starts the helper and later offers need no question; every
/// outcome is in the audit log under `window: <action>`.
#[test]
fn the_window_offers_the_one_fitting_entry_and_records_every_answer() {
    ferris_idea_vault::git_credential::set_helper(ferris_idea_vault::git_credential::Helper::new(
        "true",
        &[],
    ));
    let (tmp, root) = project();
    let dir = tmp.path().join("vault");
    let keys = Arc::new(CountingKeys::default());
    let window = WindowVault::new(&dir, keys.clone() as Arc<dyn KeyStore>);
    let url = "http://127.0.0.1:9/repo.git";
    assert!(window.offer(&root, url).is_none());
    assert_eq!(
        keys.loads.load(Ordering::SeqCst),
        0,
        "no vault, no key store"
    );

    let vault = Vault::new(&dir, keys.clone() as Arc<dyn KeyStore>);
    let handle = store(&vault, &root, "git-token", vec![Use::Git], &["127.0.0.1"]);
    store(
        &vault,
        &root,
        "db-pass",
        vec![Use::Database],
        &["127.0.0.1"],
    );
    let offer = window.offer(&root, url).expect("one fitting entry");
    assert_eq!(
        (offer.handle.as_str(), offer.name.as_str(), offer.ask),
        (handle.as_str(), "git-token", true)
    );
    assert_eq!(offer.destination, "127.0.0.1:9");
    let (_other_tmp, other_root) = project();
    for (root, url) in [
        (other_root.as_path(), url),
        (root.as_path(), "https://example.test/repo.git"),
        (root.as_path(), "git@example.test:repo.git"),
        (root.as_path(), "http://example.test/repo.git"),
    ] {
        assert!(window.offer(root, url).is_none(), "{root:?} {url}");
    }

    // An SSH address of the scope's host is offered too (v7 behaviour 12f), port 22.
    let ssh = window.offer(&root, "git@127.0.0.1:repo.git").unwrap();
    assert_eq!(ssh.destination, "127.0.0.1:22");
    // Outside Windows no client of its own is needed; there a missing one is a reason, not a question.
    assert_eq!(ssh.refused.is_none(), ssh.ask);
    #[cfg(unix)]
    assert!(ssh.ask);

    let denied = window
        .take(&root, &offer, CredentialAnswer::Deny, "Fetch")
        .unwrap();
    assert!(denied.is_none());
    assert!(window.offer(&root, url).is_none(), "a denial holds");

    let window = WindowVault::new(&dir, keys.clone() as Arc<dyn KeyStore>);
    let offer = window.offer(&root, url).unwrap();
    let lease = window
        .take(&root, &offer, CredentialAnswer::Session, "Push")
        .unwrap()
        .expect("allowed");
    let config = lease.auth.config.join(" ");
    assert!(config.contains("credential.helper= "), "{config}");
    assert!(config.contains("http.followRedirects=false"), "{config}");
    assert!(
        !config.contains("dummy-") && !format!("{:?}", lease.auth.env).contains("dummy-"),
        "no value in the options"
    );
    assert_eq!(lease.outcome(), "not asked");
    drop(lease);
    let again = window.offer(&root, url).unwrap();
    assert!(!again.ask, "allowed for this session");
    drop(
        window
            .take(&root, &again, CredentialAnswer::Once, "Update")
            .unwrap(),
    );

    store(
        &vault,
        &root,
        "git-token-2",
        vec![Use::Git],
        &["127.0.0.1:9"],
    );
    assert!(window.offer(&root, url).is_none(), "two fit: none chosen");

    let log = vault.audit().unwrap();
    assert!(log.intact);
    let rows: Vec<(String, String, String)> = log
        .records
        .iter()
        .map(|r| (r.tool.clone(), r.result.clone(), r.approval.clone()))
        .collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[0].0, "window: Fetch");
    assert_eq!(rows[0].1, "denied");
    assert_eq!(
        (rows[1].0.as_str(), rows[1].1.as_str()),
        ("window: Push", "used")
    );
    assert!(rows[1].2.starts_with("window: session grant until"));
    assert_eq!(rows[2].2, "session grant");
    assert!(
        log.records
            .iter()
            .all(|r| r.agent.starts_with(WINDOW_CLIENT))
    );
    assert!(log.records.iter().all(|r| r.form == "git"));
}
