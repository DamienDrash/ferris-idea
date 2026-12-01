//! The thirteenth package of actions taken from the keymap (F-018), in a window of the test
//! harness: a `/` command completed by Tab in Search Everywhere
//! (`SearchEverywhere.CompleteCommand`, `SPEC-0067` v14 behaviour 24), Surround with Live Template
//! by ⌥⌘J (`SPEC-0072` v23 behaviour 58) and Dump Lookup Element Weights without a list
//! (behaviour 59).

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};

use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::everywhere_model::Filter;
use gpui::{Entity, TestAppContext, VisualTestContext, px};

type Bench = Entity<WorkbenchView>;

fn workspace(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-thirteenth-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (name, text) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root.canonicalize().unwrap()
}

fn window(root: &Path, cx: &mut TestAppContext) -> (Bench, &'static mut VisualTestContext) {
    cx.executor().allow_parking();
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    cx.run_until_parked();
}

fn text(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.active_text(cx))
        .unwrap_or_default()
}

fn status(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, _| b.status_note().unwrap_or_default().to_owned())
}

/// SPEC-0067 AK-14 (v14): `/fi` and Tab open the Files tab with an empty query; a query without
/// a command leaves Tab to the next tab.
#[gpui::test]
fn tab_completes_a_command_of_search_everywhere(cx: &mut TestAppContext) {
    let root = workspace("command", &[("notes.txt", "alpha\n")]);
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| b.menu_action("GotoAction", window, cx));
    cx.run_until_parked();
    let popup = bench
        .read_with(cx, |b, _| b.everywhere())
        .expect("the popup");
    assert_eq!(popup.read_with(cx, |v, _| v.filter()), Filter::Actions);
    popup.update_in(cx, |v, _, cx| v.set_query("/fi", cx));
    cx.run_until_parked();
    keys(cx, "tab");
    assert_eq!(popup.read_with(cx, |v, _| v.filter()), Filter::Files);
    assert_eq!(popup.read_with(cx, |v, cx| v.query_text(cx)), "");
    // Without a command Tab goes to the next tab, as before.
    popup.update_in(cx, |v, _, cx| v.set_query("alpha", cx));
    cx.run_until_parked();
    keys(cx, "tab");
    assert_eq!(popup.read_with(cx, |v, _| v.filter()), Filter::Symbols);
    assert_eq!(popup.read_with(cx, |v, cx| v.query_text(cx)), "alpha");
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0072 AK-44 (v23): ⌥⌘J offers the two templates; the region template surrounds the
/// caret's line with the indent of the line and selects the description, which typing replaces;
/// one undo takes it back. AK-45: without a list Dump Lookup Element Weights says so.
#[gpui::test]
fn alt_cmd_j_surrounds_with_a_region(cx: &mut TestAppContext) {
    let before = "fn a() {\n    call();\n}\n";
    let root = workspace("surround", &[("lib.rs", before)]);
    let (bench, cx) = window(&root, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open(&root.join("lib.rs"), window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    keys(cx, "down");
    keys(cx, "alt-cmd-j");
    let popup = bench
        .read_with(cx, |b, _| b.jvm_popup())
        .expect("the templates");
    assert_eq!(
        popup.read_with(cx, |p, _| p.items().to_vec()),
        ["region...endregion Comments", "<editor-fold...> Comments"]
    );
    popup.update(cx, |p, cx| {
        p.select(0);
        cx.emit(p.accept());
    });
    cx.run_until_parked();
    assert!(bench.read_with(cx, |b, _| b.jvm_popup()).is_none());
    assert_eq!(
        text(&bench, cx),
        "fn a() {\n    //region Description\n    call();\n    //endregion\n}\n"
    );
    bench.update_in(cx, |b, window, cx| b.focus_editor(window, cx));
    keys(cx, "N a m e");
    assert_eq!(
        text(&bench, cx),
        "fn a() {\n    //region Name\n    call();\n    //endregion\n}\n"
    );
    keys(cx, "cmd-z");
    let undone = text(&bench, cx);
    assert!(
        undone == before || undone.contains("//region Description"),
        "undo takes the typing or the template back: {undone}"
    );

    bench.update_in(cx, |b, window, cx| {
        b.menu_action("DumpLookupElementWeights", window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        status(&bench, cx),
        "Dump Lookup Element Weights needs an open completion list"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0061 AK-38 (v20): a zoomed window draws at the display's scale times the zoom and lays
/// out in its content size divided by it; the zoom is clamped and 1.0 gives the window back.
/// The zoom actions change a setting of every window, so this test sets the window's zoom
/// itself and leaves the setting alone; the next frame gives the window the setting's zoom.
/// That frame is drawn when the update that set the zoom ends (the test platform draws a dirty
/// window then), so the zoom is set and read in one update.
#[gpui::test]
fn zoom_ide_zooms_the_window(cx: &mut TestAppContext) {
    let root = workspace("zoom", &[("notes.txt", "alpha\n")]);
    let (_bench, cx) = window(&root, cx);
    let (scale, size) = cx.update(|window, _| (window.scale_factor(), window.viewport_size()));
    let (zoom, zscale, zsize, clamped) = cx.update(|window, _| {
        window.set_zoom(1.25);
        let zoomed = (window.zoom(), window.scale_factor(), window.viewport_size());
        window.set_zoom(9.0);
        (zoomed.0, zoomed.1, zoomed.2, window.zoom())
    });
    assert_eq!(zoom, 1.25);
    assert!((zscale - scale * 1.25).abs() < 1e-4, "{zscale}");
    assert!(
        (f32::from(zsize.width) - f32::from(size.width) / 1.25).abs() < 0.01,
        "{zsize:?}"
    );
    assert_eq!(clamped, 3.0);
    // The next frame gives the window the zoom of the settings again, 100 % here.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(cx.update(|window, _| window.zoom()), 1.0);
    assert_eq!(cx.update(|window, _| window.viewport_size()), size);
    let _ = std::fs::remove_dir_all(&root);
}
