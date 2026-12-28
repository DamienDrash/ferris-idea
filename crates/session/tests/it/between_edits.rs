//! `SPEC-0318` v14 behaviour 50 (AK-29): while files of the project are changed in one step, no
//! document is, and an edit that was on its way is neither lost nor written over the new file.

use std::sync::mpsc;
use std::time::Duration;

use ferris_idea_session::{Backend, BackendConfig, ClientSession, Op, Right, in_process};

const SLOW: Duration = Duration::from_secs(20);

#[test]
fn an_edit_on_its_way_waits_and_lands_in_the_new_text() {
    let dir = std::env::temp_dir().join(format!("idc-between-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let file = dir.join("p/a.txt");
    std::fs::write(&file, "main\nend\n").unwrap();
    std::fs::write(dir.join("p/b.txt"), "b\n").unwrap();
    let backend = Backend::new(BackendConfig {
        state_dir: Some(dir.join("state")),
        peer: "test:window".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    let (window, server) = in_process();
    let b = backend.clone();
    std::thread::spawn(move || b.serve(server));
    let folder = dir.join("p").display().to_string();
    let mut s = ClientSession::open(window, &folder, "test", "testhost", None).unwrap();
    let new = |text: &str| Op {
        at: 0,
        delete: 0,
        insert: text.into(),
    };
    s.open_doc("a.txt").unwrap();
    s.open_doc("b.txt").unwrap();
    s.edit("b.txt", &[new("new ")]).unwrap();
    assert!(s.settle(SLOW));

    let (begin, begun) = mpsc::channel();
    let (taken, answered) = mpsc::channel();
    let typing = std::thread::spawn(move || {
        begun.recv().unwrap();
        s.edit("a.txt", &[new("typed ")]).unwrap();
        assert!(s.settle(SLOW));
        taken.send(()).unwrap();
        s
    });
    let unsaved = backend.between_edits(|unsaved| {
        begin.send(()).unwrap();
        let early = answered.recv_timeout(Duration::from_millis(400));
        assert!(early.is_err(), "the edit did not wait");
        std::fs::write(&file, "main\nend other\n").unwrap();
        unsaved.iter().cloned().collect::<Vec<_>>()
    });
    assert_eq!(unsaved.unwrap(), [dir.join("p/b.txt")]);
    let _s = typing.join().unwrap();
    let doc = backend.document("a.txt").unwrap();
    assert_eq!(doc.text, "typed main\nend other\n");
    assert!(doc.modified);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "main\nend other\n");
    let kept = backend.document("b.txt").unwrap();
    assert_eq!((kept.text.as_str(), kept.modified), ("new b\n", true));
    std::fs::remove_dir_all(&dir).unwrap();
}
