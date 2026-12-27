//! `SPEC-0129` AK-12 (v9 behaviour 12): what a change of the settings writes and what it leaves.

use std::path::PathBuf;

use super::*;
use crate::ide_settings::IndentStyle;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn folder(tag: &str) -> Folder {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-settings-file-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Folder(dir)
}

impl Folder {
    fn file(&self) -> PathBuf {
        self.0.join("settings.toml")
    }

    fn write(&self, text: &str) {
        std::fs::write(self.file(), text).unwrap();
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }

    /// Saves what `change` makes of `before`, as a window or a tool does that read `before`.
    fn save(&self, before: &IdeSettings, change: impl FnOnce(&mut IdeSettings)) -> IdeSettings {
        let mut after = before.clone();
        change(&mut after);
        save_ide_changes(&self.file(), before, &after).unwrap()
    }
}

const HEAD: &str = "[ferris-idea]\nkind = \"ide-settings\"\nformat = 1\n";

/// Only the changed value is written; order, comments, unknown keys and hand-written forms stay.
#[test]
fn a_change_leaves_the_rest_of_the_text() {
    let dir = folder("text");
    let old = format!(
        "# mine\n{HEAD}\n[editor]\n# large enough\nfont_size = 14 # points\nof_tomorrow = [1, 2]\n\n\
         [appearance]\nide_zoom = 120\n\n[tomorrow]\nkey = \"x\"\n"
    );
    dir.write(&old);
    let read = load_ide_settings(&dir.file());
    let now = dir.save(&read, |s| s.editor.font_size = 16.0);
    assert_eq!(now.editor.font_size, 16.0);
    assert_eq!(
        dir.text(),
        old.replace("font_size = 14", "font_size = 16.0")
    );
    // No change writes nothing.
    let before = dir.text();
    dir.save(&now, |_| {});
    assert_eq!(dir.text(), before);
    // Values in one line and dotted keys are changed where they stand.
    dir.write("vcs = { allow_force_push = false }\neditor.font_size = 15\n");
    let read = load_ide_settings(&dir.file());
    let now = dir.save(&read, |s| {
        s.vcs.protected_branches = "main".into();
        s.editor.ligatures = true;
    });
    assert!(!now.vcs.allow_force_push && now.editor.ligatures);
    assert_eq!(now.vcs.protected_branches, "main");
    assert_eq!(now.editor.font_size, 15.0, "{}", dir.text());
    assert_eq!(format::project_format(&dir.text(), KIND), Ok(1));
}

/// A writer with an old copy puts nothing back: values, list entries, one language's indentation
/// and a value taken away.
#[test]
fn an_old_copy_puts_nothing_back() {
    let dir = folder("copy");
    dir.write(HEAD);
    let mut old = load_ide_settings(&dir.file());
    old.intentions.disabled = vec!["A".into(), "B".into()];
    old.terminal.shell = Some("/bin/zsh".into());
    save_ide_settings(&dir.file(), &old).unwrap();
    // Somebody else, who read the same file.
    dir.save(&old, |s| {
        s.ai.claude_program = "/opt/claude".into();
        s.intentions.disabled = vec!["B".into(), "C".into()];
        s.terminal.shell = None;
        s.editor.font_size = 20.0;
    });
    // The old copy changes three things of its own, one of them the same.
    let java = IndentStyle {
        indent: 2,
        tab: 2,
        use_tabs: false,
    };
    let now = dir.save(&old, |s| {
        s.intentions.disabled.push("D".into());
        s.code_style.indents.insert("Java".into(), java);
        s.editor.font_size = 18.0;
    });
    assert_eq!(now.ai.claude_program, "/opt/claude");
    assert_eq!(now.intentions.disabled, ["B", "C", "D"]);
    assert_eq!(now.terminal.shell, None);
    assert_eq!(now.code_style.indents.get("Java"), Some(&java));
    assert_eq!(now.editor.font_size, 18.0, "the later choice counts");
    // One value of the three changed where the language is gone from the file: all three again.
    let with_java = now.clone();
    dir.save(&now, |s| {
        s.code_style.indents.remove("Java");
    });
    let wide = IndentStyle { indent: 8, ..java };
    let now = dir.save(&with_java, |s| {
        s.code_style.indents.insert("Java".into(), wide);
    });
    assert_eq!(now.code_style.indents.get("Java"), Some(&wide));
}

