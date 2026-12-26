use std::path::Path;

use super::*;
use crate::{budget::Scope, start_checks::tests::passed};

/// 2026-12-21 in Unix seconds.
const NOW: u64 = 1_797_811_200;

fn limits() -> Limits {
    Limits {
        max_role: Role::Admin,
        vcpus: 2,
        memory_mib: 4096,
        max_running: 2,
        max_agents: 2,
        idle_minutes: 30,
        max_hours: 12,
        budgets: Budgets::default(),
        engine: "/run/docker.sock".into(),
    }
}

/// The server's workspaces after its first start, with `usage/` in `dir`.
fn server(dir: &Path, limits: Limits) -> Workspaces {
    let mut w = Workspaces::open(dir.join("running.json"), limits, "1.0", NOW);
    w.cleared().unwrap();
    w
}

fn ask<'a>(project: &'a str, person: &'a str) -> Ask<'a> {
    Ask {
        project,
        person,
        role: Role::Runner,
        id: project,
    }
}

fn on_disk(dir: &Path) -> Vec<Entry> {
    running::load(&dir.join("running.json"), u64::MAX)
        .unwrap()
        .workspaces
}

/// SPEC-0386 AK-20 (rules): ten starts at once make one container, listed before it is made and
/// charged to the one who started it.
#[test]
fn ten_starts_make_one_container() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW),
        Ok(Start::Make)
    );
    let listed = on_disk(dir.path());
    assert_eq!((listed.len(), listed[0].starter.as_str()), (1, "ada"));
    for _ in 1..10 {
        let start = w.start(ask("p", "bob"), &Checks::default(), Some(&mut m), NOW);
        assert_eq!(start, Ok(Start::Joined));
    }
    assert!(w.running("p", NOW));
    assert_eq!(
        w.start(ask("p", "bob"), &passed(), None, NOW),
        Ok(Start::Runs)
    );
    // A stop is not overtaken by a late "running", nor by a start before the container is gone.
    assert_eq!(w.stop_by("p", "bob", Role::Editor), Err(Refusal::Role));
    assert_eq!(w.stop_by("p", "bob", Role::Runner), Ok(true));
    assert!(!w.running("p", NOW) && !w.stop("p", Cause::Shutdown));
    assert_eq!(w.state("p"), State::Stopping(Cause::Person("bob".into())));
    let start = w.start(ask("p", "bob"), &passed(), Some(&mut m), NOW);
    assert_eq!(start, Err(Refusal::NotGone));
    w.gone("p", None, Some(&mut m), NOW + 3600).unwrap();
    assert_eq!(
        (w.state("p"), on_disk(dir.path())),
        (State::Stopped, vec![])
    );
    let statement = m.statement(1, None);
    assert_eq!(statement[0], "ada p: 2.000 vCPU-hours, 4.000 GiB-hours");
}

/// SPEC-0386 AK-20 (rules): each refusal lists nothing, in the order of behaviour 53.
#[test]
fn a_refused_start_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut tight = limits();
    tight.budgets.vcpu_hours_per_person = Some(1);
    let (mut w, mut m) = (server(dir.path(), tight.clone()), Meter::default());
    for role in [Role::Viewer, Role::Editor] {
        let low = Ask {
            role,
            ..ask("p", "ada")
        };
        assert_eq!(
            w.start(low, &passed(), Some(&mut m), NOW),
            Err(Refusal::Role)
        );
    }
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), None, NOW),
        Err(Refusal::Meter)
    );
    let unchecked = w.start(ask("p", "ada"), &Checks::default(), Some(&mut m), NOW);
    assert_eq!(unchecked, Err(Refusal::Disk));
    assert!(on_disk(dir.path()).is_empty() && w.state("p") == State::Stopped);
    // `max_running` counts what starts and what stops; it comes after the budget.
    w.start(ask("a", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.start(ask("b", "bob"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.stop("a", Cause::Shutdown);
    let third = w.start(ask("p", "eve"), &Checks::default(), Some(&mut m), NOW);
    assert_eq!(third, Err(Refusal::MaxRunning(2)));
    w.gone("a", None, Some(&mut m), NOW + 1800).unwrap();
    let spent = w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW + 1800);
    assert!(matches!(spent, Err(Refusal::Budget(_))), "{spent:?}");
    // The list cannot be written: no start, and the state before stays.
    std::fs::create_dir(dir.path().join("running.json.new")).unwrap();
    let start = w.start(ask("p", "eve"), &passed(), Some(&mut m), NOW);
    assert!(matches!(start, Err(Refusal::List(_))), "{start:?}");
    assert_eq!((w.state("p"), w.listed().count()), (State::Stopped, 1));
    // `organisation.max_role` caps an administrator too.
    let capped = Limits {
        max_role: Role::Editor,
        ..tight
    };
    let other = tempfile::tempdir().unwrap();
    let admin = Ask {
        role: Role::Admin,
        ..ask("p", "ada")
    };
    let start = server(other.path(), capped).start(admin, &passed(), Some(&mut m), NOW);
    assert_eq!(start, Err(Refusal::Role));
}

/// SPEC-0386 AK-20 (rules): a failed start ends as `failed` and may be tried again.
#[test]
fn a_failed_start_can_be_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    let e = w.gone("p", Some("no hello".into()), None, NOW + 60);
    assert!(e.unwrap_err().contains("not recorded"));
    assert_eq!(w.state("p"), State::Failed("no hello".into()));
    assert!(on_disk(dir.path()).is_empty());
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW),
        Ok(Start::Make)
    );
}

