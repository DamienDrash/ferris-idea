//! SPEC-0360 AK-1 to AK-4: identities with their origin on every event line, roles from the team
//! file and what each may do, agents' elevated roles from a repository store only after the user's
//! confirmation, and the review by another identity that `done` needs when the team asks for it.

use std::path::PathBuf;

use ferris_idea_core::tickets::team::{
    Origin, Profile, Role, TeamChange, Tier, confirmed_file, load_confirmed, parse_team, team_toml,
};
use ferris_idea_core::tickets::{
    Actor, Criterion, ItemChange, Kind, NewItem, State, Store, StoreKind, workspace_store,
};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-team-{name}-{}", std::process::id()));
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

fn checker() -> Actor {
    Actor::agent("checker")
}

fn private(name: &str) -> Store {
    Store::new(temp(name).join("s"), StoreKind::Private)
}

fn add(store: &Store, by: &Actor) -> Result<String, String> {
    let loaded = store.load();
    let plan = store.plan_create(&loaded, NewItem::new(Kind::Task, "Work"), by, NOW)?;
    store.apply(&plan, !plan.approval_needed.is_empty())?;
    Ok(plan.item.id)
}

fn change(store: &Store, id: &str, c: ItemChange, by: &Actor) -> Result<(), String> {
    let loaded = store.load();
    let plan = store.plan_update(&loaded, id, c, by, NOW + 10)?;
    store.apply(&plan, !plan.approval_needed.is_empty())
}

fn to(state: State) -> ItemChange {
    ItemChange {
        state: Some(state),
        ..Default::default()
    }
}

fn review(store: &Store, id: &str, approve: bool, by: &Actor) -> Result<(), String> {
    let loaded = store.load();
    let plan = store.plan_review(&loaded, id, approve, "", by, NOW + 10)?;
    store.apply(&plan, false)
}

fn set(store: &Store, c: TeamChange) {
    let plan = store.plan_team(c, &ada(), &Origin::default(), NOW).unwrap();
    store.apply_team(&plan, false, None).unwrap();
}

