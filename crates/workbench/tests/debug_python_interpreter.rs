//! `SPEC-0091` v25 behaviour 2 (AK-30): Debug takes debugpy from the project's own environment,
//! and asks that environment nothing while the project is not trusted. A test binary of its own,
//! because the trust is the one of the whole process.

#![cfg(target_os = "macos")]

use std::time::{Duration, Instant};

use ferris_idea_core::trust;
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use gpui::{TestAppContext, VisualTestContext, px, size};

#[path = "../../debugger/tests/planted/mod.rs"]
mod planted;

#[gpui::test]
fn debug_takes_debugpy_from_the_environment_of_the_project(cx: &mut TestAppContext) {
    trust::enforce();
    cx.executor().allow_parking();
    let dir = planted::folder("debug-environment");
    let root = dir.join("project");
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    let python = planted::environment(&root);
    std::fs::write(root.join("main.py"), "print(1)\n").unwrap();
    std::fs::write(root.join("has-debugpy"), "").unwrap();
    std::fs::write(
        root.join(".ferris-idea/run.toml"),
        "[[run]]\nname = \"main\"\ncommand = [\"python\", \"main.py\"]\n",
    )
    .unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
    });
    let at = root.clone();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(1372.), px(860.)));
    bench.update(cx, |b, cx| b.select_run_configuration("main", cx));
    cx.run_until_parked();

    bench.update_in(cx, |b, window, cx| b.menu_action("Debug", window, cx));
    cx.run_until_parked();
    let answer = bench.read_with(cx, |b, _| b.status_answer()).unwrap();
    let words = "Not started: this project is in safe mode";
    assert!(answer.text.starts_with(words), "{answer:?}");
    assert_eq!(planted::asked(&root), Vec::<String>::new());

    trust::trust_all_for_process();
    std::fs::remove_file(root.join("has-debugpy")).unwrap();
    bench.update_in(cx, |b, window, cx| b.menu_action("Debug", window, cx));
    cx.run_until_parked();
    let debug = |line: &String| line.contains("debugpy");
    let asked = |root: &std::path::Path| -> Vec<String> {
        planted::asked(root).into_iter().filter(debug).collect()
    };
    assert_eq!(asked(&root), ["-c import debugpy"]);
    let on_path = ferris_idea_debugger::known_adapters();
    if on_path
        .iter()
        .any(|a| a.name == "debugpy" && a.command.is_none())
    {
        let note = bench
            .read_with(cx, |b, _| b.status_note().map(str::to_owned))
            .unwrap();
        let command = format!("{} -m pip install debugpy", python.display());
        assert!(note.starts_with("Cannot debug Python: "), "{note}");
        assert!(note.ends_with(&command), "{note}");
    }

    std::fs::write(root.join("has-debugpy"), "").unwrap();
    bench.update_in(cx, |b, window, cx| b.menu_action("Debug", window, cx));
    let (mut seen, end) = (Vec::new(), Instant::now() + Duration::from_secs(60));
    while seen.len() < 2 {
        assert!(Instant::now() < end, "the adapter did not start: {seen:?}");
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(20));
        seen.extend(asked(&root));
    }
    assert_eq!(seen, ["-c import debugpy", "-m debugpy.adapter"]);
    let _ = std::fs::remove_dir_all(dir);
}