/// SPEC-0386 AK-28 (rules): a restarted server checks what it listed, stops another build, charges
/// the time in between, and starts nothing before everything else is cleared away.
#[test]
fn a_restarted_server_knows_what_ran() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("running.json");
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    let later = NOW + 2 * 3600;
    let mut same = Workspaces::open(file.clone(), limits(), "1.0", later);
    assert_eq!((same.state("p"), same.damaged()), (State::Checking, None));
    let early = same.start(ask("q", "ada"), &passed(), Some(&mut m), later);
    assert_eq!(early, Err(Refusal::NotCleared(None)));
    same.cleared().unwrap();
    assert!(same.running("p", NOW));
    let mut newer = Workspaces::open(file.clone(), limits(), "1.1", later);
    assert_eq!(newer.state("p"), State::Stopping(Cause::Upgrade));
    newer.gone("p", None, Some(&mut m), later).unwrap();
    assert!(m.statement(1, None)[0].starts_with("ada p: 4.000 vCPU-hours"));

    std::fs::write(&file, "{").unwrap();
    let mut w = Workspaces::open(file.clone(), limits(), "1.0", later);
    assert!(w.damaged().is_some_and(|why| why.contains("damaged")));
    let start = w.start(ask("p", "ada"), &passed(), Some(&mut m), later);
    assert!(
        matches!(start, Err(Refusal::NotCleared(Some(_)))),
        "{start:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "{",
        "kept until cleared"
    );
    w.cleared().unwrap();
    assert_eq!(
        w.start(ask("p", "ada"), &passed(), Some(&mut m), later),
        Ok(Start::Make)
    );
}

/// SPEC-0386 AK-28 (rules): the third crash within 10 minutes stops the workspace; an ended
/// container is not started again by itself, and one that may still run gets no second beside it.
#[test]
fn the_third_crash_within_ten_minutes_stops() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    assert!(!w.crashed("p", NOW), "a start that crashes has failed");
    w.running("p", NOW);
    assert!(w.crashed("p", NOW) && w.crashed("p", NOW + 300));
    // The first one is 601 s old and no longer counts; then exactly 600 s still do.
    assert!(w.crashed("p", NOW + 601));
    assert!(!w.crashed("p", NOW + 900));
    assert_eq!(w.state("p"), State::Stopping(Cause::Crashes));
    w.gone("p", Some("out of memory".into()), Some(&mut m), NOW + 900)
        .unwrap();
    assert_eq!(w.state("p"), State::Failed("out of memory".into()));
    assert!(!w.running("p", NOW) && !w.crashed("p", NOW + 901));

    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.running("p", NOW);
    w.unreachable("p", "the engine does not answer");
    assert!(matches!(w.state("p"), State::Failed(_)));
    let second = w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW);
    assert_eq!(
        (second, on_disk(dir.path()).len()),
        (Err(Refusal::NotGone), 1)
    );
}

/// A server with one running workspace `p` of `ada`.
fn running_one(dir: &Path, limits: Limits, m: &mut Meter) -> Workspaces {
    let mut w = server(dir, limits);
    w.start(ask("p", "ada"), &passed(), Some(m), NOW).unwrap();
    assert!(w.running("p", NOW));
    w
}

/// What is due for `p` at `at`.
fn due(w: &mut Workspaces, m: &mut Meter, at: u64) -> Vec<Action> {
    w.tick(Some(m), at).into_iter().map(|(_, a)| a).collect()
}

