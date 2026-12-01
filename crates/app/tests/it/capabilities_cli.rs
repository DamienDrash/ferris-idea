//! `SPEC-0361` AK-7: `ferris-idea capabilities [--json] [<domain> | <id>]` prints the capability
//! registry without a workspace.

use std::process::{Command, Output};

use serde_json::Value;

fn ferris_idea(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .args(args)
        .env("FERRIS_IDEA_NO_TAKEOVER", "1")
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).unwrap()
}

#[test]
fn capabilities_lists_filters_and_describes() {
    // One line per capability: id, version, access, rights.
    let all = stdout(&ferris_idea(&["capabilities"]));
    let read = all
        .lines()
        .find(|l| l.starts_with("workspace.read_file\t"))
        .expect("read_file is listed");
    let cells: Vec<&str> = read.split('\t').collect();
    assert_eq!(cells.len(), 4, "{read}");
    assert!(
        cells[1].ends_with(".0") && cells[2] == "read" && cells[3] == "-",
        "{read}"
    );
    assert!(all.lines().count() > 300);
    let mut sorted: Vec<&str> = all.lines().collect();
    sorted.sort_unstable();
    assert_eq!(sorted, all.lines().collect::<Vec<_>>());

    // A domain keeps its capabilities; --json answers what the MCP tool does.
    let git = stdout(&ferris_idea(&["capabilities", "git"]));
    assert!(git.lines().all(|l| l.starts_with("git.")) && git.lines().count() > 5);
    let json: Value =
        serde_json::from_str(&stdout(&ferris_idea(&["capabilities", "--json", "git"]))).unwrap();
    assert_eq!(json["count"].as_u64(), Some(git.lines().count() as u64));

    // One capability, by id or tool name, with its schemas.
    let one: Value =
        serde_json::from_str(&stdout(&ferris_idea(&["capabilities", "create_file"]))).unwrap();
    assert_eq!(one["id"], "workspace.create_file");
    assert_eq!(one["input"]["type"], "object");
    assert!(
        one["rights"]
            .as_array()
            .unwrap()
            .contains(&Value::from("write"))
    );

    // An unknown name exits with 2 and lists the domains.
    let unknown = ferris_idea(&["capabilities", "nowhere"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("workspace"));
}
