//! The guard for keys (`SPEC-0028` v12 behaviour 16): the actions of
//! `crates/ui/keymaps/keys-to-keep.tsv` keep their keys in both bundled keymaps, the program carries
//! them out, and no other action takes one of the keys. A failure here means a change took a key
//! people have in their hands: choose another key, do not edit the list.

use std::collections::BTreeSet;
use std::path::Path;

use ferris_idea_ui::keymap::{DEFAULT_XML, KEYS_TO_KEEP_TSV, Keymap, KeymapFile, Shortcut};

/// Actions that share a kept key on purpose, with the action of the list; the focused part or the
/// named specification decides which one runs.
const SHARED: &[(&str, &str)] = &[
    ("FerrisIDEA.AiStop", "Stop"),                          // SPEC-0363
    ("FerrisIDEA.AiNextNeedsYou", "GotoNextError"),         // SPEC-0363
    ("FerrisIDEA.AiPreviousNeedsYou", "GotoPreviousError"), // SPEC-0363
    ("MaximizeEditorInSplit", "MaximizeToolWindow"),        // SPEC-0059
    ("ReopenClosedTab", "GotoTest"),                        // SPEC-0071, macOS
];

/// The macOS keys of the listed actions that the keymap files do not hold.
const MACOS_KEYS: &[(&str, &str)] = &[
    ("CheckinProject", "meta K"),
    ("Vcs.UpdateProject", "meta T"),
    ("Vcs.Push", "shift meta K"),
    ("Git.Branches", "control shift BACK_QUOTE"),
];

/// Action ids with the keys each keeps.
type Kept = Vec<(&'static str, Vec<Shortcut>)>;

/// The rows of the list, with the keys of the default keymap.
fn rows() -> Kept {
    KEYS_TO_KEEP_TSV
        .lines()
        .skip(1)
        .map(|line| {
            let [_, action, keys] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("three columns: {line}");
            };
            let keys = keys.split(" | ").map(|k| match k {
                "double shift" => Shortcut::Gesture {
                    keystroke: "shift SHIFT".into(),
                    modifier: "dblClick".into(),
                },
                k => Shortcut::parse_keyboard(k).unwrap_or_else(|e| panic!("{line}: {e:?}")),
            });
            (action, keys.collect())
        })
        .collect()
}

/// Each bundled keymap with the upstream one it is made of and the keys each listed action keeps.
fn keymaps() -> [(Keymap, Keymap, Kept); 2] {
    let upstream = Keymap::resolve(&KeymapFile::parse(DEFAULT_XML).unwrap(), None, false);
    let macos = Keymap::upstream_macos();
    let on_macos = rows()
        .into_iter()
        .map(|(action, _)| {
            let own = MACOS_KEYS.iter().filter(|(a, _)| *a == action);
            let own = own.map(|(_, k)| Shortcut::parse_keyboard(k).unwrap());
            let keys = macos.shortcuts(action).iter().cloned().chain(own);
            (action, keys.collect())
        })
        .collect();
    [
        (Keymap::bundled_default(), upstream, rows()),
        (Keymap::bundled_macos(), macos, on_macos),
    ]
}

/// Whether pressing `a` starts `b` too: the same gesture, or the same first stroke.
fn meet(a: &Shortcut, b: &Shortcut) -> bool {
    match (a, b) {
        (Shortcut::Keyboard { first: a, .. }, Shortcut::Keyboard { first: b, .. }) => a == b,
        _ => a == b,
    }
}

/// AK-20, behaviour 16a.
#[test]
fn every_action_keeps_its_keys() {
    let ids: BTreeSet<_> = rows().into_iter().map(|(action, _)| action).collect();
    assert_eq!((rows().len(), ids.len()), (106, 106), "a row went or came");
    let mut lost = Vec::new();
    for (ours, _, kept) in keymaps() {
        for (action, keys) in kept {
            if keys.is_empty() {
                lost.push(format!("{}: {action} has no key to keep", ours.name));
            }
            for key in keys {
                if !ours.shortcuts(action).contains(&key) {
                    lost.push(format!("{}: {action} lost {}", ours.name, key.to_entry()));
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

/// AK-20, behaviour 16c.
#[test]
fn no_other_action_takes_a_kept_key() {
    let (mut taken, mut shared) = (Vec::new(), BTreeSet::new());
    for (ours, upstream, kept) in keymaps() {
        for (action, keys) in &kept {
            for key in keys {
                for (other, shortcuts) in ours.actions() {
                    let new = shortcuts
                        .iter()
                        .any(|s| meet(s, key) && !upstream.shortcuts(other).contains(s));
                    if other == *action || !new {
                        continue;
                    }
                    match SHARED.iter().find(|pair| **pair == (other, *action)) {
                        Some(pair) => _ = shared.insert(*pair),
                        None => taken.push(format!(
                            "{}: {other} takes {} of {action}",
                            ours.name,
                            key.to_entry()
                        )),
                    }
                }
            }
        }
    }
    assert!(taken.is_empty(), "{taken:#?}");
    assert_eq!(shared, SHARED.iter().copied().collect(), "a stale pair");
}

/// The code lines of the program's sources below `dir`: no comments, no unit tests.
fn code(dir: &Path, out: &mut String) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            code(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            let text = text.split("\n#[cfg(test)]\nmod ").next().unwrap();
            for line in text.lines().map(str::trim) {
                if !line.starts_with("//") {
                    out.push_str(line);
                    out.push(' ');
                }
            }
        }
    }
}

/// AK-20, behaviour 16b: each id is a pattern of a `match` or compared with the action to run in
/// the sources of the window and the editor. An id in a table alone is no handler. That the handler
/// does the right thing is for the tests of its own specification.
#[test]
fn the_program_carries_every_action_out() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut sources = String::new();
    code(&crates.join("workbench/src"), &mut sources);
    code(&crates.join("editor/src"), &mut sources);
    let handled = |id: &str| {
        let quoted = format!("\"{id}\"");
        sources.match_indices(&quoted).any(|(at, _)| {
            let before = sources[..at].trim_end();
            let after = sources[at + quoted.len()..].trim_start();
            after.starts_with("=>")
                || after.starts_with("| \"")
                || after.starts_with("if ")
                || before.ends_with("==")
                || before.ends_with("\" |")
        })
    };
    let missing: Vec<_> = rows()
        .into_iter()
        .map(|(action, _)| action)
        .filter(|id| !handled(id))
        .collect();
    assert!(missing.is_empty(), "no handler: {missing:?}");
}

/// AK-21: ⌃⇧` as the toolkit reports it on a US keyboard opens the branch popup.
#[cfg(target_os = "macos")]
#[gpui::test]
fn the_branches_open_by_key(cx: &mut gpui::TestAppContext) {
    let Some(root) = super::chords_in_text_inputs::workspace("branches-by-key") else {
        return;
    };
    let (bench, _, cx) = super::chords_in_text_inputs::open(&root, cx);
    assert!(bench.read_with(cx, |b, _| b.branches_popup().is_none()));
    cx.simulate_keystrokes("ctrl-~");
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.branches_popup().is_some()));
    let _ = std::fs::remove_dir_all(&root);
}
