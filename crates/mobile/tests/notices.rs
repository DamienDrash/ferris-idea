//! The host's notices and a file's problems on the phone (`SPEC-0326` v10 AK-57 and AK-58). Not on
//! Android: the host functions are not built for it.
#![cfg(all(unix, not(target_os = "android")))]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_mobile::{MobileCore, ProblemSeverity, RemoteProject};
use ferris_idea_session::Right;

fn opened(
    with_host_functions: bool,
    grant: &[Right],
) -> (Host, Arc<MobileCore>, Arc<RemoteProject>) {
    let host = start_host_with(HostSetup {
        grant: grant.to_vec(),
        bind: Box::new(move |b| {
            if with_host_functions {
                ferris_idea_host::bind(
                    b,
                    ferris_idea_host::HostOptions {
                        language_servers: false,
                        poll: Duration::from_millis(200),
                        ..ferris_idea_host::HostOptions::default()
                    },
                );
            }
        }),
        ..HostSetup::default()
    });
    std::fs::write(
        host.project.join("tool.py"),
        "import os\n\n\ndef f():\n    try:\n        pass\n    except:\n        pass\n",
    )
    .unwrap();
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    (host, core, project)
}

#[test]
fn ak57_the_phone_reads_the_hosts_notices_after_a_number() {
    let (host, _core, project) = opened(false, &[Right::View]);
    // Pairing itself may have posted one already.
    let before = project.notices(0).unwrap().last().map_or(0, |n| n.seq);
    host.backend
        .post_notice("run", "Run tests ended with 0", None);
    host.backend
        .post_notice("git", "Push failed", Some("rejected: fetch first"));
    let all = project.notices(before).unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(
        (
            all[0].kind.as_str(),
            all[0].title.as_str(),
            all[0].detail.as_deref()
        ),
        ("run", "Run tests ended with 0", None)
    );
    assert_eq!(
        (all[1].kind.as_str(), all[1].detail.as_deref()),
        ("git", Some("rejected: fetch first"))
    );
    assert!(all[1].seq > all[0].seq && all[0].time_ms > 0);

    // Only what came after the last one the phone has seen.
    let newer = project.notices(all[1].seq).unwrap();
    assert!(newer.is_empty(), "{newer:?}");
    host.backend
        .post_notice("device", "Device revoked: ab12", None);
    let newer = project.notices(all[1].seq).unwrap();
    assert_eq!(newer.len(), 1);
    assert_eq!(newer[0].title, "Device revoked: ab12");
}

#[test]
fn ak58_the_open_file_shows_the_hosts_problems() {
    // `view` is enough to read the problems; `edit` only for the change below.
    let (_host, _core, viewer) = opened(true, &[Right::View]);
    let read_only = Arc::clone(&viewer).open_editor("tool.py".into()).unwrap();
    assert!(
        read_only
            .problems()
            .unwrap()
            .items
            .iter()
            .any(|p| p.line == 7)
    );

    let (_host, _core, project) = opened(true, &[Right::View, Right::Edit]);
    let editor = Arc::clone(&project).open_editor("tool.py".into()).unwrap();
    let problems = editor.problems().unwrap();
    let bare = problems
        .items
        .iter()
        .find(|p| p.line == 7)
        .unwrap_or_else(|| panic!("the bare except on line 7: {problems:?}"));
    assert_eq!((bare.column, bare.severity), (5, ProblemSeverity::Weak));
    assert!(bare.message.contains("except"), "{bare:?}");
    assert!(
        problems
            .items
            .iter()
            .all(|p| p.source == "Ferris IDEA" && p.column >= 1),
        "{problems:?}"
    );
    let rank = |s: ProblemSeverity| s as u8;
    assert!(
        problems
            .items
            .windows(2)
            .all(|w| rank(w[0].severity) <= rank(w[1].severity)),
        "worst first: {problems:?}"
    );
    // The problems follow the phone's unsaved text, the document the host holds.
    editor
        .set_text("import os\n\nprint(os.name)\n".into())
        .unwrap();
    let after = editor.problems().unwrap();
    assert!(
        after.items.iter().all(|p| p.line != 7),
        "fixed in the open document: {after:?}"
    );
}

#[test]
fn ak58_a_host_without_language_functions_has_no_problems_and_says_why() {
    let (_host, _core, project) = opened(false, &[Right::View]);
    let editor = Arc::clone(&project).open_editor("tool.py".into()).unwrap();
    let problems = editor.problems().unwrap();
    assert!(problems.items.is_empty(), "{problems:?}");
    assert!(problems.server.is_some(), "{problems:?}");
    // The connection is still fine afterwards.
    assert!(project.notices(0).is_ok());
}
