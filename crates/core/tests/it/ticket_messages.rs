//! SPEC-0360 AK-5 and AK-6: typed messages on items and on the project — kinds and their rules,
//! origin, append-only files that read the same after a union merge — and the decision log, where
//! later decisions supersede earlier ones and an agent superseding a person's decision needs the
//! person.

use std::path::PathBuf;

use ferris_idea_core::tickets::messages::{
    AGENT_MESSAGES_PER_HOUR, MESSAGES_FILE, MessageKind, Messages, NewMessage, Recipient,
};
use ferris_idea_core::tickets::team::{Origin, Role, TeamChange};
use ferris_idea_core::tickets::{Actor, Kind, NewItem, Store, StoreKind};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-msg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ada() -> Actor {
    Actor::person("ada")
}

fn bot() -> Actor {
    Actor::agent("claude-code")
}

fn store(name: &str) -> (Store, String) {
    let store = Store::new(temp(name).join("s"), StoreKind::Private);
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &ada(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    (store, plan.item.id)
}

fn messages(store: &Store) -> Messages {
    store.load_messages(&store.load())
}

/// Posts a message and answers its id.
fn post(
    store: &Store,
    key: Option<&str>,
    new: NewMessage,
    by: &Actor,
    at: u64,
) -> Result<String, String> {
    let loaded = store.load();
    let msgs = store.load_messages(&loaded);
    let plan = store.plan_message(&loaded, &msgs, key, new, by, NOW + at)?;
    store.apply_message(&plan, false)?;
    Ok(plan.message.id)
}

fn decision(text: &str, why: &str, supersedes: &[&String]) -> NewMessage {
    NewMessage {
        why: Some(why.into()),
        supersedes: supersedes.iter().map(|s| (*s).clone()).collect(),
        ..NewMessage::new(MessageKind::Decision, text)
    }
}

#[test]
fn messages_of_every_kind_are_kept_append_only_and_merge() {
    let (store, id) = store("kinds");
    let key = Some(id.as_str());
    let loaded = store.load();
    let msgs = messages(&store);
    let mut plan = store
        .plan_message(
            &loaded,
            &msgs,
            key,
            NewMessage::new(MessageKind::Question, "Which database?"),
            &bot(),
            NOW + 1,
        )
        .unwrap();
    plan.stamp(&Origin {
        program: Some("claude-code 2.1".into()),
        ..Default::default()
    });
    store.apply_message(&plan, false).unwrap();
    let q = plan.message.id;
    let a = post(
        &store,
        key,
        NewMessage {
            reply_to: Some(q.clone()),
            ..NewMessage::new(MessageKind::Answer, "PostgreSQL 17.")
        },
        &ada(),
        2,
    )
    .unwrap();
    let mut handoff = NewMessage::new(MessageKind::Handoff, "Schema done; tests left.");
    handoff.to = Some(Recipient::Actor(Actor::agent("checker")));
    post(&store, key, handoff, &bot(), 3).unwrap();
    post(
        &store,
        key,
        NewMessage::new(MessageKind::Escalation, "Needs a production login."),
        &bot(),
        4,
    )
    .unwrap();
    let d = post(
        &store,
        None,
        decision("Use PostgreSQL", "One engine to test", &[]),
        &ada(),
        5,
    )
    .unwrap();

    let m = messages(&store);
    assert!(m.problems.is_empty(), "{:?}", m.problems);
    let on_item = m.of(key);
    let kinds: Vec<MessageKind> = on_item.iter().map(|x| x.kind).collect();
    assert_eq!(
        kinds,
        [
            MessageKind::Question,
            MessageKind::Answer,
            MessageKind::Handoff,
            MessageKind::Escalation
        ]
    );
    assert_eq!(
        on_item[0].to,
        Recipient::Team,
        "a question goes to the team by default"
    );
    assert_eq!(
        on_item[0].origin.as_ref().unwrap().program.as_deref(),
        Some("claude-code 2.1")
    );
    assert_eq!(
        on_item[1].to,
        Recipient::Actor(bot()),
        "an answer goes to the asker"
    );
    assert_eq!(on_item[3].to, Recipient::Owners);
    assert_eq!(m.replies(&q)[0].id, a);
    assert!(m.open_questions(key).is_empty());
    assert_eq!(m.of(None)[0].id, d);
    assert_eq!(m.of(None)[0].item, None);

    // Refusals by the model.
    let refused = |new: NewMessage, k: Option<&str>| post(&store, k, new, &bot(), 6).unwrap_err();
    let e = refused(NewMessage::new(MessageKind::Answer, "Yes"), key);
    assert!(e.contains("names its question"), "{e}");
    let mut other_scope = NewMessage::new(MessageKind::Answer, "Yes");
    other_scope.reply_to = Some(q.clone());
    assert!(refused(other_scope, None).contains("names no question of the project"));
    let e = refused(NewMessage::new(MessageKind::Decision, "Go"), None);
    assert!(e.contains("needs `why`"), "{e}");
    let e = refused(decision("Go", "Because", &[&a]), None);
    assert!(e.contains("names no decision"), "{e}");
    let mut to_team = NewMessage::new(MessageKind::Handoff, "Over to you");
    to_team.to = Some(Recipient::Team);
    assert!(refused(to_team, key).contains("names the person or agent"));
    let mut with_why = NewMessage::new(MessageKind::Question, "Why?");
    with_why.why = Some("x".into());
    assert!(refused(with_why, key).contains("only a decision"));
    assert!(refused(NewMessage::new(MessageKind::Question, " "), key).contains("1 byte"));
    let big = "x".repeat(16 * 1024 + 1);
    assert!(refused(NewMessage::new(MessageKind::Question, big), key).contains("16 KiB"));

    // A viewer cannot post.
    let plan = store
        .plan_team(
            TeamChange::Role(Actor::person("vic"), Some(Role::Viewer)),
            &ada(),
            &Origin::default(),
            NOW,
        )
        .unwrap();
    store.apply_team(&plan, false, None).unwrap();
    let e = post(
        &store,
        key,
        NewMessage::new(MessageKind::Question, "Hi?"),
        &Actor::person("vic"),
        7,
    )
    .unwrap_err();
    assert!(e.contains("`viewer`"), "{e}");

    // Append-only: a new message keeps every earlier line as it was.
    let file = store.root().join("items").join(&id).join(MESSAGES_FILE);
    let before = std::fs::read_to_string(&file).unwrap();
    let q2 = post(
        &store,
        key,
        NewMessage::new(MessageKind::Question, "And the version?"),
        &bot(),
        8,
    )
    .unwrap();
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.starts_with(&before));
    assert_eq!(messages(&store).open_questions(key)[0].id, q2);

    // A union merge: lines twice and in another order read the same.
    let read = messages(&store).all;
    let mut lines: Vec<&str> = after.lines().collect();
    lines.reverse();
    let merged = format!("{}\n{}\nnot json\n", lines.join("\n"), lines.join("\n"));
    std::fs::write(&file, merged).unwrap();
    let again = messages(&store);
    assert_eq!(again.all, read);
    assert_eq!(again.problems.len(), 1, "{:?}", again.problems);
}