/// SPEC-0386 AK-27 (rules): only a person's input and work the engine confirms delay the idle stop;
/// the notice comes once, five minutes before.
#[test]
fn only_real_work_delays_the_idle_stop() {
    let idle = Cause::Suspend(SuspendReason::Idle);
    let work = |known, cpu_ms| Sign::Work { known, cpu_ms };
    for (sign, counts) in [
        (Sign::Other, false),
        (Sign::Input(Role::Viewer), false),
        (work(false, Some(60_000)), false),
        (work(true, Some(999)), false),
        (work(true, None), false),
        (work(true, Some(1000)), true),
        (Sign::Input(Role::Editor), true),
    ] {
        let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
        let mut w = running_one(dir.path(), limits(), &mut m);
        assert_eq!(due(&mut w, &mut m, NOW + 1499), []);
        let notice = |end| vec![Action::Notice(SuspendReason::Idle, end)];
        assert_eq!(due(&mut w, &mut m, NOW + 1500), notice(NOW + 1800));
        assert_eq!(due(&mut w, &mut m, NOW + 1600), [], "told once");
        w.observe("p", sign, NOW + 1700);
        let at_end = due(&mut w, &mut m, NOW + 1800);
        if counts {
            assert_eq!(at_end, [], "{sign:?}");
            assert_eq!(due(&mut w, &mut m, NOW + 3200), notice(NOW + 3500));
        } else {
            assert_eq!(at_end, [Action::Stop(idle.clone())], "{sign:?}");
            assert_eq!(w.state("p"), State::Stopping(idle.clone()));
            assert_eq!(due(&mut w, &mut m, NOW + 1860), [], "said once");
        }
    }
}

/// SPEC-0386 AK-27 (rules): input does not cancel the longest runtime, and a restart of the server
/// does not begin it anew; a start ends after 30 minutes and is not idle before.
#[test]
fn the_longest_runtime_and_a_long_start_end() {
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    drop(running_one(dir.path(), limits(), &mut m));
    let (file, end) = (dir.path().join("running.json"), NOW + 12 * 3600);
    let mut w = Workspaces::open(file, limits(), "1.0", end - 400);
    assert!(w.running("p", end - 400));
    assert_eq!(due(&mut w, &mut m, end - 301), []);
    let max = SuspendReason::MaxRuntime;
    assert_eq!(due(&mut w, &mut m, end - 300), [Action::Notice(max, end)]);
    w.observe("p", Sign::Input(Role::Runner), end - 1);
    assert_eq!(due(&mut w, &mut m, end - 1), []);
    assert_eq!(
        due(&mut w, &mut m, end),
        [Action::Stop(Cause::Suspend(max))]
    );

    let mut short = limits();
    short.idle_minutes = 5;
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    let mut w = server(dir.path(), short);
    for p in ["p", "q"] {
        w.start(ask(p, "ada"), &passed(), Some(&mut m), NOW)
            .unwrap();
    }
    assert_eq!(due(&mut w, &mut m, NOW + 1799), []);
    assert!(w.running("q", NOW + 1799));
    let stop = Action::Stop(Cause::StartTooLong);
    assert_eq!(w.tick(Some(&mut m), NOW + 1800), [("p".to_string(), stop)]);
}

