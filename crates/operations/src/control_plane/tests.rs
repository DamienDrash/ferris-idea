use super::*;

/// A fake driver that records calls and, like a real one, refuses another organisation's snapshot.
#[derive(Default)]
struct Fake {
    next: u64,
    snapshots: BTreeMap<SnapshotId, OrgId>,
    vms: BTreeMap<VmId, (OrgId, bool)>,
    calls: Vec<String>,
    fail_reseed: bool,
}

impl Fake {
    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

impl VmDriver for Fake {
    fn boot_fresh(&mut self, org: &OrgId, image: &str, _: u64, _: u64) -> Result<VmId, String> {
        let vm = VmId(self.id());
        self.vms.insert(vm, (org.clone(), true));
        self.calls.push(format!("boot {org} {image}"));
        Ok(vm)
    }
    fn mark_warm(&mut self, vm: VmId) -> Result<SnapshotId, String> {
        let s = SnapshotId(self.id());
        self.snapshots.insert(s, self.vms[&vm].0.clone());
        self.calls.push("warm".into());
        Ok(s)
    }
    fn snapshot(&mut self, vm: VmId) -> Result<SnapshotId, String> {
        let s = SnapshotId(self.id());
        self.snapshots.insert(s, self.vms[&vm].0.clone());
        self.calls.push("snapshot".into());
        Ok(s)
    }
    fn restore(&mut self, org: &OrgId, snapshot: SnapshotId) -> Result<VmId, String> {
        if self.snapshots.get(&snapshot) != Some(org) {
            return Err("snapshot of another organisation".into());
        }
        let vm = VmId(self.id());
        self.vms.insert(vm, (org.clone(), false));
        self.calls.push(format!("restore {org}"));
        Ok(vm)
    }
    fn reseed(&mut self, vm: VmId) -> Result<(), String> {
        self.calls.push("reseed".into());
        if self.fail_reseed {
            return Err("no".into());
        }
        self.vms.get_mut(&vm).expect("vm").1 = true;
        Ok(())
    }
    fn stop(&mut self, vm: VmId) -> Result<(), String> {
        self.calls.push("stop".into());
        self.vms.remove(&vm);
        Ok(())
    }
    fn destroy(&mut self, vm: VmId) -> Result<(), String> {
        self.calls.push("destroy".into());
        self.vms.remove(&vm);
        Ok(())
    }
}

fn org(id: &str) -> OrgId {
    OrgId::parse(id).expect("id")
}

fn want(o: &str, person: &str, image: &str) -> Desired {
    Desired {
        org: org(o),
        person: person.into(),
        image: image.into(),
        vcpus: 2,
        mem_mib: 4096,
        running: true,
    }
}

fn plane() -> ControlPlane<Fake> {
    let mut cp = ControlPlane::new(Fake::default(), 30, 12);
    let b = Budgets {
        vcpu_hours: Some(100),
        vcpu_hours_per_person: Some(1),
        ..Budgets::default()
    };
    cp.set_budgets(org("acme"), b);
    cp.set_budgets(org("other"), b);
    cp
}

fn name(s: &str) -> String {
    s.to_owned()
}

/// SPEC-0386 AK-10: warm snapshots stay with their organisation and every restore is reseeded.
#[test]
fn warm_snapshots_are_per_organisation_and_reseeded() {
    let mut cp = plane();
    cp.desire("a1", want("acme", "ann", "sha256:base"));
    assert_eq!(cp.reconcile(0), [Action::BootedFresh(name("a1"))]);
    cp.desire("a2", want("acme", "bob", "sha256:base"));
    cp.desire("o1", want("other", "oz", "sha256:base"));
    assert_eq!(
        cp.reconcile(10),
        [
            Action::RestoredWarm(name("a2")),
            Action::BootedFresh(name("o1"))
        ]
    );
    let calls = &cp.driver().calls;
    let restore = calls
        .iter()
        .position(|c| c == "restore acme")
        .expect("restored");
    assert_eq!(
        calls[restore + 1],
        "reseed",
        "reseeded before it runs: {calls:?}"
    );
    assert!(
        calls.contains(&"boot other sha256:base".to_string()),
        "another organisation boots fresh: {calls:?}"
    );
    assert!(cp.driver().vms.values().all(|(_, seeded)| *seeded));

    cp.desire("a3", want("acme", "cid", "sha256:patched"));
    cp.desire("a4", want("acme", "dan", "sha256:base"));
    let later = cp.reconcile(WARM_TTL + 1);
    assert!(
        later.contains(&Action::BootedFresh(name("a3"))),
        "a new digest boots fresh: {later:?}"
    );
    assert!(
        later.contains(&Action::BootedFresh(name("a4"))),
        "an expired snapshot is not used: {later:?}"
    );
    assert!(
        !later.iter().any(|a| matches!(a, Action::RestoredWarm(_))),
        "{later:?}"
    );
}

/// SPEC-0386 AK-10: a failed reseed never lets a restored VM run.
#[test]
fn a_failed_reseed_destroys_the_vm() {
    let mut cp = plane();
    cp.desire("a1", want("acme", "ann", "sha256:base"));
    cp.reconcile(0);
    cp.driver.fail_reseed = true;
    cp.desire("a2", want("acme", "bob", "sha256:base"));
    assert_eq!(cp.reconcile(1), [Action::ReseedFailed(name("a2"))]);
    assert!(
        cp.driver()
            .calls
            .ends_with(&["reseed".into(), "destroy".into()])
    );
    cp.driver.fail_reseed = false;
    assert_eq!(
        cp.reconcile(2),
        [Action::BootedFresh(name("a2"))],
        "the warm snapshot is dropped"
    );
}

/// SPEC-0386 AK-10: no budget, an exhausted budget and idleness.
#[test]
fn budgets_and_idleness_suspend_and_work_resumes() {
    let mut cp = plane();
    cp.desire("n1", want("nobudget", "ann", "sha256:base"));
    let refused = cp.reconcile(0);
    assert!(
        matches!(&refused[..], [Action::Refused(_, why)] if why.starts_with("budget:")),
        "{refused:?}"
    );

    cp.desire("a1", want("acme", "ann", "sha256:base"));
    cp.reconcile(0);
    // 2 vCPUs: ann's 1 vCPU-hour is used up after 30 minutes.
    for minute in 1..=30 {
        cp.observe("a1", Activity::Input, minute * 60);
        cp.meter(60, minute * 60);
    }
    let suspended = cp.reconcile(1800);
    assert_eq!(
        suspended,
        [
            Action::Suspended(name("a1"), Why::Budget),
            Action::Refused(
                name("n1"),
                "budget: the organisation has no compute budget".into()
            )
        ]
    );
    cp.desire("a1", want("acme", "ann", "sha256:base"));
    let again = cp.reconcile(1801);
    assert!(
        matches!(&again[0], Action::Refused(n, why) if n == "a1" && why.starts_with("budget: ann's")),
        "{again:?}"
    );

    cp.desire("b1", want("acme", "bob", "sha256:base"));
    cp.reconcile(2000);
    cp.observe("b1", Activity::Heartbeat, 3000);
    let idle = cp.reconcile(2000 + 30 * 60);
    assert!(
        idle.contains(&Action::Suspended(
            name("b1"),
            Why::Idle(SuspendReason::Idle)
        )),
        "{idle:?}"
    );
    cp.desire("b1", want("acme", "bob", "sha256:base"));
    let resumed = cp.reconcile(4000);
    assert!(
        resumed.contains(&Action::Resumed(name("b1"))),
        "{resumed:?}"
    );
}
