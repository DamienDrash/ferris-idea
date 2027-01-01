//! The budgets of `SPEC-0319` behaviour 41 that the tree bench (`screen_reader.rs`) leaves open
//! (AK-12): the driver's share of typing to frame, the frame a waiting assertion resolves at, and
//! what describing elements costs without a consumer. The project window on GPUI's test platform,
//! a 100,000-line file (`SPEC-0260`) and the driver's host; no window is shown. Times are processor
//! time of this thread, without the system's text shaping, the graphics card and the screen.
//!
//! The absolute figures are no statement about `SPEC-0260`'s budget: that one is measured by
//! `ferris-idea spike-editor` in a window on screen (with the driver: `--driver`). Here the whole
//! project window is drawn for each key, on the test platform; the bare editor beside it shows how
//! much of the figure the window around the editor is. This test guards the driver's share.

use std::time::Duration;

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{EditorView, WorkbenchView};
use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, TestDispatcher,
    VisualTestContext, div, px,
};

use super::*;

/// Submits an assertion that `id` is visible and turns the driver's consumer on as a call of a
/// client does.
fn expect_visible(window: u64, id: &str, cx: &mut App) -> (OpId, oneshot::Receiver<Reply>) {
    let request = Request::selftest(Op::Expect {
        locator: Locator::parse(&format!("id={id}")).unwrap(),
        matcher: Matcher::Visible,
        not: false,
    })
    .with_timeout(Duration::from_secs(180));
    let (tx, rx) = oneshot::channel();
    let host = cx.global_mut::<Host>();
    let op = host.engine.submit(window, request, Instant::now()).unwrap();
    let waiting = Waiting {
        reply: tx,
        workspace: std::path::PathBuf::new(),
        rights: None,
        window,
        stood: None,
    };
    host.replies.insert(op, waiting);
    semantics::set_consumer(Consumer::Driver, true);
    (op, rx)
}

/// p50, p95 and p99 in milliseconds.
fn percentiles(mut all: Vec<f64>) -> [f64; 3] {
    all.sort_by(f64::total_cmp);
    [50, 95, 99].map(|p| all[all.len() * p / 100])
}

fn used() -> Duration {
    ferris_idea_core::thread_cpu::used().expect("the time of the thread")
}

fn ms(since: Duration) -> f64 {
    used().saturating_sub(since).as_secs_f64() * 1000.
}

/// Elements as a window has them, described or not.
struct Rows(usize, bool, usize);

impl Render for Rows {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        self.2 += 1;
        let (described, selected) = (self.1, self.2 % self.0);
        let row = move |i: usize| {
            let row = div().w(px(20.)).h(px(8.));
            if !described {
                return row;
            }
            row.semantics(
                Semantics::new(Role::TreeItem)
                    .name(format!("Row {i}"))
                    .test_id(format!("row-{i}"))
                    .selected(i == selected)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
        };
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .children((0..self.0).map(row))
            .children(semantics::frame_end(false))
    }
}

/// The same keys in a window that holds nothing but the editor, without the driver.
fn bare_editor(file: &std::path::Path, strokes: &[Keystroke], cx: &mut TestAppContext) -> [f64; 3] {
    let text = std::fs::read_to_string(file).unwrap();
    let file = file.to_path_buf();
    let window = cx.add_window(move |_, cx| EditorView::new(&text, Some(file), cx));
    let editor = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1200.), px(900.)));
    editor.update_in(cx, |e, window, cx| {
        window.focus(&e.focus(), cx);
        e.go_to(50_000, 4, cx);
    });
    cx.run_until_parked();
    let mut times = Vec::new();
    for turn in 0..230 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let painted = editor.read_with(cx, |e, _| e.latencies.len());
        let stroke = strokes[turn % strokes.len()].clone();
        let start = used();
        cx.update(|window, cx| window.dispatch_keystroke(stroke, cx));
        if turn >= 30 {
            times.push(ms(start));
        }
        assert!(editor.read_with(cx, |e, _| e.latencies.len()) > painted);
        if turn % 30 == 29 {
            cx.run_until_parked();
        }
    }
    percentiles(times)
}