/// SPEC-0386 AK-29 (rules): a nearly full disk stops what starts and what runs, once, and leaves alone
/// what ends already or is not checked yet.
#[test]
fn a_nearly_full_disk_stops_starting_and_running_ones() {
    let dir = tempfile::tempdir().unwrap();
    let mut m = Meter::default();
    let mut w = server(dir.path(), limits());
    assert!(w.stop_for_disk().is_empty());
    w.start(ask("a", "ann"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.start(ask("b", "bob"), &passed(), Some(&mut m), NOW)
        .unwrap();
    assert!(w.running("a", NOW));
    assert_eq!(w.stop_for_disk(), ["a", "b"]);
    assert_eq!(w.state("a"), State::Stopping(Cause::Disk));
    assert_eq!(w.state("b"), State::Stopping(Cause::Disk));
    assert!(w.stop_for_disk().is_empty());
    // A server that starts again checks or removes them first.
    let mut next = Workspaces::open(dir.path().join("running.json"), limits(), "1.0", NOW);
    assert!(next.stop_for_disk().is_empty());
}

/// SPEC-0386 AK-27 (rules): the budget warns at 80 % and stops at 100 %, whoever uses it; use that
/// cannot be recorded stops everything.
#[test]
fn a_used_up_budget_or_a_silent_meter_stops() {
    let mut tight = limits();
    tight.budgets.vcpu_hours_per_person = Some(1);
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    let mut w = running_one(dir.path(), tight, &mut m);
    w.start(ask("q", "bob"), &passed(), Some(&mut m), NOW + 1700)
        .unwrap();
    w.observe("p", Sign::Input(Role::Runner), NOW + 1400);
    assert_eq!(due(&mut w, &mut m, NOW + 1439), []);
    let ada = Scope::Person("ada".into());
    let warning = Action::Warning(ada.clone(), crate::budget::Resource::Vcpu);
    assert_eq!(due(&mut w, &mut m, NOW + 1440), [warning]);
    assert_eq!(due(&mut w, &mut m, NOW + 1799), []);
    let stops = w.tick(Some(&mut m), NOW + 1800);
    assert!(
        matches!(&stops[..], [(p, Action::Stop(Cause::Budget(b)))] if p == "p" && b.scope == ada),
        "{stops:?}"
    );
    // A clock set back by a month does not give the budget again.
    let back = NOW - 31 * 86_400;
    let again = w.start(ask("r", "ada"), &passed(), Some(&mut m), back);
    assert!(matches!(again, Err(Refusal::Budget(_))), "{again:?}");
    let silent = [("q".to_string(), Action::Stop(Cause::Meter))];
    assert_eq!(w.tick(None, NOW + 1860), silent);

    // A list that cannot be written is the same as a meter that cannot.
    let (dir, mut m) = (tempfile::tempdir().unwrap(), Meter::default());
    let mut w = running_one(dir.path(), limits(), &mut m);
    std::fs::create_dir(dir.path().join("running.json.new")).unwrap();
    assert_eq!(due(&mut w, &mut m, NOW + 60), [Action::Stop(Cause::Meter)]);
}

/// Behaviour 48: project code may run from the moment a start is listed until its container is known to
/// be gone, and in every project while nobody knows what ran.
#[test]
fn a_workspace_may_be_there_until_it_is_known_to_be_gone() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    assert!(!w.may_be_there("p"));
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    assert_eq!(on_disk(dir.path())[0].engine, "/run/docker.sock");
    assert!(w.may_be_there("p") && !w.may_be_there("q"));
    assert!(w.running("p", NOW) && w.may_be_there("p"));
    assert!(w.stop("p", Cause::Disk) && w.may_be_there("p"));
    w.unreachable("p", "no answer");
    assert!(matches!(w.state("p"), State::Failed(_)) && w.may_be_there("p"));

    // The next server knows it from the list, and one whose list is damaged knows nothing.
    let file = dir.path().join("running.json");
    let next = Workspaces::open(file.clone(), limits(), "", NOW);
    assert!(next.may_be_there("p") && !next.may_be_there("q"));
    w.gone("p", None, Some(&mut m), NOW).unwrap();
    assert!(!w.may_be_there("p"));
    let mut next = Workspaces::open(file.clone(), limits(), "", NOW);
    next.unlisted();
    assert!(next.may_be_there("p") && next.may_be_there("q"));
    next.cleared().unwrap();
    assert!(!next.may_be_there("p"));
    std::fs::write(&file, "{").unwrap();
    assert!(Workspaces::open(file, limits(), "", NOW).may_be_there("q"));
}

fn agent<'a>(id: &'a str, person: &'a str) -> AgentAsk<'a> {
    AgentAsk {
        project: "p",
        person,
        id,
        agent: "claude",
        vcpus: 1,
        memory_mib: 1024,
    }
}

/// SPEC-0386 AK-35 (behaviours 67c, 67i, 67j): an agent needs its running workspace, a place and a budget,
/// is listed before it is made, and is charged beside the workspace to who started it.
#[test]
fn an_agent_has_a_place_and_is_charged() {
    let dir = tempfile::tempdir().unwrap();
    let (mut w, mut m) = (server(dir.path(), limits()), Meter::default());
    let file = dir.path().join("running.json");
    let none = w.agent_start(agent("1", "bob"), Some(&mut m), NOW);
    assert_eq!(none, Err(AgentRefusal::NoWorkspace));
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    let early = w.agent_start(agent("1", "bob"), Some(&mut m), NOW);
    assert_eq!(early, Err(AgentRefusal::NoWorkspace), "it only starts");
    w.running("p", NOW);
    assert_eq!(
        w.agent_start(agent("1", "bob"), None, NOW),
        Err(AgentRefusal::Meter)
    );
    w.agent_start(agent("1", "bob"), Some(&mut m), NOW).unwrap();
    w.agent_start(agent("2", "ada"), Some(&mut m), NOW).unwrap();
    assert_eq!(running::load(&file, NOW).unwrap().agents.len(), 2);
    let third = w.agent_start(agent("3", "eve"), Some(&mut m), NOW);
    assert_eq!(third, Err(AgentRefusal::MaxAgents(2)));

    // A list that cannot be written lists nobody.
    w.agent_gone("2", Some(&mut m), NOW).unwrap();
    std::fs::create_dir(dir.path().join("running.json.new")).unwrap();
    let unwritten = w.agent_start(agent("2", "ada"), Some(&mut m), NOW);
    assert!(matches!(unwritten, Err(AgentRefusal::List(_))));
    std::fs::remove_dir(dir.path().join("running.json.new")).unwrap();
    assert_eq!(w.agents().len(), 1);

    assert!(w.tick(Some(&mut m), NOW + 60).is_empty());
    w.agent_gone("1", Some(&mut m), NOW + 3600).unwrap();
    assert!(running::load(&file, u64::MAX).unwrap().agents.is_empty());
    w.stop("p", Cause::Shutdown);
    assert_eq!(
        w.agent_start(agent("4", "bob"), Some(&mut m), NOW),
        Err(AgentRefusal::NoWorkspace)
    );
    w.gone("p", None, Some(&mut m), NOW + 3600).unwrap();
    assert_eq!(
        m.statement(1, None)[..2],
        [
            "ada p: 2.000 vCPU-hours, 4.000 GiB-hours",
            "bob p: 1.000 vCPU-hours, 1.000 GiB-hours"
        ]
    );
}

/// SPEC-0386 AK-35 (behaviours 67i, 67j): a used-up budget of who started it, use that cannot be recorded and 12
/// hours end an agent; only one that works keeps the workspace awake.
#[test]
fn an_agent_ends_and_keeps_awake_by_the_rules() {
    let dir = tempfile::tempdir().unwrap();
    let mut wide = limits();
    wide.budgets.vcpu_hours_per_person = Some(24);
    wide.max_hours = 48;
    wide.idle_minutes = 13 * 60;
    let (mut w, mut m) = (server(dir.path(), wide), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.running("p", NOW);
    w.agent_start(agent("1", "bob"), Some(&mut m), NOW).unwrap();
    let ends = |all: Vec<(String, Action)>| {
        let mut all = all.into_iter();
        all.find_map(|(p, a)| match a {
            Action::EndAgent(id, cause) => Some((p, id, cause)),
            _ => None,
        })
    };
    assert_eq!(ends(w.tick(Some(&mut m), NOW + 11 * 3600)), None);
    let (project, id, cause) = ends(w.tick(Some(&mut m), NOW + 12 * 3600)).unwrap();
    assert_eq!((project.as_str(), id.as_str()), ("p", "1"));
    assert_eq!(cause, Cause::Suspend(SuspendReason::MaxRuntime));
    let (_, _, cause) = ends(w.tick(None, NOW + 60)).unwrap();
    assert_eq!(cause, Cause::Meter);

    let dir = tempfile::tempdir().unwrap();
    let mut tight = limits();
    tight.budgets.vcpu_hours_per_person = Some(1);
    let (mut w, mut m) = (server(dir.path(), tight), Meter::default());
    w.start(ask("p", "ada"), &passed(), Some(&mut m), NOW)
        .unwrap();
    w.running("p", NOW);
    let big = AgentAsk {
        vcpus: 8,
        ..agent("1", "bob")
    };
    w.agent_start(big, Some(&mut m), NOW).unwrap();
    let (_, _, cause) = ends(w.tick(Some(&mut m), NOW + 600)).unwrap();
    assert!(matches!(cause, Cause::Budget(_)));
    let again = w.agent_start(agent("2", "bob"), Some(&mut m), NOW + 600);
    assert!(matches!(again, Err(AgentRefusal::Budget(_))));

    let before = w.ends("p").unwrap();
    w.observe("p", Sign::Other, NOW + 660);
    assert_eq!(w.ends("p").unwrap(), before);
    w.observe("p", Sign::Agent, NOW + 660);
    assert!(w.ends("p").unwrap().1 > before.1);
}