#[test]
fn agents_post_at_most_a_hundred_messages_an_hour() {
    let (store, id) = store("rate");
    let loaded = store.load();
    for i in 0..AGENT_MESSAGES_PER_HOUR as u64 {
        let msgs = Messages::default();
        let plan = store
            .plan_message(
                &loaded,
                &msgs,
                Some(&id),
                NewMessage::new(MessageKind::Question, format!("Q{i}")),
                &bot(),
                NOW + i,
            )
            .unwrap();
        store.apply_message(&plan, false).unwrap();
    }
    let e = post(
        &store,
        Some(&id),
        NewMessage::new(MessageKind::Question, "One more"),
        &bot(),
        200,
    )
    .unwrap_err();
    assert!(e.contains("the limit is 100"), "{e}");
    // A person is not limited; the agent may post again after an hour.
    post(
        &store,
        Some(&id),
        NewMessage::new(MessageKind::Question, "x"),
        &ada(),
        200,
    )
    .unwrap();
    post(
        &store,
        Some(&id),
        NewMessage::new(MessageKind::Question, "Later"),
        &bot(),
        3600,
    )
    .unwrap();
}

#[test]
fn later_decisions_supersede_earlier_ones() {
    let (store, _) = store("decisions");
    let d1 = post(&store, None, decision("MySQL", "Familiar", &[]), &ada(), 1).unwrap();
    let d2 = post(&store, None, decision("Tabs", "Taste", &[]), &bot(), 2).unwrap();
    // An agent supersedes its own decision without a question.
    let d3 = post(
        &store,
        None,
        decision("Spaces", "rustfmt", &[&d2]),
        &bot(),
        3,
    )
    .unwrap();

    // Superseding a person's decision needs the person.
    let loaded = store.load();
    let msgs = store.load_messages(&loaded);
    let plan = store
        .plan_message(
            &loaded,
            &msgs,
            None,
            decision("PostgreSQL", "Better JSON", &[&d1]),
            &bot(),
            NOW + 4,
        )
        .unwrap();
    assert_eq!(plan.approval_needed.len(), 1, "{:?}", plan.approval_needed);
    assert!(plan.approval_needed[0].contains("person:ada"));
    let e = store.apply_message(&plan, false).unwrap_err();
    assert!(e.contains("needs a person's confirmation"), "{e}");
    store.apply_message(&plan, true).unwrap();
    let d4 = plan.message.id;

    // Only earlier decisions: superseding one written later is refused.
    let msgs = messages(&store);
    let e = store
        .plan_message(
            &loaded,
            &msgs,
            None,
            decision("X", "Y", &[&d4]),
            &ada(),
            NOW + 1,
        )
        .unwrap_err();
    assert!(e.contains("written later"), "{e}");

    let log = msgs.decision_log();
    let ids: Vec<&str> = log.iter().map(|d| d.message.id.as_str()).collect();
    assert_eq!(ids, [d1.as_str(), d2.as_str(), d3.as_str(), d4.as_str()]);
    assert_eq!(log[0].superseded_by, [d4.as_str()]);
    assert_eq!(log[1].superseded_by, [d3.as_str()]);
    assert!(log[2].current() && log[3].current());
    assert!(!log[0].current());
    assert_eq!(log[3].message.approved_by.as_deref(), Some("person:window"));
    assert_eq!(
        log[0].message.from,
        ada(),
        "who decided is the line's sender"
    );
}