/// What describing `nodes` elements adds to a frame while nobody reads the tree, p95, and the
/// difference of the two windows without any description (the control).
fn without_a_consumer(nodes: usize, cx: &mut TestAppContext) -> (f64, f64) {
    let mut windows: Vec<&mut VisualTestContext> = [false, true, false]
        .into_iter()
        .map(|described| {
            let window = cx.add_window(move |_, _| Rows(nodes, described, 0));
            let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
            cx.simulate_resize(gpui::size(px(1400.), px(900.)));
            cx
        })
        .collect();
    let mut times = vec![Vec::new(); 3];
    for turn in 0..1030 {
        for step in 0..3 {
            let arm = (turn + step) % 3;
            let took = windows[arm].update(|window, cx| {
                window.refresh();
                let start = used();
                window.draw(cx).clear(cx);
                ms(start)
            });
            if turn >= 30 {
                times[arm].push(took);
            }
        }
    }
    let p95: Vec<f64> = times.into_iter().map(|t| percentiles(t)[1]).collect();
    (p95[1] - p95[0].min(p95[2]), (p95[0] - p95[2]).abs())
}

/// Behaviour 41 in the project window: the driver adds at most 1 ms (p95) to typing to frame, a
/// waiting assertion resolves at the frame after the change, and
/// describing as many elements as that window has adds under 0.1 ms without a consumer. Only a
/// release build says something, so it runs by name. Keystrokes with and without the driver take
/// turns; two turns without are the control.
#[test]
#[ignore = "a measurement: release build"]
fn ak12_typing_and_waiting() {
    typing_and_waiting(&mut TestAppContext::build(TestDispatcher::new(0), None));
}

