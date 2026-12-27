//! `SPEC-0386` AK-19, the search: what the server reads for one never lies outside the project, whatever a
//! program puts in a file's or folder's place meanwhile, and a pipe or an endless file holds nothing up.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ferris_idea_session::{Backend, BackendConfig, ClientSession, Right, RpcError, in_process};
use serde_json::{Value, json};

/// In every file outside, as a definition and as text.
const OUTSIDE: &str = "marker_of_the_outside";

/// A project `p` beside a folder `outside`, and a viewer's session on the project.
fn beside(tag: &str) -> (PathBuf, ClientSession) {
    let dir = std::env::temp_dir().join(format!("idc-beneath-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (folder, text) in [("p/sub", "inside"), ("outside", OUTSIDE)] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(dir.join(folder).join("a.rs"), format!("fn {text}() {{}}\n")).unwrap();
    }
    std::fs::write(dir.join("outside/only_outside.rs"), "").unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    std::fs::write(dir.join("p/one.rs"), "fn inside() {}\n").unwrap();
    let backend = Backend::new(BackendConfig {
        rights: vec![Right::View],
        ..BackendConfig::default()
    });
    ferris_idea_host::bind_without_programs(&backend);
    let (window, server) = in_process();
    std::thread::spawn(move || backend.serve(server));
    let project = dir.join("p").display().to_string();
    let session = ClientSession::open(window, &project, "t", "h", None).unwrap();
    (dir, session)
}

fn call(s: &ClientSession, method: &str, params: Value) -> Result<Value, RpcError> {
    s.call_within(method, params, Duration::from_secs(60))
}

/// Puts `with` in the place of `at` and back, over and over, until `stop`.
fn swap(at: &Path, with: &Path, stop: &AtomicBool) {
    let (real, link) = (at.with_extension("real"), at.with_extension("link"));
    symlink(with, &link).unwrap();
    let mv = |a: &Path, b: &Path| std::fs::rename(a, b).unwrap();
    while !stop.load(Ordering::Relaxed) {
        mv(at, &real);
        mv(&link, at);
        std::thread::yield_now();
        mv(at, &link);
        mv(&real, at);
    }
}

#[test]
fn a_swapped_file_or_folder_never_brings_the_outside_into_a_search() {
    let (dir, s) = beside("swap");
    let (p, outside) = (dir.join("p"), dir.join("outside"));
    // More to read, so that there is time between the listing and the reading.
    for n in 0..200 {
        std::fs::write(p.join(format!("n{n:03}.rs")), "fn nothing() {}\n").unwrap();
    }
    let stop = AtomicBool::new(false);
    std::thread::scope(|t| {
        t.spawn(|| swap(&p.join("one.rs"), &outside.join("a.rs"), &stop));
        t.spawn(|| swap(&p.join("sub"), &outside, &stop));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut inside = 0;
            for i in 0..400 {
                let all = json!(["files", "classes", "symbols", "text"]);
                let (method, params) = match i % 4 {
                    0 => ("search.text", json!({"query": OUTSIDE})),
                    1 => ("search.text", json!({"query": "inside"})),
                    2 => (
                        "search.everywhere",
                        json!({"query": OUTSIDE, "categories": all}),
                    ),
                    _ => ("search.files", json!({"query": "only_outside"})),
                };
                let found = call(&s, method, params).unwrap();
                assert!(!found.to_string().contains(OUTSIDE), "{method} {found}");
                assert!(
                    !found.to_string().contains("only_outside"),
                    "{method} {found}"
                );
                inside += found["matches"].as_u64().unwrap_or(0);
                let excerpt = call(&s, "search.excerpt", json!({"path": "one.rs"}));
                let excerpt = excerpt.map(|v| v.to_string()).unwrap_or_default();
                assert!(!excerpt.contains(OUTSIDE), "{excerpt}");
            }
            // It was a race: the files were also found.
            assert!(inside > 0);
        }));
        stop.store(true, Ordering::Relaxed);
        if let Err(e) = result {
            std::panic::resume_unwind(e);
        }
    });
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn links_inside_are_read_and_pipes_and_endless_files_hold_nothing_up() {
    let (dir, s) = beside("pipe");
    let p = dir.join("p");
    symlink("sub/a.rs", p.join("inner.rs")).unwrap();
    symlink("../outside/a.rs", p.join("outer.rs")).unwrap();
    let excerpt = |path: &str| call(&s, "search.excerpt", json!({ "path": path }));
    assert!(excerpt("inner.rs").unwrap().to_string().contains("inside"));
    assert!(excerpt("outer.rs").is_err());

    // Pipes with the names of what a search reads beside the sources, and a source file of 1 TB.
    std::fs::create_dir_all(p.join(".git")).unwrap();
    std::fs::create_dir_all(p.join(".idea")).unwrap();
    for pipe in [
        "pipe.rs",
        ".gitignore",
        "sub/.gitignore",
        ".git/index",
        ".idea/.name",
        ".idea/modules.xml",
    ] {
        let made = Command::new("mkfifo").arg(p.join(pipe)).status().unwrap();
        assert!(made.success());
    }
    let big = std::fs::File::create(p.join("big.rs")).unwrap();
    big.set_len(1 << 40).unwrap();
    let since = Instant::now();
    let found = call(&s, "search.text", json!({"query": "inside"})).unwrap();
    assert_eq!(found["matches"], 2, "{found}");
    let all = json!(["files", "classes", "symbols", "text"]);
    let query = json!({"query": "inside", "categories": all});
    let found = call(&s, "search.everywhere", query).unwrap();
    assert_eq!(found["symbols"].as_array().unwrap().len(), 2, "{found}");
    assert!(excerpt("pipe.rs").is_err() && excerpt("big.rs").is_err());
    let named = json!({"query": "inside", "files": ["pipe.rs", "big.rs", "one.rs"]});
    assert_eq!(call(&s, "search.text", named).unwrap()["matches"], 1);
    assert!(
        since.elapsed() < Duration::from_secs(20),
        "{:?}",
        since.elapsed()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
