//! Settings › Tools › Permissions & Access (`SPEC-0388` v1.6 behaviours 54 to 64, AK-9): the rights
//! of the agents in every project side by side, taken back by the mouse alone and by keys alone,
//! never by a program. Every file is a throwaway one.

#![cfg(target_os = "macos")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ferris_idea_core::{GRANT_FILE, Grant, load_agent_permissions};
use ferris_idea_uidriver::tree::{Effect, Reserved};
use ferris_idea_workbench::project_windows::RecentProjectsFile;
use ferris_idea_workbench::semantics;
use ferris_idea_workbench::settings_model::Page;
use gpui::{TestAppContext, VisualTestContext};

use super::ai_assistant_handtests::{click, keys, settings};
use super::pair_device_window::{CHILD, in_a_child};
use super::settings_ai_buttons::{Bench, dialog, focused, shown};

const UNDO: &str = "settings-undo";
const WITHDRAW: &str = "settings-withdraw-all";
const KEEP: &str = "settings-withdraw-keep";

struct Table<'a> {
    base: PathBuf,
    bench: Bench,
    cx: &'a mut VisualTestContext,
}

impl Drop for Table<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn entry(path: &Path, rights: &str) -> String {
    format!("[[workspace]]\npath = {path:?}\nallow = [{rights}]\n\n")
}

impl<'a> Table<'a> {
    /// The page over the project `ws` with the rights `run` and `write`, and the `others`.
    fn new(tag: &str, others: &[(&str, &str)], cx: &'a mut TestAppContext) -> Self {
        let recent = std::env::temp_dir().join(format!("ferris-idea-{tag}-{}", std::process::id()));
        cx.update(|cx| cx.set_global(RecentProjectsFile(recent.join("settings/recent.json"))));
        let (base, bench, cx) = dialog(tag, Page::Appearance, cx);
        let mut text = format!("# mine\n{}", entry(&base.join("ws"), r#""run", "write""#));
        for (name, rights) in others {
            std::fs::create_dir_all(base.join(name)).unwrap();
            text.push_str(&entry(&base.join(name), rights));
        }
        std::fs::write(base.join("settings").join(GRANT_FILE), text).unwrap();
        bench.update_in(cx, |b, window, cx| {
            b.open_settings(Page::AgentRights, window, cx)
        });
        let t = Table { base, bench, cx };
        focused(t.cx);
        t
    }

    fn held(&self, project: &str) -> BTreeSet<Grant> {
        let file = self.base.join("settings").join(GRANT_FILE);
        load_agent_permissions(&file, &self.base.join(project)).allow
    }

    /// The names of the nodes whose test ids start with `prefix`, with the rest of the id.
    fn names(&mut self, prefix: &str) -> Vec<(String, String)> {
        focused(self.cx);
        self.cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).unwrap();
            tree.iter()
                .filter_map(|n| {
                    let rest = n.test_id()?.strip_prefix(prefix)?;
                    Some((rest.to_owned(), n.name()?.to_owned()))
                })
                .collect()
        })
    }

    fn name(&mut self, id: &str) -> String {
        let all = self.names(id);
        let found = all.iter().find(|(rest, _)| rest.is_empty());
        found.unwrap_or_else(|| panic!("no {id}")).1.clone()
    }

    fn status(&mut self) -> String {
        settings(&self.bench, self.cx).read_with(self.cx, |v, cx| v.status_text(cx).0)
    }

    /// Tab until `id` has the keys.
    fn tab_to(&mut self, id: &str) {
        for _ in 0..12 {
            if focused(self.cx) == id {
                return;
            }
            keys(self.cx, "tab");
        }
        panic!("Tab never reaches {id}, but {}", focused(self.cx));
    }
}