#[test]
fn every_event_line_carries_the_identity_and_its_origin() {
    let store = private("origin");
    let loaded = store.load();
    let mut plan = store
        .plan_create(&loaded, NewItem::new(Kind::Task, "Work"), &bot(), NOW)
        .unwrap();
    let origin = Origin {
        program: Some("claude-code 2.1".into()),
        model: Some("claude-opus-5-5".into()),
        host: Some("build\u{7}host".into()),
    };
    plan.stamp(&origin);
    store.apply(&plan, false).unwrap();
    let id = plan.item.id.clone();
    // A line written without an origin still reads (behaviour 2).
    change(&store, &id, to(State::Ready), &ada()).unwrap();

    let t = store.load().resolve(&id).unwrap().clone();
    assert_eq!(t.events.len(), 2);
    let o = t.events[0].origin.as_ref().expect("origin recorded");
    assert_eq!(o.program.as_deref(), Some("claude-code 2.1"));
    assert_eq!(o.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(
        o.host.as_deref(),
        Some("buildhost"),
        "control characters dropped"
    );
    assert_eq!(t.events[0].actor, "agent:claude-code");
    assert!(t.events[1].origin.is_none());
    assert!(t.state_verified);
    let line =
        std::fs::read_to_string(store.root().join("items").join(&id).join("events.jsonl")).unwrap();
    assert!(line.lines().next().unwrap().contains("\"origin\":{"));

    // The model comes from the profile a person wrote, never from the agent (behaviour 3).
    set(
        &store,
        TeamChange::Profile(
            bot(),
            Profile {
                model: Some("claude-opus-5-5".into()),
                tier: Some(Tier::Strong),
                ..Default::default()
            },
        ),
    );
    set(&store, TeamChange::Policy("record_host".into(), false));
    let team = store.team().unwrap();
    let o = team.origin_for(&bot(), Some("claude-code".into()));
    assert_eq!(o.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(o.host, None, "record_host = false");
    assert_eq!(team.origin_for(&checker(), None).model, None);
}

#[test]
fn roles_decide_what_each_identity_may_do() {
    let store = private("roles");
    // Without a team: persons are owners, agents contributors, no review needed.
    let id = add(&store, &bot()).unwrap();
    let team = store.team().unwrap();
    assert_eq!(store.role_of(&team, &ada()).role, Role::Owner);
    assert_eq!(store.role_of(&team, &bot()).role, Role::Contributor);
    for s in [
        State::Ready,
        State::InProgress,
        State::InReview,
        State::Done,
    ] {
        change(&store, &id, to(s), &ada()).unwrap();
    }

    set(
        &store,
        TeamChange::Role(Actor::person("vic"), Some(Role::Viewer)),
    );
    set(&store, TeamChange::Role(checker(), Some(Role::Reviewer)));
    let text = std::fs::read_to_string(store.root().join("team.toml")).unwrap();
    assert_eq!(parse_team(&text).unwrap(), store.team().unwrap());
    assert_eq!(
        team_toml(&store.team().unwrap()),
        text,
        "written deterministically"
    );
    let log = std::fs::read_to_string(store.root().join("team-events.jsonl")).unwrap();
    assert_eq!(log.lines().count(), 2);

    let id = add(&store, &ada()).unwrap();
    let vic = Actor::person("vic");
    let refused = add(&store, &vic).unwrap_err();
    assert!(refused.contains("`viewer`"), "{refused}");
    let loaded = store.load();
    let e = store
        .plan_comment(&loaded, &id, "hi", &vic, NOW)
        .unwrap_err();
    assert!(e.contains("cannot comment"), "{e}");
    let e = store
        .plan_update(&loaded, &id, to(State::Ready), &vic, NOW)
        .unwrap_err();
    assert!(e.contains("`viewer`"), "{e}");
    // A reviewer comments and reviews but neither creates nor edits.
    assert!(add(&store, &checker()).unwrap_err().contains("`reviewer`"));
    assert!(
        store
            .plan_update(&loaded, &id, to(State::Ready), &checker(), NOW)
            .is_err()
    );
    store
        .plan_comment(&loaded, &id, "looks fine", &checker(), NOW)
        .unwrap();
    // A contributor may not review.
    for s in [State::Ready, State::InProgress, State::InReview] {
        change(&store, &id, to(s), &ada()).unwrap();
    }
    let e = review(&store, &id, true, &bot()).unwrap_err();
    assert!(e.contains("`contributor` cannot review"), "{e}");
    review(&store, &id, true, &checker()).unwrap();

    // An unreadable team file refuses every write (behaviour 5).
    std::fs::write(
        store.root().join("team.toml"),
        "[ferris-idea]\nkind = \"work-team\"\nformat = 1\n\n[roles]\n\"agent:x\" = \"boss\"\n",
    )
    .unwrap();
    let e = add(&store, &ada()).unwrap_err();
    assert!(e.contains("nothing is written to this store"), "{e}");
    let loaded = store.load();
    assert!(store.plan_comment(&loaded, &id, "x", &ada(), NOW).is_err());
}

#[test]
fn an_agents_role_from_a_repository_store_counts_after_the_users_confirmation() {
    let dir = temp("repo");
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let grant = dir.join("settings").join("agent-permissions.toml");
    std::fs::create_dir_all(grant.parent().unwrap()).unwrap();
    std::fs::write(
        grant.with_file_name("tickets.toml"),
        format!(
            "[[workspace]]\npath = {:?}\nstore = \"repository\"\n",
            root.canonicalize().unwrap()
        ),
    )
    .unwrap();
    let (store, _) = workspace_store(&grant, &root);
    assert_eq!(store.kind(), StoreKind::Repository);
    // The team file is project content, written by anyone with the repository.
    std::fs::create_dir_all(store.root()).unwrap();
    std::fs::write(
        store.root().join("team.toml"),
        "[ferris-idea]\nkind = \"work-team\"\nformat = 1\n\n[roles]\n\"agent:checker\" = \"reviewer\"\n",
    )
    .unwrap();
    let team = store.team().unwrap();
    let r = store.role_of(&team, &checker());
    assert_eq!(r.role, Role::Contributor);
    assert_eq!(r.unconfirmed, Some(Role::Reviewer));

    // The person confirms the role through a team change; the confirmation lives beside the
    // grant file, never in the project.
    let plan = store.plan_team(
        TeamChange::Role(checker(), Some(Role::Reviewer)),
        &bot(),
        &Origin::default(),
        NOW,
    );
    assert_eq!(plan.unwrap_err(), "nothing would change");
    std::fs::remove_file(store.root().join("team.toml")).unwrap();
    let plan = store
        .plan_team(
            TeamChange::Role(checker(), Some(Role::Reviewer)),
            &bot(),
            &Origin::default(),
            NOW,
        )
        .unwrap();
    assert!(
        plan.approval_needed,
        "an agent's team change needs a person"
    );
    let e = store
        .apply_team(&plan, false, Some(&confirmed_file(&grant)))
        .unwrap_err();
    assert!(e.contains("person's confirmation"), "{e}");
    store
        .apply_team(&plan, true, Some(&confirmed_file(&grant)))
        .unwrap();
    assert!(load_confirmed(&confirmed_file(&grant), &root).contains(&(checker(), Role::Reviewer)));
    let log = std::fs::read_to_string(store.root().join("team-events.jsonl")).unwrap();
    assert!(log.contains("\"approved_by\":\"person:window\""), "{log}");
    let (store, _) = workspace_store(&grant, &root);
    let r = store.role_of(&store.team().unwrap(), &checker());
    assert_eq!((r.role, r.unconfirmed), (Role::Reviewer, None));

    // The same team in the private store counts at once.
    let private = private("repo-private");
    std::fs::create_dir_all(private.root()).unwrap();
    std::fs::copy(
        store.root().join("team.toml"),
        private.root().join("team.toml"),
    )
    .unwrap();
    let r = private.role_of(&private.team().unwrap(), &checker());
    assert_eq!(r.role, Role::Reviewer);
}

/// An item in review: created and moved along by `worker`, assigned to `assignee`.
fn in_review(store: &Store, worker: &Actor, assignee: &Actor) -> String {
    let id = add(store, &ada()).unwrap();
    let c = ItemChange {
        assignee: Some(Some(assignee.clone())),
        criteria: Some(vec![Criterion {
            text: "tests pass".into(),
            met: true,
        }]),
        ..to(State::Ready)
    };
    change(store, &id, c, &ada()).unwrap();
    change(store, &id, to(State::InProgress), worker).unwrap();
    change(store, &id, to(State::InReview), worker).unwrap();
    id
}

#[test]
fn done_needs_a_review_by_someone_who_did_not_do_the_work() {
    let store = private("gate");
    set(
        &store,
        TeamChange::Policy("review_before_done".into(), true),
    );
    set(&store, TeamChange::Role(checker(), Some(Role::Reviewer)));
    set(&store, TeamChange::Role(bot(), Some(Role::Maintainer)));
    let done = |id: &str, by: &Actor| change(&store, id, to(State::Done), by);

    // No review.
    let id = in_review(&store, &bot(), &bot());
    let e = done(&id, &ada()).unwrap_err();
    assert!(e.contains("there is no review yet"), "{e}");
    // The assignee's own review, even as maintainer.
    review(&store, &id, true, &bot()).unwrap();
    let e = done(&id, &ada()).unwrap_err();
    assert!(e.contains("agent:claude-code is its assignee"), "{e}");
    // Another reviewer approves: it moves (the person moving it is not the reviewer).
    review(&store, &id, true, &checker()).unwrap();
    done(&id, &ada()).unwrap();

    // The agent that did the work under another assignee cannot review it.
    let id = in_review(&store, &bot(), &ada());
    review(&store, &id, true, &bot()).unwrap();
    let e = done(&id, &ada()).unwrap_err();
    assert!(e.contains("agent:claude-code did the work"), "{e}");

    // Changes after an approval void it; a new approval after them counts.
    let id = in_review(&store, &bot(), &bot());
    review(&store, &id, true, &checker()).unwrap();
    review(&store, &id, false, &ada()).unwrap();
    let e = done(&id, &ada()).unwrap_err();
    assert!(e.contains("person:ada asked for changes"), "{e}");
    review(&store, &id, true, &ada()).unwrap();
    done(&id, &ada()).unwrap();

    // A review before the last move to in_review does not count.
    let id = in_review(&store, &bot(), &bot());
    review(&store, &id, true, &checker()).unwrap();
    change(&store, &id, to(State::InProgress), &bot()).unwrap();
    change(&store, &id, to(State::InReview), &bot()).unwrap();
    assert!(done(&id, &ada()).is_err());

    // A contributor's approval does not count: the role decides at the time of the move.
    let id = in_review(&store, &bot(), &bot());
    review(&store, &id, true, &checker()).unwrap();
    set(&store, TeamChange::Role(checker(), Some(Role::Contributor)));
    let e = done(&id, &ada()).unwrap_err();
    assert!(e.contains("`contributor`, who cannot review"), "{e}");
    set(&store, TeamChange::Role(checker(), Some(Role::Reviewer)));

    // Only a person's review counts when the team says so.
    set(&store, TeamChange::Policy("review_by_person".into(), true));
    let e = done(&id, &ada()).unwrap_err();
    assert!(e.contains("is no person"), "{e}");
    review(&store, &id, true, &Actor::person("ben")).unwrap();
    done(&id, &ada()).unwrap();

    // Reviewing needs an item in review.
    let loaded = store.load();
    let e = store
        .plan_review(&loaded, &id, true, "", &checker(), NOW)
        .unwrap_err();
    assert!(e.contains("only an item in `in_review`"), "{e}");
}

/// AK-2, behaviour 5: a team file of another kind, a newer format or an unknown key refuses every
/// write until a person fixes it; the store never falls back to the defaults.
#[test]
fn a_team_file_the_store_cannot_read_refuses_every_write() {
    let store = private("unreadable");
    let id = add(&store, &ada()).unwrap();
    for (what, text) in [
        ("kind", "[ferris-idea]\nkind = \"work-store\"\nformat = 1\n"),
        (
            "format",
            "[ferris-idea]\nkind = \"work-team\"\nformat = 2\n",
        ),
        (
            "key",
            "[ferris-idea]\nkind = \"work-team\"\nformat = 1\n\n[policy]\nreview_after_done = true\n",
        ),
    ] {
        std::fs::write(store.root().join("team.toml"), text).unwrap();
        assert!(store.team().is_err(), "{what}");
        let e = add(&store, &ada()).unwrap_err();
        assert!(
            e.contains("nothing is written to this store"),
            "{what}: {e}"
        );
        let loaded = store.load();
        assert!(
            store.plan_comment(&loaded, &id, "x", &ada(), NOW).is_err(),
            "{what}"
        );
        assert!(
            store
                .plan_update(&loaded, &id, to(State::Ready), &ada(), NOW)
                .is_err(),
            "{what}"
        );
        assert!(
            store
                .plan_review(&loaded, &id, true, "", &ada(), NOW)
                .is_err(),
            "{what}"
        );
    }
    // Fixed by a person: writes go on.
    std::fs::remove_file(store.root().join("team.toml")).unwrap();
    add(&store, &ada()).unwrap();
}

/// Behaviour 7: a profile has at most 20 capabilities of 1 to 40 letters, digits, `-` and `_`,
/// kept sorted, whether set through the model or read from the file.
#[test]
fn a_capability_profile_keeps_its_limits() {
    let store = private("profile");
    let words = |n: usize| -> std::collections::BTreeSet<String> {
        (0..n).map(|i| format!("c{i:02}")).collect()
    };
    let refused = |p: Profile| {
        store
            .plan_team(
                TeamChange::Profile(bot(), p),
                &ada(),
                &Origin::default(),
                NOW,
            )
            .unwrap_err()
    };
    let e = refused(Profile {
        capabilities: words(21),
        ..Default::default()
    });
    assert!(e.contains("at most 20 capabilities"), "{e}");
    for bad in ["", "has space", "semi;colon", &"x".repeat(41)] {
        let e = refused(Profile {
            capabilities: [bad.to_owned()].into(),
            ..Default::default()
        });
        assert!(e.contains("a capability is 1 to 40"), "{bad:?}: {e}");
    }
    set(
        &store,
        TeamChange::Profile(
            bot(),
            Profile {
                tier: Some(Tier::Strong),
                capabilities: ["sql", "rust", "code-review", &"y".repeat(40)]
                    .map(str::to_owned)
                    .into(),
                ..Default::default()
            },
        ),
    );
    let text = std::fs::read_to_string(store.root().join("team.toml")).unwrap();
    let at = |w: &str| text.find(&format!("\"{w}\"")).unwrap();
    assert!(
        at("code-review") < at("rust") && at("rust") < at("sql"),
        "sorted: {text}"
    );
    let many = words(21);
    let file = text.replace(
        "capabilities = [",
        &format!(
            "capabilities = [{}, ",
            many.iter()
                .map(|w| format!("\"{w}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );
    assert!(
        parse_team(&file).is_err(),
        "21 and more capabilities in the file"
    );
}
