//! SPEC-0352 AK-42 (v8, behaviours 125–128; core part): a finding is filed once per fingerprint,
//! found again on its open item at most once an hour, and filed anew after its item was closed.

use std::path::PathBuf;

use ferris_idea_core::tickets::findings::{Filing, fingerprint_label};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, LinkKind, NewItem, State, Store, StoreKind,
};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-findings-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(store: &Store, source: &str, fp: &str, now: u64) -> Filing {
    let agent = Actor::agent("claude-code 2.1");
    let loaded = store.load();
    let new = NewItem::new(Kind::Task, "Unused variable `x`");
    let filing = store
        .plan_finding(&loaded, new, source, fp, &agent, now)
        .unwrap();
    match &filing {
        Filing::Create(p) => store.apply(p, false).unwrap(),
        Filing::FoundAgain {
            comment: Some(p), ..
        } => store.apply(p, false).unwrap(),
        Filing::FoundAgain { .. } => {}
    }
    filing
}

#[test]
fn a_finding_is_filed_once_per_fingerprint() {
    let dir = temp("once");
    let store = Store::new(dir.join("store"), StoreKind::Private);
    let fp = "unused-variable src/main.rs main::x";
    let label = fingerprint_label("inspection", fp);
    assert!(label.starts_with("fp-") && label.len() == 19, "{label}");

    let Filing::Create(first) = file(&store, "inspection", fp, NOW) else {
        panic!("the first filing creates")
    };
    assert_eq!(first.item.kind, Kind::Finding);
    assert!(first.item.labels.contains(&label));
    assert!(first.item.labels.contains("source-inspection"));

    // Again: the open item is commented, at most once an hour.
    let Filing::FoundAgain { key, comment } = file(&store, "inspection", fp, NOW + 10) else {
        panic!("found again")
    };
    let c = comment.unwrap().comment.unwrap();
    assert_eq!(c.text, "Found again by agent:claude-code 2.1 (inspection)");
    let Filing::FoundAgain { comment, .. } = file(&store, "inspection", fp, NOW + 20) else {
        panic!("found again")
    };
    assert!(comment.is_none(), "within the hour");
    assert!(matches!(
        file(&store, "inspection", fp, NOW + 10 + 3600),
        Filing::FoundAgain {
            comment: Some(_),
            ..
        }
    ));
    assert_eq!(store.load().tickets.len(), 1);

    // Another source is another finding.
    assert!(matches!(
        file(&store, "review", fp, NOW + 30),
        Filing::Create(_)
    ));

    // After the item was closed: a new item linked to the old one.
    let person = Actor::person("ada");
    let loaded = store.load();
    let plan = store
        .plan_update(
            &loaded,
            &key,
            ItemChange {
                state: Some(State::Cancelled),
                ..ItemChange::default()
            },
            &person,
            NOW + 40,
        )
        .unwrap();
    store.apply(&plan, false).unwrap();
    let Filing::Create(again) = file(&store, "inspection", fp, NOW + 50) else {
        panic!("filed anew after closing")
    };
    let link = again.item.links.iter().next().unwrap();
    assert_eq!(link.kind, LinkKind::Ticket);
    assert_eq!(link.target, first.item.id);

    // Bad source and fingerprint are refused.
    let loaded = store.load();
    let agent = Actor::agent("a");
    let new = || NewItem::new(Kind::Finding, "t");
    assert!(
        store
            .plan_finding(&loaded, new(), "lint", fp, &agent, NOW)
            .is_err()
    );
    assert!(
        store
            .plan_finding(&loaded, new(), "test", "", &agent, NOW)
            .is_err()
    );
    assert!(
        store
            .plan_finding(&loaded, new(), "test", "a\nb", &agent, NOW)
            .is_err()
    );
}
