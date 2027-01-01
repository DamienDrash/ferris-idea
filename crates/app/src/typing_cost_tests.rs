//! Where the time of a key goes in the project window (`SPEC-0260`): the key with its frame, the
//! frame alone, and a caret movement, for 1,000, 10,000 and 100,000 lines. Processor time of this
//! thread on GPUI's test platform, without the system's text shaping, the graphics card and the
//! screen; no window is shown. What is spent here a window on screen spends too, so the budget of
//! `SPEC-0260` for a key and its frame is an upper bound for it.

use std::path::Path;
use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{EditorView, WorkbenchView};
use gpui::{Entity, Keystroke, TestAppContext, TestDispatcher, VisualTestContext, px};

fn used() -> Duration {
    ferris_idea_core::thread_cpu::used().expect("the time of the thread")
}

fn ms(since: Duration) -> f64 {
    used().saturating_sub(since).as_secs_f64() * 1000.
}

/// p50 and p95 in milliseconds.
fn percentiles(mut all: Vec<f64>) -> [f64; 2] {
    all.sort_by(f64::total_cmp);
    [50, 95].map(|p| all[all.len() * p / 100])
}

/// The project window with a Markdown file as large as a preview may be, shown in Split.
fn document<'a>(dir: &Path, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
    let root = dir.join("document");
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("large.md");
    let part = "## Shelf\n\nBooks of the *old* town, see [the notes](notes.md).\n\n| Day | From |\n|:--|--:|\n| Friday | 10:00 |\n\n";
    std::fs::write(&file, part.repeat((1 << 20) / part.len() - 40)).unwrap();
    let handle = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = handle.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1700.), px(860.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        b.open(&file, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| {
        b.set_preview_view(ferris_idea_core::PreviewView::Split, window, cx);
    });
    bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("the file is open")
        .update(cx, |e, cx| e.go_to(42, 4, cx));
    for _ in 0..4 {
        cx.run_until_parked();
        redraw(cx);
    }
    let shown = bench.read_with(cx, |b, cx| {
        b.preview_pane(cx).is_some_and(|p| p.read(cx).up_to_date())
    });
    assert!(shown, "the preview is beside the code");
    cx
}

/// The project window with a generated Rust file of `lines` lines open, the caret in its middle.
fn project<'a>(
    dir: &Path,
    lines: usize,
    cx: &'a mut TestAppContext,
) -> (Entity<EditorView>, &'a mut VisualTestContext) {
    let root = dir.join(format!("project{lines}"));
    std::fs::create_dir_all(root.join("src")).unwrap();
    let file = root.join("src/big.rs");
    std::fs::write(&file, crate::spike::generated()[..lines].join("\n")).unwrap();
    let handle = cx.add_window(move |_, cx| WorkbenchView::new(&root, cx));
    let bench = handle.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    cx.run_until_parked();
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("the file is open");
    editor.update(cx, |e, cx| e.go_to(lines / 2, 4, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn press(key: &'static str, cx: &mut VisualTestContext) -> f64 {
    let stroke = Keystroke {
        key_char: (key.len() == 1).then(|| key.to_owned()),
        ..Keystroke::parse(key).unwrap()
    };
    let start = used();
    cx.update(|window, cx| window.dispatch_keystroke(stroke, cx));
    ms(start)
}

fn redraw(cx: &mut VisualTestContext) -> f64 {
    let start = used();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    ms(start)
}

/// The budget of `SPEC-0260` for a key and its frame, p50 and p95 in milliseconds.
const BUDGET: [f64; 2] = [8., 16.];

fn assert_in_budget(what: &str, lines: usize, measured: [f64; 2]) {
    assert!(
        measured[0] <= BUDGET[0] && measured[1] <= BUDGET[1],
        "{what} in {lines} lines takes {measured:.1?} ms, more than {BUDGET:?}"
    );
}

/// Only a release build says something, so it runs by name.
#[test]
#[ignore = "a measurement: release build"]
fn where_a_key_goes() {
    let mut cx = TestAppContext::build(TestDispatcher::new(0), None);
    let dir = std::env::temp_dir().join(format!("ferris-idea-typing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        assert!(ferris_idea_workbench::fonts::register(cx));
        cx.set_global(IdeSettingsFile(dir.join("settings.toml")));
        cx.set_global(ThemeFile(dir.join("theme")));
        let mut ide = ferris_idea_core::IdeSettings::default();
        // No test starts the Claude Code of this computer.
        ide.ai.claude_program = "/nonexistent/claude".into();
        cx.set_global(CurrentIdeSettings(ide));
        super::install(cx);
    });
    let turns: usize = std::env::var("TYPING_TURNS").map_or(100, |t| t.parse().unwrap());
    let sizes = std::env::var("TYPING_LINES").unwrap_or("1000,10000,100000".into());
    for lines in sizes.split(',').map(|n| n.parse().unwrap()) {
        let (editor, cx) = project(&dir, lines, &mut cx);
        let settled = percentiles((0..turns).map(|_| redraw(cx)).collect());
        println!("{lines} frame, tree settled: {settled:.3?}");
        let status = editor.read_with(cx, |e, _| {
            let start = used();
            let s = e.status();
            (s.problems, ms(start))
        });
        println!("{lines} problems and status(): {status:?}");
        // The tree is settled, so the breadcrumbs are looked up for each place.
        println!("{lines} phase arrow");
        let keys = ["right", "left", "down", "up"];
        let arrows = percentiles((0..turns).map(|t| press(keys[t % 4], cx)).collect());
        println!("{lines} arrow key: {arrows:.3?}");
        // Letters while a parse runs: the breadcrumbs are empty then.
        println!("{lines} phase letters");
        let mut letters = Vec::new();
        for t in 0..turns {
            letters.push(press(if t % 2 == 0 { "a" } else { "backspace" }, cx));
        }
        let letters = percentiles(letters);
        println!("{lines} letter, parse running: {letters:.3?}");
        let during = percentiles((0..turns).map(|_| redraw(cx)).collect());
        println!("{lines} frame, parse running: {during:.3?}");
        let start = std::time::Instant::now();
        cx.run_until_parked();
        println!("{lines} settling {turns} edits: {:?}", start.elapsed());
        // Each letter meets a settled tree, as when somebody types slowly.
        let mut slow = Vec::new();
        for t in 0..turns.min(12) {
            slow.push(press(if t % 2 == 0 { "a" } else { "backspace" }, cx));
            cx.run_until_parked();
        }
        println!(
            "{lines} letter, tree settled before: {:.3?}",
            percentiles(slow)
        );
        assert_in_budget("an arrow key", lines, arrows);
        assert_in_budget("a letter", lines, letters);
    }
    // SPEC-0394 AK-16: with the preview beside a large document, slowly enough that every letter also
    // meets a preview renewed since the last one.
    let cx = document(&dir, &mut cx);
    let mut letters = Vec::new();
    for t in 0..turns {
        letters.push(press(if t % 2 == 0 { "a" } else { "backspace" }, cx));
        if t % 5 == 0 {
            cx.executor().advance_clock(Duration::from_millis(1100));
            cx.run_until_parked();
        }
    }
    let letters = percentiles(letters);
    println!("letter with a preview in Split: {letters:.3?}");
    assert_in_budget("a letter beside a preview", 9000, letters);
    let _ = std::fs::remove_dir_all(&dir);
}