/// A file with a syntax error, of another kind or a newer format is not replaced, and the error
/// names the file and the place.
#[test]
fn what_cannot_be_read_is_not_replaced() {
    let dir = folder("broken");
    let read = IdeSettings::default();
    let mut after = read.clone();
    after.editor.font_size = 20.0;
    for (text, place) in [
        (format!("{HEAD}\n[ai]\nclaude_program = \"/opt\n"), "line 6"),
        (HEAD.replace("format = 1", "format = 99"), "99"),
        (HEAD.replace("ide-settings", "keymap"), "keymap"),
    ] {
        dir.write(&text);
        for said in [
            save_ide_changes(&dir.file(), &read, &after).map(drop),
            save_ide_settings(&dir.file(), &after),
        ] {
            let said = said.unwrap_err().to_string();
            assert!(
                said.contains(place) && said.contains("settings.toml"),
                "{said}"
            );
        }
        assert_eq!(dir.text(), text);
        assert!(!dir.0.join("settings.toml.bak").exists());
    }
}

/// A file deleted while a window is open comes back with the settings in effect.
#[test]
fn a_deleted_file_comes_back_whole() {
    let dir = folder("deleted");
    let mut in_effect = IdeSettings::default();
    in_effect.editor.font_size = 20.0;
    let now = dir.save(&in_effect, |s| s.appearance.compact_mode = true);
    assert_eq!(now.editor.font_size, 20.0);
    assert!(now.appearance.compact_mode);
    assert!(
        !dir.text().contains("line_spacing"),
        "no defaults: {}",
        dir.text()
    );
}

/// Many writers at once, each with a lock of its own as separate processes have: every change is
/// in the file.
#[test]
fn writers_at_once_lose_nothing() {
    let dir = folder("many");
    dir.write(HEAD);
    let read = load_ide_settings(&dir.file());
    std::thread::scope(|s| {
        for n in 0..8 {
            let (dir, read) = (&dir, &read);
            s.spawn(move || {
                for i in 0..5 {
                    dir.save(read, |s| s.intentions.disabled.push(format!("{n}-{i}")));
                }
            });
        }
    });
    let mut all = load_ide_settings(&dir.file()).intentions.disabled;
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 40, "{all:?}");
}

/// A complete file as every version until now wrote it, with keys, a section and a choice only a
/// newer version knows: a change is not refused and alters its own line alone.
#[test]
fn a_file_of_another_version_loses_nothing() {
    let dir = folder("versions");
    let mut full = IdeSettings::default();
    full.editor.font_size = 15.0;
    full.vcs.protected_branches = "main, release/*".into();
    full.ai.claude_program = "/opt/claude".into();
    full.intentions.disabled = vec!["Add Javadoc".into()];
    let written = format::write(&Envelope::current(KIND), &full).unwrap();
    let newer = written
        .replace(
            "[editor]\n",
            "[editor]\nof_tomorrow = { a = 1, b = [\"x\"] }\n",
        )
        .replace(
            "folding_arrows = \"hover\"",
            "folding_arrows = \"of_tomorrow\"",
        )
        + "\n[[tomorrow.list]]\nname = \"kept\"\n";
    assert!(
        newer.contains("folding_arrows = \"of_tomorrow\""),
        "{newer}"
    );
    for text in [written, newer] {
        dir.write(&text);
        let read = load_ide_settings(&dir.file());
        assert_eq!(read, full);
        let now = dir.save(&read, |s| s.appearance.compact_mode = true);
        assert!(now.appearance.compact_mode);
        assert_eq!(
            dir.text(),
            text.replace("compact_mode = false", "compact_mode = true")
        );
        assert!(!dir.0.join("settings.toml.bak").exists());
    }
}

/// A change made elsewhere joins settings with changes of their own.
#[test]
fn a_change_elsewhere_joins_own_changes() {
    let before = IdeSettings::default();
    let mut own = before.clone();
    own.editor.font_size = 20.0;
    let mut theirs = before.clone();
    theirs.vcs.allow_force_push = false;
    let both = with_changes(&own, &before, &theirs).unwrap();
    assert_eq!(both.editor.font_size, 20.0);
    assert!(!both.vcs.allow_force_push);
}

/// `SPEC-0356` behaviours 7 and 10: a file of the product's former name is written with today's
/// names by any change.
#[test]
fn former_names_become_todays() {
    let dir = folder("former");
    let (key, theme) = (
        format::FORMER_ENVELOPE_KEY,
        crate::takeover::FORMER_LIGHT_THEME,
    );
    dir.write(&format!(
        "[{key}]\nkind = \"ide-settings\"\nformat = 1\n[appearance]\ntheme = \"{theme}\"\n"
    ));
    let read = load_ide_settings(&dir.file());
    dir.save(&read, |s| s.appearance.compact_mode = true);
    let text = dir.text();
    assert!(text.contains("[ferris-idea]"), "{text}");
    assert!(
        !text.contains(&format!("[{key}]")) && !text.contains(theme),
        "{text}"
    );
    assert_eq!(
        load_ide_settings(&dir.file()).appearance.theme,
        read.appearance.theme
    );
}