/// Behaviours 54 to 58: three projects side by side, plain names, the counts of the file; a code
/// word is never a name.
#[gpui::test]
fn three_projects_side_by_side(cx: &mut TestAppContext) {
    let others = [("shop", r#""trust", "remote", "run""#), ("old", "")];
    let mut t = Table::new("rights-three", &others, cx);
    assert_eq!(t.name("settings-rights-count-0"), "ws, 2 of 21 granted");
    assert_eq!(t.name("settings-rights-count-1"), "shop, 3 of 21 granted");
    assert_eq!(t.name("settings-rights-count-2"), "old, 0 of 21 granted");
    assert_eq!(t.name("rights-cell-write-0"), "Change files, ws, granted");
    assert_eq!(
        t.name("rights-cell-write-1"),
        "Change files, shop, not granted"
    );
    let labels: Vec<_> = (t.names("settings-rights-").into_iter())
        .filter(|(id, _)| id.ends_with("-label"))
        .collect();
    assert_eq!(labels.len(), Grant::ALL.len());
    let mut all = t.names("settings-rights-");
    all.extend(t.names("rights-cell-"));
    assert!(all.len() > 60, "{}", all.len());
    for (id, name) in all {
        assert!(Grant::ALL.iter().all(|g| g.name() != name), "{id}: {name}");
    }
    // Eleven rights expose more; the sign has a name.
    let signs = t.names("settings-rights-");
    let signs: Vec<_> = signs
        .iter()
        .filter(|(id, _)| id.ends_with("-sign"))
        .collect();
    assert_eq!(signs.len(), 11);
    assert!(signs.iter().all(|(_, name)| name == "Lowers security"));
    // No project without a right offers to withdraw.
    assert!(shown(t.cx, "settings-rights-all-1").is_some());
    assert!(shown(t.cx, "settings-rights-all-2").is_none());
}

/// Behaviours 58 and 60 by the mouse alone.
#[gpui::test]
fn rights_are_withdrawn_by_the_mouse(cx: &mut TestAppContext) {
    let mut t = Table::new("rights-mouse", &[("shop", r#""run", "ssh""#)], cx);
    let own = (Some(vec![Effect::Trust]), Some(Reserved::Settings));
    for id in ["rights-cell-write-0", "settings-rights-all-0"] {
        assert_eq!(shown(t.cx, id).expect(id), own, "{id}");
    }
    click(t.cx, "rights-cell-write-0");
    assert_eq!(t.held("ws"), [Grant::Run].into());
    assert_eq!(t.name("settings-rights-count-0"), "ws, 1 of 21 granted");
    let said = "“Change files” withdrawn from agents in ws, saved in agent-permissions.toml";
    assert_eq!(t.status(), said);
    assert_eq!(shown(t.cx, UNDO).expect("Undo"), own);
    click(t.cx, UNDO);
    assert_eq!(t.held("ws"), [Grant::Run, Grant::Write].into());
    assert_eq!(t.status(), "“Change files” given back to agents in ws");

    // Not granted: a click grants nothing and says where rights are granted.
    click(t.cx, "rights-cell-ui-0");
    assert_eq!(t.held("ws"), [Grant::Run, Grant::Write].into());
    assert!(t.status().contains("where an agent asks for it"));

    // All of one project, asked first.
    click(t.cx, "settings-rights-all-1");
    assert_eq!(t.status(), "Withdraw 2 rights of agents in shop?");
    assert_eq!(t.held("shop").len(), 2);
    click(t.cx, KEEP);
    assert_eq!(t.held("shop").len(), 2);
    click(t.cx, "settings-rights-all-1");
    assert_eq!(shown(t.cx, WITHDRAW).expect("Withdraw"), own);
    click(t.cx, WITHDRAW);
    assert!(t.held("shop").is_empty());
    assert_eq!(t.held("ws").len(), 2, "the other project keeps its rights");
    // A right given anew in between stays, and Undo gives back what was taken.
    let file = t.base.join("settings").join(GRANT_FILE);
    ferris_idea_core::add_grant(&file, &t.base.join("shop"), Grant::Http).unwrap();
    click(t.cx, UNDO);
    let all = [Grant::Run, Grant::Ssh, Grant::Http];
    assert_eq!(t.held("shop"), all.into());
    assert!(std::fs::read_to_string(&file).unwrap().contains("# mine"));

    click(t.cx, "settings-close");
    assert!(
        t.bench
            .read_with(t.cx, |b, _| b.settings_dialog().is_none())
    );
}

/// The same by keys alone (behaviour 63).
#[gpui::test]
fn rights_are_withdrawn_by_keys(cx: &mut TestAppContext) {
    let mut t = Table::new("rights-keys", &[("shop", r#""write", "ssh""#)], cx);
    t.tab_to("settings-rights-all-0");
    keys(t.cx, "down right");
    assert_eq!(focused(t.cx), "rights-cell-write-1");
    keys(t.cx, "home");
    assert_eq!(focused(t.cx), "rights-cell-write-0");
    keys(t.cx, "end space");
    assert_eq!(t.held("shop"), [Grant::Ssh].into());
    assert_eq!(t.held("ws").len(), 2);
    assert_eq!(focused(t.cx), "rights-cell-write-1");
    // Again: nothing is granted.
    keys(t.cx, "space enter");
    assert_eq!(t.held("shop"), [Grant::Ssh].into());

    keys(t.cx, "home space");
    assert_eq!(t.held("ws"), [Grant::Run].into());
    t.tab_to(UNDO);
    keys(t.cx, "enter");
    assert_eq!(t.held("ws").len(), 2);
    assert_eq!(focused(t.cx), "rights-cell-write-0");

    // "Withdraw All…": the keys are on Keep; Enter there and Escape keep the rights.
    keys(t.cx, "up");
    for no in ["enter enter", "space escape", "enter tab escape"] {
        keys(t.cx, no);
        assert_eq!(t.held("ws").len(), 2, "{no}");
        assert_eq!(focused(t.cx), "settings-rights-all-0", "{no}");
    }
    keys(t.cx, "enter");
    assert_eq!(focused(t.cx), KEEP);
    t.tab_to(WITHDRAW);
    keys(t.cx, "space");
    assert!(t.held("ws").is_empty());
    // The last row is in view with its cell.
    for _ in 0..Grant::ALL.len() {
        keys(t.cx, "down");
    }
    assert_eq!(focused(t.cx), "rights-cell-audit-read-0");
    keys(t.cx, "escape");
    assert!(
        t.bench
            .read_with(t.cx, |b, _| b.settings_dialog().is_none())
    );
}

/// Only the person changes rights: neither a click nor a key of a program does.
#[gpui::test]
fn a_program_changes_no_right(cx: &mut TestAppContext) {
    let mut t = Table::new("rights-program", &[], cx);
    let before = t.held("ws");
    semantics::synthesizing(|| click(t.cx, "rights-cell-write-0"));
    assert_eq!(t.held("ws"), before);
    t.tab_to("rights-cell-write-0");
    for key in ["space", "enter", "delete"] {
        semantics::synthesizing(|| t.cx.simulate_keystrokes(key));
        assert_eq!(t.held("ws"), before, "{key}");
        assert!(t.status().contains("not a program"), "{key}");
    }
    // Its Undo and its answer are the person's too.
    keys(t.cx, "space");
    assert_eq!(t.held("ws"), [Grant::Run].into());
    t.tab_to(UNDO);
    semantics::synthesizing(|| t.cx.simulate_keystrokes("enter"));
    semantics::synthesizing(|| click(t.cx, UNDO));
    assert_eq!(t.held("ws"), [Grant::Run].into());
    // Nor the person's Enter where a program came last (behaviour 48a).
    keys(t.cx, "enter");
    assert_eq!(t.held("ws"), [Grant::Run].into(), "Undo");
    click(t.cx, "settings-rights-all-0");
    t.tab_to(WITHDRAW);
    semantics::synthesizing(|| t.cx.simulate_keystrokes("enter"));
    semantics::synthesizing(|| click(t.cx, WITHDRAW));
    assert_eq!(t.held("ws"), [Grant::Run].into());
    keys(t.cx, "enter");
    assert_eq!(t.held("ws"), [Grant::Run].into(), "Withdraw All");
    keys(t.cx, "shift-tab tab enter");
    assert!(t.held("ws").is_empty(), "the person's own way");
}

/// Projects that do not fit are reached by the buttons and by the arrows; a change of the file
/// shows without opening the page again; an unreadable file says so.
#[gpui::test]
fn more_projects_than_fit(cx: &mut TestAppContext) {
    let names: Vec<String> = (0..9).map(|i| format!("p{i}")).collect();
    let others: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), r#""run""#)).collect();
    let mut t = Table::new("rights-many", &others, cx);
    let columns = |t: &mut Table| {
        let all = t.names("settings-rights-count-");
        all.into_iter().map(|(i, _)| i).collect::<Vec<_>>()
    };
    let first = columns(&mut t);
    assert!((3..10).contains(&first.len()), "{first:?}");
    for _ in 0..9 {
        click(t.cx, "settings-rights-later");
    }
    assert!(columns(&mut t).contains(&"9".to_owned()));
    click(t.cx, "rights-cell-run-9");
    assert!(t.held("p8").is_empty() && t.held("p7").len() == 1);
    for _ in 0..9 {
        click(t.cx, "settings-rights-earlier");
    }
    assert_eq!(columns(&mut t), first);
    t.tab_to("rights-cell-run-0");
    for i in 1..10 {
        keys(t.cx, "right");
        assert_eq!(focused(t.cx), format!("rights-cell-run-{i}"));
    }

    let file = t.base.join("settings").join(GRANT_FILE);
    ferris_idea_core::add_grant(&file, &t.base.join("p8"), Grant::Quit).unwrap();
    keys(t.cx, "left right");
    assert_eq!(t.name("settings-rights-count-9"), "p8, 1 of 21 granted");
    std::fs::write(&file, "no toml").unwrap();
    keys(t.cx, "left");
    assert!(t.names("settings-rights-all-").is_empty());
    keys(t.cx, "space");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "no toml");
}

/// Behaviour 63: a search for a right lands on its box in the column of this project.
#[gpui::test]
fn a_search_lands_on_the_right(cx: &mut TestAppContext) {
    let t = Table::new("rights-search", &[("shop", "")], cx);
    keys(t.cx, "end");
    t.bench.update_in(t.cx, |b, window, cx| {
        b.open_settings(Page::Appearance, window, cx)
    });
    focused(t.cx);
    t.cx.simulate_input("reach ssh hosts");
    keys(t.cx, "enter");
    assert_eq!(focused(t.cx), "rights-cell-ssh-0");
}

/// Behaviour 61, AK-9: the sentence about pushing for all four combinations of the two rights.
#[gpui::test]
fn the_sentence_about_pushing(cx: &mut TestAppContext) {
    let others = [
        ("a", r#""vcs-write""#),
        ("b", r#""remote""#),
        ("c", r#""remote", "vcs-write""#),
    ];
    let mut t = Table::new("rights-push", &others, cx);
    let push = "settings-rights-push";
    assert_eq!(t.name(push), "Agents may push in 3 of 4 projects");
    click(t.cx, "rights-cell-vcs-write-1");
    assert_eq!(t.name(push), "Agents may push in 2 of 4 projects");
    // One of the two is enough.
    click(t.cx, "rights-cell-remote-3");
    assert_eq!(t.name(push), "Agents may push in 2 of 4 projects");
    click(t.cx, "rights-cell-vcs-write-3");
    click(t.cx, "rights-cell-remote-2");
    assert_eq!(t.name(push), "Agents may push in none of 4 projects");
}

/// Behaviour 62: database rights in plain words, removed by the mouse alone and by keys alone, with
/// Undo, and never by a program.
#[gpui::test]
fn database_rights_are_removed(cx: &mut TestAppContext) {
    use ferris_idea_core::{add_connection_grant, all_connection_grants};
    let mut t = Table::new("rights-db", &[], cx);
    let file = t.base.join("settings").join(GRANT_FILE);
    let elsewhere = t.base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let ws = t.base.join("ws");
    let both = ["read-data", "read-schema"];
    add_connection_grant(&file, &ws, "orders", "postgres://db/orders #01", &both).unwrap();
    add_connection_grant(&file, &elsewhere, "stock", "s #02", &["modify-data"]).unwrap();
    keys(t.cx, "down");
    assert_eq!(
        t.name("settings-rights-db-0"),
        "orders in ws: Read the structure, Read data"
    );
    assert_eq!(
        t.name("settings-rights-db-1"),
        "stock in elsewhere: Change data"
    );

    let first = "settings-rights-db-remove-0";
    semantics::synthesizing(|| click(t.cx, first));
    assert_eq!(all_connection_grants(&file).len(), 2);
    click(t.cx, first);
    assert_eq!(all_connection_grants(&file).len(), 1);
    let said = "Rights on orders withdrawn from agents in ws, saved in agent-permissions.toml";
    assert_eq!(t.status(), said);
    click(t.cx, UNDO);
    let back = all_connection_grants(&file);
    assert!(back.iter().any(|(p, g)| *p == ws && g.allow.len() == 2));

    // By keys: ↓ past the last right and the two switches.
    settings(&t.bench, t.cx).update(t.cx, |v, cx| v.select_row(0, cx));
    for _ in 0..Grant::ALL.len() + 3 {
        keys(t.cx, "down");
    }
    assert_eq!(focused(t.cx), first);
    semantics::synthesizing(|| t.cx.simulate_keystrokes("enter"));
    assert_eq!(all_connection_grants(&file).len(), 2);
    keys(t.cx, "enter space");
    assert!(all_connection_grants(&file).is_empty());
    assert_eq!(focused(t.cx), "settings-outside-window", "the row above");
    t.tab_to(UNDO);
    keys(t.cx, "enter");
    assert_eq!(all_connection_grants(&file).len(), 1);
    assert_eq!(t.held("ws").len(), 2, "the project's rights stay");
}

/// Pairs a device in the settings folder `dir`: in a file, never in the keychain.
fn pair(dir: &Path, key: u8, name: &str, rights: &[&str], folders: Option<&[&str]>) {
    use ferris_idea_pairing::{Side, Store, WorkspaceGrant};
    let rights: Vec<String> = rights.iter().map(|r| (*r).to_owned()).collect();
    let folders = folders.map(|all| {
        let grant = |f: &&str| WorkspaceGrant {
            folder: (*f).to_owned(),
            rights: rights.clone(),
        };
        all.iter().map(grant).collect()
    });
    Store::open_file(Side::Serve, &dir.join("remote"))
        .unwrap()
        .add_device_with(&[key; 32], name, &rights, folders)
        .unwrap();
}

/// Behaviour 62a: the paired devices with their rights in plain words, as they are now; showing
/// them makes nothing in the folder of the keys.
#[gpui::test]
fn paired_devices_are_shown(cx: &mut TestAppContext) {
    let mut t = Table::new("rights-devices", &[], cx);
    let settings_dir = t.base.join("settings");
    assert!(t.names("settings-rights-device-").is_empty());
    assert!(!settings_dir.join("remote").exists());
    pair(
        &settings_dir,
        1,
        "Phone\u{202e}",
        &["view", "vcs-write"],
        Some(&["/w/shop", "/w/app"]),
    );
    pair(&settings_dir, 2, "Tablet", &["view", "ui"], None);
    keys(t.cx, "down");
    let all = t.names("settings-rights-device-");
    let names: Vec<&str> = all.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Phone: Read the project, Change the repository",
            "Tablet: Read the project, Operate the window"
        ]
    );
    let more = t.cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).unwrap();
        let device = (tree.iter()).find(|n| n.test_id() == Some("settings-rights-device-0"));
        device.unwrap().node.description().unwrap().to_owned()
    });
    assert!(more.starts_with("May open only: shop, app · "), "{more}");
    std::fs::write(settings_dir.join("remote/paired-keys.toml"), "no list").unwrap();
    keys(t.cx, "down");
    assert!(t.names("settings-rights-device-").is_empty());
    let problem = t.name("settings-rights-devices-problem");
    assert!(problem.contains("paired-keys.toml is damaged"), "{problem}");
    assert!(!problem.contains("refusing to start"), "{problem}");
}

/// "Devices…" leads to the list where a device's rights are taken back, by the mouse alone and by
/// keys alone; a program does not press it. In a process of its own: the list is the one of
/// `FERRIS_IDEA_CONFIG_DIR`.
#[test]
fn devices_lead_to_their_list() {
    in_a_child("settings_rights::devices_child");
}

#[gpui::test]
fn devices_child(cx: &mut TestAppContext) {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let open = "settings-rights-devices";
    let config = ferris_idea_core::user_config_dir().unwrap();
    pair(&config, 1, "Phone", &["view"], None);
    let mut t = Table::new("rights-devices-open", &[], cx);
    let is_open = |t: &mut Table| {
        t.bench.read_with(t.cx, |b, _| {
            (
                b.settings_dialog().is_some(),
                b.devices_shown().map(|d| d.len()),
            )
        })
    };
    semantics::synthesizing(|| click(t.cx, open));
    assert_eq!(is_open(&mut t), (true, None), "a program");
    click(t.cx, open);
    assert_eq!(is_open(&mut t), (false, Some(1)));
    click(t.cx, "devices-close");
    assert_eq!(is_open(&mut t), (false, None));

    // By keys: the last row; text typed into an AI field is not lost without a word.
    t.bench.update_in(t.cx, |b, window, cx| {
        b.open_settings(Page::AgentRights, window, cx)
    });
    settings(&t.bench, t.cx).update(t.cx, |v, cx| v.select_row(0, cx));
    for _ in 0..Grant::ALL.len() + 3 {
        keys(t.cx, "down");
    }
    assert_eq!(focused(t.cx), open);
    keys(t.cx, "down");
    assert_eq!(focused(t.cx), open, "the last row");
    semantics::synthesizing(|| t.cx.simulate_keystrokes("enter"));
    assert_eq!(is_open(&mut t), (true, None), "a program");
    keys(t.cx, "enter");
    assert_eq!(is_open(&mut t), (false, Some(1)));
    keys(t.cx, "escape");
    assert_eq!(is_open(&mut t), (false, None));

    // Text typed into an AI field and not applied asks first, as on closing.
    t.bench
        .update_in(t.cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    focused(t.cx);
    click(t.cx, "settings-ai-field-Model");
    t.cx.simulate_input("half");
    settings(&t.bench, t.cx).update(t.cx, |v, cx| v.show(Page::AgentRights, cx));
    focused(t.cx);
    click(t.cx, open);
    assert!(
        t.status().starts_with("Not applied yet: Model"),
        "{}",
        t.status()
    );
    click(t.cx, "settings-close-stay");
    click(t.cx, "settings-close");
    click(t.cx, "settings-close-discard");
    assert_eq!(is_open(&mut t), (false, None), "only closed");
}

const FILTER: &str = "settings-filter-lowers";

/// Behaviours 35, 37 and 38, by the mouse alone: the filter counts and lists every row that lowers
/// security, on or off, with what it exposes and why two are on by default, and the exposing rights
/// by project; an entry leads to its row and switches nothing.
#[gpui::test]
fn what_lowers_security_is_listed(cx: &mut TestAppContext) {
    let others = [("shop", r#""trust", "remote", "run", "http""#)];
    let mut t = Table::new("lowers-mouse", &others, cx);
    let before = settings(&t.bench, t.cx).read_with(t.cx, |v, _| v.ide().clone());
    assert_eq!(t.name(FILTER), "Lowers security (16)");
    click(t.cx, FILTER);
    let all = t.names("settings-lowering-");
    let entry = |i: usize| {
        let id = i.to_string();
        all.iter().find(|(rest, _)| *rest == id).unwrap().1.clone()
    };
    assert_eq!(
        all.iter().filter(|(id, _)| id != "help").count(),
        16,
        "{all:?}"
    );
    assert!(entry(0).contains("Use AI features · Off · Exposes: "));
    assert!(entry(1).contains(" · Empty · Exposes: "), "{}", entry(1));
    let push = entry(6);
    assert!(push.contains(" · On · Exposes: ") && push.contains("On by default. Why on: "));
    assert!(entry(12).contains("Start programs · Granted in ws · "));
    assert!(entry(13).contains("Trust the project · Granted in shop · "));
    assert!(!all.iter().any(|(_, n)| n.contains("Send HTTP requests")));

    click(t.cx, "settings-lowering-13");
    assert_eq!(focused(t.cx), "rights-cell-trust-1");
    assert!(
        t.names("settings-lowering-").is_empty(),
        "its page is shown"
    );
    click(t.cx, FILTER);
    click(t.cx, "settings-lowering-6");
    let v = settings(&t.bench, t.cx);
    v.read_with(t.cx, |v, _| {
        assert_eq!((v.page(), v.selected()), (Page::VersionControl, 1));
        assert!(*v.ide() == before, "nothing is switched");
    });
    assert_eq!(t.held("shop").len(), 4, "nothing is withdrawn");
    // A second press brings the page back.
    click(t.cx, FILTER);
    click(t.cx, FILTER);
    assert_eq!(v.read_with(t.cx, |v, _| v.page()), Page::VersionControl);
    assert!(t.names("settings-lowering-").is_empty());
}

/// The same by keys alone; the search text narrows it, nothing found says so, and no key of the
/// list reaches the page behind it.
#[gpui::test]
fn what_lowers_security_is_reached_by_keys(cx: &mut TestAppContext) {
    let mut t = Table::new("lowers-keys", &[("shop", r#""trust""#)], cx);
    t.tab_to(FILTER);
    keys(t.cx, "space");
    let v = settings(&t.bench, t.cx);
    let before = v.read_with(t.cx, |v, _| v.ide().clone());
    t.tab_to("settings-lowering-0");
    keys(t.cx, "down left right delete up");
    assert_eq!(focused(t.cx), "settings-lowering-0");
    assert_eq!(t.held("ws"), [Grant::Run, Grant::Write].into());
    keys(t.cx, "end enter");
    assert_eq!(focused(t.cx), "rights-cell-trust-1");
    assert_eq!(t.held("shop"), [Grant::Trust].into(), "only shown");

    t.tab_to(FILTER);
    keys(t.cx, "enter shift-tab");
    t.cx.simulate_input("shop");
    assert_eq!(t.name(FILTER), "Lowers security (1)");
    t.cx.simulate_input("qqq");
    assert_eq!(t.name(FILTER), "Lowers security (0)");
    assert_eq!(
        t.name("settings-lowering-help"),
        "Nothing that lowers security matches \"shopqqq\""
    );
    // Escape clears the text, then the filter, and the dialog stays.
    keys(t.cx, "escape");
    assert_eq!(t.name(FILTER), "Lowers security (14)");
    keys(t.cx, "escape");
    assert!(t.names("settings-lowering-").is_empty());
    v.read_with(t.cx, |v, _| assert!(*v.ide() == before));
}
