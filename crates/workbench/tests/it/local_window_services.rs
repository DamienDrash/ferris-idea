//! What typing, saving and opening a file start, and the navigation by file, in both kinds of
//! windows (`SPEC-0317` v25 details 25 to 28, AK-44 to AK-47; v26 detail 31, AK-50): a local window and the `local://`
//! window every project opens in since v17, whose files are documents of a backend in this
//! process. Each case runs on both and expects the same. The Quick Definition case uses clangd and
//! is skipped without it.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{EditorView, RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;
type Editor = Entity<EditorView>;

fn workspace(tag: &str, in_process: bool, files: &[(&str, &str)]) -> PathBuf {
    let kind = if in_process { "store" } else { "local" };
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-services-{tag}-{kind}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (path, text) in files {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    root.canonicalize().unwrap()
}

/// A window of either kind (as in `undo_redo.rs`).
fn window_of(
    root: &Path,
    in_process: bool,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    let handle = if in_process {
        cx.executor().allow_parking();
        let own = root.with_extension("state");
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(&own).unwrap();
        ferris_idea_remote::local::set_host_functions(std::sync::Arc::new(|backend| {
            ferris_idea_host::bind(backend, ferris_idea_host::HostOptions::default());
        }));
        let bench = cx.update(|cx| {
            cx.set_global(IdeSettingsFile(own.join("settings.toml")));
            cx.set_global(ThemeFile(own.join("theme")));
            cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
            cx.set_global(RemoteStateDir(own.join("remote")));
            assert!(ferris_idea_workbench::project_windows::open_project(root, cx).unwrap());
            let shown = root.display().to_string();
            ferris_idea_workbench::project_windows::workbenches(cx)
                .into_iter()
                .find(|b| b.read(cx).remote_project().is_some_and(|(_, f)| f == shown))
                .expect("the in-process window")
        });
        cx.update(|cx| {
            cx.windows()
                .into_iter()
                .find(|h| {
                    h.downcast::<WorkbenchView>()
                        .and_then(|w| w.root(cx).ok())
                        .is_some_and(|r| r == bench)
                })
                .expect("its window")
        })
    } else {
        let at = root.to_path_buf();
        cx.add_window(move |_, cx| WorkbenchView::new(&at, cx))
            .into()
    };
    let bench = handle
        .downcast::<WorkbenchView>()
        .and_then(|w| w.root(cx).ok())
        .unwrap();
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

/// Lets the project of `root` and the backend of its window go.
fn done(root: &Path) {
    let shown = root.display().to_string();
    if let Some(live) = ferris_idea_remote::live::find("local://", &shown) {
        let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    }
    let _ = std::fs::remove_dir_all(root.with_extension("state"));
    let _ = std::fs::remove_dir_all(root);
}

/// Waits up to `seconds` of real time, the test clock running on.
fn until(
    cx: &mut VisualTestContext,
    seconds: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = std::time::Instant::now() + Duration::from_secs(seconds);
    while std::time::Instant::now() < end {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    panic!("timed out: {what}");
}

fn open(bench: &Bench, cx: &mut VisualTestContext, file: &Path) -> Editor {
    bench.update_in(cx, |b, window, cx| {
        b.open(file, window, cx);
        b.focus_editor(window, cx);
    });
    until(cx, 10, "the file is open", |cx| {
        bench.read_with(cx, |b, _| b.active_path()).as_deref() == Some(file)
    });
    bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("an editor is open")
}

fn problems(editor: &Editor, cx: &mut VisualTestContext) -> Vec<String> {
    editor.read_with(cx, |e, _| {
        e.problems().iter().map(|p| p.message.clone()).collect()
    })
}

fn status(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| b.status_message(cx))
}

const UNSAFE: &str = "DELETE without WHERE";

/// AK-44 (detail 25): an unsafe statement typed into a `.sql` file is shown without a save.
fn typing_inspects(in_process: bool, cx: &mut TestAppContext) {
    let root = workspace("typing", in_process, &[("q.sql", "SELECT 1;\n")]);
    let (bench, cx) = window_of(&root, in_process, cx);
    let editor = open(&bench, cx, &root.join("q.sql"));
    cx.run_until_parked();
    assert!(!problems(&editor, cx).iter().any(|p| p.contains(UNSAFE)));
    cx.simulate_input("DELETE FROM t;\n");
    until(cx, 10, "the typed DELETE is inspected", |cx| {
        problems(&editor, cx).iter().any(|p| p.contains(UNSAFE))
    });
    assert_eq!(
        std::fs::read_to_string(root.join("q.sql")).unwrap(),
        "SELECT 1;\n",
        "nothing was saved"
    );
    done(&root);
}

#[gpui::test]
fn typing_inspects_sql_in_a_local_window(cx: &mut TestAppContext) {
    typing_inspects(false, cx);
}

#[gpui::test]
fn typing_inspects_sql_in_a_store_window(cx: &mut TestAppContext) {
    typing_inspects(true, cx);
}

/// AK-45 (detail 26): a saved `.editorconfig` is read again by the other open editors.
fn saving_rereads_editorconfig(in_process: bool, cx: &mut TestAppContext) {
    let config = "root = true\n\n[*]\nindent_style = space\nindent_size = 2";
    let root = workspace(
        "saving",
        in_process,
        &[(".editorconfig", config), ("a.txt", "x\n")],
    );
    let (bench, cx) = window_of(&root, in_process, cx);
    let text = open(&bench, cx, &root.join("a.txt"));
    let unit = |cx: &mut VisualTestContext| text.read_with(cx, |e, _| e.indent_unit().to_owned());
    assert_eq!(unit(cx), "  ");
    let ec = open(&bench, cx, &root.join(".editorconfig"));
    ec.update(cx, |e, cx| e.go_to(4, 15, cx));
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("4");
    cx.simulate_keystrokes("cmd-s");
    let changed = config.replace("size = 2", "size = 4");
    until(cx, 10, "the save is written", |cx| {
        std::fs::read_to_string(root.join(".editorconfig")).unwrap() == changed
            && !ec.read_with(cx, |e, _| e.is_modified())
    });
    until(cx, 10, "the other editor follows", |cx| unit(cx) == "    ");
    done(&root);
}

#[gpui::test]
fn saving_rereads_editorconfig_in_a_local_window(cx: &mut TestAppContext) {
    saving_rereads_editorconfig(false, cx);
}

#[gpui::test]
fn saving_rereads_editorconfig_in_a_store_window(cx: &mut TestAppContext) {
    saving_rereads_editorconfig(true, cx);
}

const STYLE_ON: &str = r#"<component name="ProjectCodeStyleConfiguration"><state><option name="USE_PER_PROJECT_SETTINGS" value="true" /></state></component>"#;
const STYLE: &str = r#"<component name="ProjectCodeStyleConfiguration"><code_scheme name="Project" version="173"><codeStyleSettings language="JAVA"><indentOptions><option name="INDENT_SIZE" value="2" /></indentOptions></codeStyleSettings></code_scheme></component>"#;

/// AK-46 (detail 27): opening inspects a `.sql` file and gives a Java file the project's style.
fn opening_inspects_and_styles(in_process: bool, cx: &mut TestAppContext) {
    let root = workspace(
        "opening",
        in_process,
        &[
            ("q.sql", "DELETE FROM t;\n"),
            ("A.java", "class A {}\n"),
            (".idea/codeStyles/codeStyleConfig.xml", STYLE_ON),
            (".idea/codeStyles/Project.xml", STYLE),
        ],
    );
    let (bench, cx) = window_of(&root, in_process, cx);
    let sql = open(&bench, cx, &root.join("q.sql"));
    until(cx, 10, "the opened DELETE is inspected", |cx| {
        problems(&sql, cx).iter().any(|p| p.contains(UNSAFE))
    });
    let java = open(&bench, cx, &root.join("A.java"));
    assert_eq!(java.read_with(cx, |e, _| e.indent_unit().to_owned()), "  ");
    done(&root);
}

#[gpui::test]
fn opening_inspects_and_styles_in_a_local_window(cx: &mut TestAppContext) {
    opening_inspects_and_styles(false, cx);
}

#[gpui::test]
fn opening_inspects_and_styles_in_a_store_window(cx: &mut TestAppContext) {
    opening_inspects_and_styles(true, cx);
}

/// AK-47 (detail 28): Go to Test opens the class's test; Quick Definition shows a definition from
/// another file (with clangd).
fn navigation_by_file(in_process: bool, cx: &mut TestAppContext) {
    let root = workspace(
        "navigation",
        in_process,
        &[
            ("src/main/java/Foo.java", "class Foo {}\n"),
            ("src/test/java/FooTest.java", "class FooTest {}\n"),
            (
                "twice.h",
                "static inline int twice(int x) { return 2 * x; }\n",
            ),
            (
                "main.c",
                "#include \"twice.h\"\nint main(void) { return twice(2); }\n",
            ),
        ],
    );
    let (bench, cx) = window_of(&root, in_process, cx);
    open(&bench, cx, &root.join("src/main/java/Foo.java"));
    bench.update_in(cx, |b, window, cx| b.menu_action("GotoTest", window, cx));
    let test = root.join("src/test/java/FooTest.java");
    until(cx, 10, "Go to Test opens the test", |cx| {
        bench.read_with(cx, |b, _| b.active_path()).as_deref() == Some(test.as_path())
    });
    let clangd = std::process::Command::new("clangd")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !clangd {
        eprintln!("skipped Quick Definition: no clangd");
        done(&root);
        return;
    }
    let main = open(&bench, cx, &root.join("main.c"));
    main.update(cx, |e, cx| e.go_to(1, 26, cx));
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("QuickImplementations", window, cx)
    });
    until(cx, 60, "Quick Definition shows the source", |cx| {
        let blocks = bench.read_with(cx, |b, _| b.doc_blocks());
        assert!(
            !status(&bench, cx).is_some_and(|s| s.contains("not available")),
            "{:?}",
            status(&bench, cx)
        );
        blocks.is_some_and(|b| format!("{b:?}").contains("return 2 * x"))
    });
    done(&root);
}