/// Behaviour 15: a decision supersedes at most 20 decisions.
#[test]
fn a_decision_supersedes_at_most_twenty() {
    let (store, _) = store("twenty");
    let ids: Vec<String> = (0..21)
        .map(|i| {
            post(
                &store,
                None,
                decision(&format!("d{i}"), "why", &[]),
                &ada(),
                i,
            )
            .unwrap()
        })
        .collect();
    let all: Vec<&String> = ids.iter().collect();
    let e = post(&store, None, decision("all", "why", &all), &ada(), 100).unwrap_err();
    assert!(e.contains("at most 20"), "{e}");
    post(
        &store,
        None,
        decision("twenty", "why", &all[..20]),
        &ada(),
        101,
    )
    .unwrap();
}

/// Behaviour 13: a repository store written before messages gets their `merge=union` line in its
/// existing `.gitattributes`, once, beside the lines that are there.
#[test]
fn an_existing_gitattributes_gets_the_messages_line_once() {
    let root = temp("attributes").join("work");
    std::fs::create_dir_all(&root).unwrap();
    let before = "*.png binary\nevents.jsonl merge=union";
    std::fs::write(root.join(".gitattributes"), before).unwrap();
    let store = Store::new(&root, StoreKind::Repository);
    for _ in 0..2 {
        let loaded = store.load();
        let plan = store
            .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &ada(), NOW)
            .unwrap();
        store.apply(&plan, false).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(root.join(".gitattributes")).unwrap(),
        format!("{before}\nmessages.jsonl merge=union\n")
    );
}
