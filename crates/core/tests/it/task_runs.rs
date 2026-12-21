//! SPEC-0359 v2 AK-9 to AK-13: the run state of the task graph — leases under the start guard,
//! retries with backoff up to the `failed` result, recovery after a crash from the run log alone,
//! results with their artefacts, and one lease when many claim at once.

use std::path::{Path, PathBuf};

use ferris_idea_core::tickets::runs::{
    self, ATTEMPTS_MAX, LEASE_DEFAULT, Op, Outcome, Run, backoff,
};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, Link, LinkKind, NewItem, State, Store, StoreKind,
};

const NOW: u64 = 1_795_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-runs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn person() -> Actor {
    Actor::person("ada")
}

/// A store with one item stored `ready`, depending on `deps`; its run log; the item's id.
fn setup(name: &str) -> (Store, PathBuf, String) {
    let dir = temp(name);
    let store = Store::new(dir.join("s"), StoreKind::Private);
    let id = item(&store, "work", &[]);
    (store, dir.join(runs::RUNS_FILE), id)
}

fn item(store: &Store, title: &str, deps: &[&String]) -> String {
    let mut new = NewItem::new(Kind::Task, title);
    new.depends_on = deps.iter().map(|d| (*d).clone()).collect();
    let plan = store
        .plan_create(&store.load(), new, &person(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
    set(store, &plan.item.id, State::Ready);
    plan.item.id
}

fn set(store: &Store, id: &str, s: State) {
    let c = ItemChange {
        state: Some(s),
        ..Default::default()
    };
    let plan = store
        .plan_update(&store.load(), id, c, &person(), NOW)
        .unwrap();
    store.apply(&plan, false).unwrap();
}

fn act(store: &Store, log: &Path, id: &str, who: &Actor, op: Op, at: u64) -> Result<Run, String> {
    runs::apply(log, store, id, who, op, NOW + at, |p| store.apply(p, false)).map(|p| p.run)
}

fn claim() -> Op {
    Op::Claim {
        lease: LEASE_DEFAULT,
    }
}

fn end(result: Outcome) -> Op {
    Op::End {
        result,
        reason: Some("tests red".into()),
        artefacts: Vec::new(),
    }
}

fn state(store: &Store, id: &str) -> State {
    store.load().resolve(id).unwrap().item.state
}

fn run_at(log: &Path, id: &str, at: u64) -> runs::History {
    let (lines, problems) = runs::read(log).unwrap();
    assert_eq!(problems, Vec::<String>::new());
    runs::histories(&lines, NOW + at).remove(id).unwrap()
}

/// AK-9: a claim takes a lease and starts the work through the start guard; only the holder
/// renews; nobody else claims while it runs; the lease's bounds and the assignee hold.
#[test]
fn a_claim_takes_a_lease_under_the_start_guard() {
    let (store, log, id) = setup("lease");
    let (a, b) = (Actor::agent("a"), Actor::agent("b"));
    let dep = item(&store, "first", &[]);
    let later = item(&store, "later", &[&dep]);
    let e = act(&store, &log, &later, &a, claim(), 0).unwrap_err();
    assert!(e.contains("waits for"), "{e}");
    let e = act(&store, &log, &id, &a, Op::Claim { lease: 10 }, 0).unwrap_err();
    assert!(e.contains("60 to 3600"), "{e}");

    let run = act(&store, &log, &id, &a, claim(), 0).unwrap();
    assert_eq!(
        run,
        Run::Leased {
            holder: a.clone(),
            attempt: 1,
            until: NOW + LEASE_DEFAULT
        }
    );
    assert_eq!(state(&store, &id), State::InProgress);
    let e = act(&store, &log, &id, &b, claim(), 10).unwrap_err();
    assert!(e.contains("leased by agent:a"), "{e}");
    let e = act(&store, &log, &id, &b, Op::Renew { lease: 600 }, 10).unwrap_err();
    assert!(e.contains("only the holder"), "{e}");
    let run = act(&store, &log, &id, &a, Op::Renew { lease: 600 }, 800).unwrap();
    assert!(matches!(run, Run::Leased { until, .. } if until == NOW + 1400));
    assert!(matches!(run_at(&log, &id, 1300).run, Run::Leased { .. }));

    let assigned = item(&store, "theirs", &[]);
    let c = ItemChange {
        assignee: Some(Some(b.clone())),
        ..Default::default()
    };
    let p = store
        .plan_update(&store.load(), &assigned, c, &person(), NOW)
        .unwrap();
    store.apply(&p, false).unwrap();
    let e = act(&store, &log, &assigned, &a, claim(), 0).unwrap_err();
    assert!(e.contains("assigned to agent:b"), "{e}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&log).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// AK-10: failed attempts wait with a doubling backoff, the last allowed one makes the item
/// `failed`, and only a person's reopening lets work start again, counting from one.
#[test]
fn failures_retry_with_backoff_until_the_item_fails() {
    let (store, log, id) = setup("retry");
    let a = Actor::agent("a");
    let mut at = 0;
    for n in 1..=ATTEMPTS_MAX {
        let run = act(&store, &log, &id, &a, claim(), at).unwrap();
        assert!(matches!(run, Run::Leased { attempt, .. } if attempt == n));
        let run = act(&store, &log, &id, &a, end(Outcome::Failed), at + 5).unwrap();
        if n < ATTEMPTS_MAX {
            assert_eq!(
                run,
                Run::Waiting {
                    failures: n,
                    not_before: NOW + at + 5 + backoff(n)
                }
            );
            assert_eq!(state(&store, &id), State::Ready);
            let e = act(&store, &log, &id, &a, claim(), at + 6).unwrap_err();
            assert!(e.contains("the next may start at"), "{e}");
            at += 5 + backoff(n);
        } else {
            assert_eq!(run, Run::Failed { failures: n });
            assert_eq!(state(&store, &id), State::Failed);
        }
    }
    assert_eq!((backoff(1), backoff(2), backoff(20)), (60, 120, 3600));
    let e = act(&store, &log, &id, &a, claim(), at + 10_000).unwrap_err();
    assert!(e.contains("a person reopens it first"), "{e}");
    set(&store, &id, State::Ready);
    act(&store, &log, &id, &a, claim(), at + 10_000).unwrap();
    let run = act(&store, &log, &id, &a, end(Outcome::Failed), at + 10_005).unwrap();
    assert!(matches!(run, Run::Waiting { failures: 1, .. }), "{run:?}");
}

/// AK-11: after a crash the log alone tells the state: a lease that ran out is a failed attempt,
/// the item may be claimed again after the backoff by anyone, and a broken line is named while
/// the others count.
#[test]
fn a_crash_loses_only_the_lease() {
    let (store, log, id) = setup("crash");
    let (a, b) = (Actor::agent("a"), Actor::agent("b"));
    act(&store, &log, &id, &a, claim(), 0).unwrap();
    // The holder's process ends without a word; nothing is held in memory.
    let h = run_at(&log, &id, LEASE_DEFAULT + 1);
    assert_eq!(
        h.run,
        Run::Waiting {
            failures: 1,
            not_before: NOW + LEASE_DEFAULT + backoff(1)
        }
    );
    assert_eq!(h.attempts[0].result, "expired");
    assert_eq!(h.attempts[0].ended, Some(NOW + LEASE_DEFAULT));
    assert_eq!(state(&store, &id), State::InProgress);
    let e = act(&store, &log, &id, &b, claim(), LEASE_DEFAULT + 1).unwrap_err();
    assert!(e.contains("the next may start at"), "{e}");
    let run = act(&store, &log, &id, &b, claim(), LEASE_DEFAULT + backoff(1)).unwrap();
    assert!(matches!(run, Run::Leased { ref holder, attempt: 2, .. } if *holder == b));
    let e = act(
        &store,
        &log,
        &id,
        &a,
        end(Outcome::Succeeded),
        LEASE_DEFAULT + 70,
    )
    .unwrap_err();
    assert!(e.contains("only the holder"), "{e}");

    let mut text = std::fs::read_to_string(&log).unwrap();
    text.push_str("{not a line}\n");
    std::fs::write(&log, text).unwrap();
    let (lines, problems) = runs::read(&log).unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("line 3"), "{problems:?}");
}

/// AK-12: a succeeded attempt sends the item to review with its artefacts in the history; a
/// release gives it back without counting as failed; a bad artefact is refused.
#[test]
fn results_keep_their_artefacts() {
    let (store, log, id) = setup("result");
    let a = Actor::agent("a");
    act(&store, &log, &id, &a, claim(), 0).unwrap();
    act(&store, &log, &id, &a, Op::Release, 10).unwrap();
    assert_eq!(state(&store, &id), State::Ready);
    assert_eq!(run_at(&log, &id, 11).run, Run::Idle);
    assert_eq!(run_at(&log, &id, 11).failures, 0);

    act(&store, &log, &id, &a, claim(), 20).unwrap();
    let bad = Op::End {
        result: Outcome::Succeeded,
        reason: None,
        artefacts: vec![Link {
            kind: LinkKind::Commit,
            target: "not hex".into(),
        }],
    };
    assert!(act(&store, &log, &id, &a, bad, 30).is_err());
    let made = vec![
        Link {
            kind: LinkKind::Commit,
            target: "0a18c277a".into(),
        },
        Link {
            kind: LinkKind::Branch,
            target: "agent/a-work".into(),
        },
    ];
    let done = Op::End {
        result: Outcome::Succeeded,
        reason: Some("tests green".into()),
        artefacts: made.clone(),
    };
    assert_eq!(
        act(&store, &log, &id, &a, done, 40).unwrap(),
        Run::Succeeded
    );
    assert_eq!(state(&store, &id), State::InReview);
    let h = run_at(&log, &id, 41);
    assert_eq!(
        h.attempts.iter().map(|x| x.result).collect::<Vec<_>>(),
        ["released", "succeeded"]
    );
    assert_eq!(h.attempts[1].artefacts, made);
    let e = act(&store, &log, &id, &a, claim(), 50).unwrap_err();
    assert!(e.contains("succeeded"), "{e}");
}

/// AK-13: many claims at once from separate handles of the log take exactly one lease.
#[test]
fn many_claims_at_once_take_one_lease() {
    let (store, log, id) = setup("race");
    let won: Vec<bool> = (0..8)
        .map(|i| {
            let (store, log, id) = (store.clone(), log.clone(), id.clone());
            std::thread::spawn(move || {
                act(
                    &store,
                    &log,
                    &id,
                    &Actor::agent(format!("a{i}")),
                    claim(),
                    0,
                )
                .is_ok()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| t.join().unwrap())
        .collect();
    assert_eq!(won.iter().filter(|w| **w).count(), 1, "{won:?}");
    let (lines, _) = runs::read(&log).unwrap();
    assert_eq!(lines.len(), 1);
}