fn typing_and_waiting(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("ferris-idea-ak12-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project/src")).unwrap();
    let dir = dir.canonicalize().unwrap();
    let root = dir.join("project");
    let big = root.join("src/big.rs");
    std::fs::write(&big, crate::spike::generated().join("\n")).unwrap();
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
    let at = root.clone();
    let handle = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = handle.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| b.open(&big, window, cx));
    cx.run_until_parked();
    let editor = bench
        .read_with(cx, |b, _| b.active_editor_entity())
        .expect("the file is open");
    editor.update(cx, |e, cx| e.go_to(50_000, 4, cx));
    cx.run_until_parked();
    let window = cx.update(|w, _| semantics::window_id(w));
    // A call waits for an element that never comes; it is asked again when its deadline passed.
    let waiting = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            if cx.global::<Host>().engine.pending() == 0 {
                let _ = expect_visible(window, "never", cx);
            }
        })
    };

    let mut strokes = Vec::new();
    for c in "let grüße = 42;".chars() {
        let key = if c == ' ' {
            "space".to_owned()
        } else {
            c.to_string()
        };
        strokes.push(Keystroke {
            modifiers: Modifiers::default(),
            key,
            key_char: Some(c.to_string()),
        });
    }
    strokes.extend(std::iter::repeat_n(
        Keystroke::parse("backspace").unwrap(),
        8,
    ));
    strokes.extend(["down", "enter"].map(|k| Keystroke::parse(k).unwrap()));

    // Without, with the driver, without.
    let mut typed = vec![Vec::new(); 3];
    let mut next_frames = Vec::new();
    let mut frames_per_key = Vec::new();
    let mut nodes = 0;
    for turn in 0..230 {
        let stroke = &strokes[turn % strokes.len()];
        for step in 0..3 {
            let arm = (turn + step) % 3;
            if arm == 1 {
                waiting(cx);
            }
            semantics::set_consumer(Consumer::Driver, arm == 1);
            let painted = editor.read_with(cx, |e, _| e.latencies.len());
            let drawn = |cx: &mut VisualTestContext| {
                cx.update(|w, _| semantics::tree(semantics::window_id(w)).map_or(0, |t| t.frame))
            };
            // The frames the key draws show in the tree's count, so only the driver's turns.
            // Every key meets a window that is drawn.
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let frames = if arm == 1 { drawn(cx) } else { 0 };
            // The key, its effects and the frame that shows it.
            let start = used();
            cx.update(|window, cx| window.dispatch_keystroke(stroke.clone(), cx));
            let took = ms(start);
            // The editor times each key until the frame that shows it is painted.
            assert!(
                editor.read_with(cx, |e, _| e.latencies.len()) > painted,
                "keystroke {turn} was not painted"
            );
            if arm == 1 {
                if turn >= 30 {
                    frames_per_key.push(drawn(cx) - frames);
                }
                // What the next frame does while a call waits: the engine, and the frame it asks
                // for. The test platform delivers no frames, so the test calls it.
                let start = used();
                cx.update(super::advance);
                let advance = ms(start);
                if turn >= 30 {
                    next_frames.push(advance);
                }
                nodes = cx
                    .update(|w, _| semantics::tree(semantics::window_id(w)).map_or(0, |t| t.len()));
            }
            if turn >= 30 {
                typed[arm].push(took);
            }
        }
        // The background work of the edits (the re-parse of 100,000 lines) is not measured; it is
        // settled every thirtieth turn, as when edits queue up during a parse (`SPEC-0260`
        // behaviour 2).
        if turn % 30 == 29 {
            cx.run_until_parked();
        }
    }
    assert!(nodes > 0, "no tree was built");
    assert_eq!(next_frames.len(), 200, "a call waited through every turn");
    let p: Vec<[f64; 3]> = typed.into_iter().map(percentiles).collect();
    let most_frames = frames_per_key.iter().copied().max().unwrap_or(0);
    let frames: u64 = frames_per_key.iter().sum();
    println!(
        "{{\"frames_per_key\":{{\"all\":{frames},\"keys\":{},\"most\":{most_frames}}}}}",
        frames_per_key.len()
    );
    println!(
        "{{\"typing_ms_p50_p95_p99\":{{\"without\":{:.3?},\"driver\":{:.3?},\"without_again\":{:.3?}}},\"next_frame_ms\":{:.3?},\"nodes\":{nodes}}}",
        p[0],
        p[1],
        p[2],
        percentiles(next_frames)
    );

    // A waiting assertion: it stays while nothing changes, and resolves at the frame callback that
    // follows the first frame with the change.
    cx.update(|_, cx| {
        let host = cx.global_mut::<Host>();
        host.engine = Engine::new();
        host.replies.clear();
    });
    let (_, mut reply) = cx.update(|_, cx| expect_visible(window, "settings-close", cx));
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.refresh();
            super::advance(window, cx);
        });
        assert!(reply.try_recv().is_err(), "nothing changed yet");
    }
    let frame = |cx: &mut VisualTestContext| {
        cx.update(|w, _| semantics::tree(semantics::window_id(w)).unwrap().frame)
    };
    let before = frame(cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::SystemSettings, window, cx)
    });
    let changed = frame(cx);
    assert_eq!(changed, before + 1, "one frame showed the change");
    assert!(reply.try_recv().is_err(), "not before the next frame");
    cx.update(super::advance);
    assert!(
        reply.try_recv().expect("resolved").result.is_ok(),
        "the assertion holds"
    );

    println!(
        "{{\"bare_editor_ms_p50_p95_p99\":{:.3?}}}",
        bare_editor(&big, &strokes, cx)
    );

    // The same keys while a screen reader is connected, which gets the lines of the editor.
    bench.update_in(cx, |b, window, cx| {
        b.driver_settings(None, window, cx);
        b.focus_editor(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    let mut read = Vec::new();
    for turn in 0..230 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let painted = editor.read_with(cx, |e, _| e.latencies.len());
        let stroke = strokes[turn % strokes.len()].clone();
        let start = used();
        cx.update(|window, cx| window.dispatch_keystroke(stroke, cx));
        if turn >= 30 {
            read.push(ms(start));
        }
        assert!(editor.read_with(cx, |e, _| e.latencies.len()) > painted);
        if turn % 30 == 29 {
            cx.run_until_parked();
        }
    }
    println!(
        "{{\"screen_reader_ms_p50_p95_p99\":{:.3?}}}",
        percentiles(read)
    );

    let (added, control) = without_a_consumer(nodes, cx);
    let (added_5000, control_5000) = without_a_consumer(5_000, cx);
    println!(
        "{{\"no_consumer_added_ms_p95\":{{\"{nodes}\":{added:.4},\"5000\":{added_5000:.4}}},\"control_ms\":{{\"{nodes}\":{control:.4},\"5000\":{control_5000:.4}}}}}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let without = p[0][1].min(p[2][1]);
    let control_typing = (p[0][1] - p[2][1]).abs();
    assert!(
        control_typing <= 0.5,
        "not measured: typing without the driver differs by {control_typing} ms"
    );
    assert!(
        p[1][1] - without <= 1.,
        "the driver adds {} ms to typing",
        p[1][1] - without
    );
    assert!(
        control <= 0.05,
        "not measured: the control differs by {control} ms"
    );
    assert!(
        added <= 0.1,
        "without a consumer the descriptions add {added} ms"
    );
}