#[gpui::test]
fn navigation_by_file_in_a_local_window(cx: &mut TestAppContext) {
    navigation_by_file(false, cx);
}

#[gpui::test]
fn navigation_by_file_in_a_store_window(cx: &mut TestAppContext) {
    navigation_by_file(true, cx);
}

/// AK-50 (v26 detail 31): the completion list of a Python file names the class a member comes from
/// (with pyright).
fn python_members_name_their_origin(in_process: bool, cx: &mut TestAppContext) {
    let python = ferris_idea_languages::servers::resolve(ferris_idea_languages::LanguageId::Python);
    if !python
        .is_ok_and(|r| ferris_idea_languages::python_server::is_python_server(r.candidate.program))
    {
        eprintln!("skipped: no pyright");
        return;
    }
    let root = workspace(
        "origins",
        in_process,
        &[
            (
                "base.py",
                "class Base:\n    def area(self) -> float:\n        return 0.0\n",
            ),
            (
                "main.py",
                "from base import Base\n\n\nclass Item(Base):\n    def total(self) -> float:\n        return 1.0\n\n\nitem = Item()\nitem\n",
            ),
        ],
    );
    ferris_idea_core::trust::trust_for_process(&root);
    let (bench, cx) = window_of(&root, in_process, cx);
    let editor = open(&bench, cx, &root.join("main.py"));
    editor.update(cx, |e, cx| e.go_to(9, 4, cx));
    // Not saved: the origins come from the text the editor shows.
    cx.simulate_input(".");
    let mut asked = 0;
    until(cx, 120, "the members name their classes", |cx| {
        let list = bench.read_with(cx, |b, _| b.completion_rows());
        // The server may still be starting: a list without the members is asked for again.
        if !list.iter().flatten().any(|(label, _)| label == "total") {
            asked += 1;
            if asked % 100 == 0 {
                bench.update_in(cx, |b, window, cx| {
                    b.menu_action("CodeCompletion", window, cx)
                });
            }
            return false;
        }
        let from = |member: &str, class: &str| {
            list.iter()
                .flatten()
                .any(|(label, at_right)| label == member && at_right.ends_with(class))
        };
        from("total", "· Item") && from("area", "Base")
    });
    done(&root);
}

#[gpui::test]
fn python_members_name_their_origin_in_a_local_window(cx: &mut TestAppContext) {
    python_members_name_their_origin(false, cx);
}

#[gpui::test]
fn python_members_name_their_origin_in_a_store_window(cx: &mut TestAppContext) {
    python_members_name_their_origin(true, cx);
}
