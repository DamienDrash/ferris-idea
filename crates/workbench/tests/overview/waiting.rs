//! "Waiting for you" in the overview (`SPEC-0392` behaviours 13 to 19): a command of another
//! project's agent allowed once in its row, by the mouse alone and by the keys alone, and
//! everything that must allow nothing. The agent is a fake (a shell script, no model, no network).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ferris_idea_core::KeyboardApproval;
use ferris_idea_core::agent_host::{self, AgentDef, AgentHost, AgentState};
use ferris_idea_uidriver::security::{Actor, Grants, authorize};
use ferris_idea_workbench::WorkbenchView;
use ferris_idea_workbench::appearance::CurrentIdeSettings;
use ferris_idea_workbench::semantics::{self, Effect};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px, size};

use super::window::{alone, click, draw, node, own_folders, press, until, window};

const FAKE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/fake-acp-overview.sh"
);

/// An agent in a project without a window that asks to run `command` (JSON).
struct Asking {
    root: PathBuf,
    host: Arc<AgentHost>,
    id: String,
}

impl Asking {
    fn new(name: &str, command: &str, cx: &mut VisualTestContext) -> Self {
        let (root, _) = own_folders(name);
        std::fs::write(root.join("command.json"), command).unwrap();
        let def = AgentDef {
            id: "fake".into(),
            name: None,
            command: "/bin/sh".into(),
            args: vec![FAKE.into()],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: false,
            adapter: Default::default(),
        };
        let host = agent_host::shared(&root);
        let plan = agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let id = host.start(&def, plan, 4).unwrap();
        let asking = Self { root, host, id };
        asking.ask("go", cx);
        asking
    }

    fn ask(&self, prompt: &str, cx: &mut VisualTestContext) {
        until(cx, 20, "the agent is ready", |_| {
            // Before the first prompt it waits for input, after a turn it is idle; the host takes a
            // prompt in both and in no other state.
            let state = self.host.snapshot(&self.id).unwrap().state;
            matches!(state, AgentState::WaitingForInput | AgentState::Idle)
        });
        self.host.prompt(&self.id, prompt).unwrap();
        until(cx, 20, "the agent asks", |_| !self.pending().is_empty());
    }

    fn pending(&self) -> Vec<u64> {
        let s = self.host.snapshot(&self.id).unwrap();
        s.pending_approvals.iter().map(|p| p.request).collect()
    }

    /// The test id of a part of the row of the first waiting request.
    fn row(&self) -> String {
        let n = self.pending()[0];
        format!("overview-wait-{}-{}-{n}", self.root.display(), self.id)
    }

    fn said(&self, text: &str) -> bool {
        let (_, entries, _) = self.host.read(&self.id, 0, 1000).unwrap();
        entries.iter().any(|e| e.text.contains(text))
    }

    fn clean(self) {
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

/// Also of a test that failed: its request would wait in the next one's overview.
impl Drop for Asking {
    fn drop(&mut self) {
        let _ = self.host.stop(&self.id);
    }
}

/// The window of a project of its own, `at` its size, and the agent that asks.
fn opened(
    name: &str,
    asking: impl FnOnce(&mut VisualTestContext) -> Asking,
    at: (f32, f32),
    cx: &mut TestAppContext,
) -> (
    Entity<WorkbenchView>,
    Asking,
    &'static mut VisualTestContext,
) {
    let (root, settings) = own_folders(name);
    let (bench, cx) = window(&root, &settings, at, cx);
    let asking = asking(cx);
    (bench, asking, cx)
}

fn name_of(cx: &mut VisualTestContext, id: &str) -> String {
    let n = node(cx, id).unwrap_or_else(|| panic!("{id} is drawn and in view"));
    n.node.label().unwrap_or_default().to_owned()
}

/// Moves the clock on; no frame is drawn before it.
fn pass(cx: &mut VisualTestContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    draw(cx);
}

fn row_drawn(cx: &mut VisualTestContext, id: &str) {
    until(cx, 20, "the request stands in the overview", |cx| {
        node(cx, id).is_some()
    });
}

fn driver_may_press(cx: &mut VisualTestContext, id: &str) -> bool {
    let n = node(cx, id).unwrap();
    let driver = Actor::External {
        client: "test".into(),
        session: "s".into(),
    };
    let press = serde_json::from_value(serde_json::json!({"action": "click"})).unwrap();
    authorize(
        &driver,
        &press,
        Some(&n),
        &[],
        &Grants::of(&["ui", "agents"]),
    )
    .is_ok()
}

/// AK-9 with the mouse alone, behaviours 14, 15 and 18: nothing is allowed by a click too early,
/// by one the driver made, and with a part of the row out of view; then exactly this request, once,
/// and its line stays.
#[gpui::test]
fn the_mouse_alone_allows_exactly_what_it_shows(cx: &mut TestAppContext) {
    let _turn = alone();
    let (_bench, asking, cx) = opened(
        "wait-mouse",
        |cx| Asking::new("wait-mouse-other", r#"["rm","-r","target"]"#, cx),
        (1100., 760.),
        cx,
    );
    let row = asking.row();
    let allow = format!("{row}-allow");
    until(cx, 20, "the header counts it", |cx| {
        node(cx, "overview-button")
            .is_some_and(|n| n.node.label().unwrap_or_default().contains("1 task waits"))
    });
    click(cx, "overview-button");
    row_drawn(cx, &row);
    assert_eq!(name_of(cx, &format!("{row}-text")), "rm -r target");
    assert!(name_of(cx, &format!("{row}-folder")).ends_with(", the project folder"));
    assert_eq!(
        name_of(cx, &format!("{row}-warning-0")),
        "Deletes files: rm -r target"
    );
    // Whatever moved last, the resize arms it now.
    cx.simulate_resize(size(px(1110.), px(760.)));
    click(cx, &allow);
    assert_eq!(asking.pending().len(), 1, "too early");
    assert!(name_of(cx, &format!("{row}-note")).contains("not active yet"));
    pass(cx, 800);
    semantics::synthesizing(|| click(cx, &allow));
    assert_eq!(asking.pending().len(), 1, "a click the driver made");
    assert_eq!(node(cx, &allow).unwrap().effects, Some(vec![Effect::Trust]));
    assert!(!driver_may_press(cx, &allow));
    assert!(driver_may_press(cx, &format!("{row}-refuse")));

    // The top of the row out of view, its button in view: in a list lower than the row, then in
    // one with room for it.
    let whole_in_view = |cx: &mut VisualTestContext, id: &str| {
        let n = node(cx, id).unwrap();
        let (all, seen) = (n.node.bounds().unwrap(), n.visible_bounds.unwrap());
        all.height() as f32 - seen.h < 0.5
    };
    let around = 760. - node(cx, "overview-list").unwrap().visible_bounds.unwrap().h;
    for (height, why) in [(148., "taller than the list"), (220., "not in view")] {
        cx.simulate_resize(size(px(1110.), px(around + height)));
        draw(cx);
        let list = node(cx, "overview-list").unwrap().visible_bounds.unwrap();
        let top = node(cx, &row).unwrap().node.bounds().unwrap().y0 as f32;
        let up = top - list.y + 14.;
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(list.x + 40.), px(list.y + 20.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-up))),
            ..Default::default()
        });
        draw(cx);
        assert!(!whole_in_view(cx, &row), "the row is cut at {height}");
        assert!(whole_in_view(cx, &allow), "its button is not at {height}");
        pass(cx, 800);
        click(cx, &allow);
        assert_eq!(asking.pending().len(), 1, "not all of it in view");
        let note = name_of(cx, &format!("{row}-note"));
        assert!(note.contains(why), "{height}: {note}");
    }
    // It was scrolled in by the program: the next click comes too early again.
    assert!(whole_in_view(cx, &row));
    click(cx, &allow);
    assert_eq!(asking.pending().len(), 1, "too early after the scrolling");

    cx.simulate_resize(size(px(1100.), px(760.)));
    draw(cx);
    pass(cx, 800);
    // The click that brings the window to the front.
    let at = node(cx, &allow).unwrap().visible_bounds.unwrap();
    let position = point(px(at.x + at.w / 2.), px(at.y + at.h / 2.));
    cx.simulate_event(gpui::MouseDownEvent {
        position,
        click_count: 1,
        first_mouse: true,
        ..Default::default()
    });
    cx.simulate_mouse_up(position, gpui::MouseButton::Left, Modifiers::none());
    assert_eq!(
        asking.pending().len(),
        1,
        "the window only came to the front"
    );
    pass(cx, 800);
    click(cx, &allow);
    until(cx, 10, "the request is allowed", |_| {
        asking.said("answered 901: yes")
    });
    assert!(name_of(cx, &row).contains("You allowed once: rm -r target"));
    assert!(node(cx, &allow).is_none(), "once");
    assert!(!asking.host.snapshot(&asking.id).unwrap().exited);
    asking.clean();
}

/// AK-10: a long command has no Allow Once before all of it is shown, and showing it does not
/// make the next click count at once.
#[gpui::test]
fn a_long_command_is_shown_whole_first(cx: &mut TestAppContext) {
    let _turn = alone();
    let (_bench, asking, cx) = opened(
        "wait-long",
        |cx| {
            Asking::new(
                "wait-long-other",
                r#""a=1\nb=2\nc=3\nd=4\ne=5\nf=6\nrm -r x""#,
                cx,
            )
        },
        (1440., 900.),
        cx,
    );
    let row = asking.row();
    let (allow, all) = (format!("{row}-allow"), format!("{row}-show-all"));
    click(cx, "overview-button");
    row_drawn(cx, &row);
    assert!(node(cx, &allow).is_none());
    assert_eq!(name_of(cx, &all), "Show All 7 Lines");
    assert!(!name_of(cx, &format!("{row}-text")).contains("rm"));
    pass(cx, 800);
    click(cx, &all);
    assert!(name_of(cx, &format!("{row}-text")).ends_with("rm -r x"));
    click(cx, &allow);
    assert_eq!(asking.pending().len(), 1, "it was only just opened");
    pass(cx, 800);
    click(cx, &allow);
    until(cx, 10, "the request is allowed", |_| {
        asking.said("answered 901: yes")
    });
    asking.clean();
}

/// AK-11 with the keys alone: "Pointer only" says that no key approves; with "Space twice" Return,
/// a held key and a key the driver sent allow nothing, two presses of Space do.
#[gpui::test]
fn the_keys_alone_allow_only_where_the_setting_says(cx: &mut TestAppContext) {
    let _turn = alone();
    let (bench, asking, cx) = opened(
        "wait-keys",
        |cx| Asking::new("wait-keys-other", r#""cargo test""#, cx),
        (1440., 900.),
        cx,
    );
    let row = asking.row();
    let note = format!("{row}-note");
    until(cx, 20, "it is counted", |cx| {
        bench.read_with(cx, |b, _| b.overview_waiting()) == 1
    });
    cx.simulate_keystrokes("alt-cmd-9");
    row_drawn(cx, &row);
    assert_eq!(node(cx, &row).unwrap().node.is_selected(), Some(true));
    // Don't Allow, then Allow Once.
    cx.simulate_keystrokes("tab tab");
    pass(cx, 1100);
    pass(cx, 1100);
    for key in ["space", "space", "enter"] {
        cx.simulate_keystrokes(key);
        draw(cx);
    }
    assert_eq!(asking.pending().len(), 1);
    assert_eq!(
        name_of(cx, &note),
        "Allow needs a click. Keys cannot approve in this setting."
    );

    cx.update(|_, cx| {
        let ide = &mut cx.global_mut::<CurrentIdeSettings>().0;
        ide.ai.sessions.keyboard_approval = KeyboardApproval::SpaceTwice;
    });
    draw(cx);
    pass(cx, 1100);
    cx.simulate_keystrokes("enter");
    assert!(name_of(cx, &note).contains("Return never approves"));
    for _ in 0..2 {
        semantics::synthesizing(|| cx.simulate_keystrokes("space"));
        draw(cx);
    }
    assert!(name_of(cx, &note).contains("sent by a program"));
    for _ in 0..2 {
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("space").unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
        draw(cx);
    }
    assert_eq!(asking.pending().len(), 1);
    pass(cx, 1100);
    cx.simulate_keystrokes("space");
    assert!(name_of(cx, &note).contains("Press Space again"));
    assert_eq!(asking.pending().len(), 1);
    cx.simulate_keystrokes("space");
    until(cx, 10, "Space twice allows", |_| {
        asking.said("answered 901: yes")
    });
    // The keys stay in the list, and lead out.
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.overview_shown()));
    asking.clean();
}

/// AK-17 and behaviour 17: a command with a character nobody sees, and an edit, are not allowed
/// in the row; both can be refused there.
#[gpui::test]
fn what_is_not_shown_as_sent_is_decided_in_the_task(cx: &mut TestAppContext) {
    let _turn = alone();
    let (_bench, asking, cx) = opened(
        "wait-hidden",
        |cx| Asking::new("wait-hidden-other", r#""echo a\u202eb""#, cx),
        (1100., 760.),
        cx,
    );
    let row = asking.row();
    click(cx, "overview-button");
    row_drawn(cx, &row);
    assert!(node(cx, &format!("{row}-allow")).is_none());
    assert!(name_of(cx, &format!("{row}-note")).contains("cannot be shown here"));
    assert_eq!(name_of(cx, &format!("{row}-open")), "Open Task");
    click(cx, &format!("{row}-refuse"));
    until(cx, 10, "it is refused", |_| asking.said("answered 901: no"));
    assert!(name_of(cx, &row).contains("You did not allow it."));

    asking.ask("edit", cx);
    let row = asking.row();
    row_drawn(cx, &row);
    assert!(name_of(cx, &row).contains("wants to edit 1 file"));
    assert!(node(cx, &format!("{row}-allow")).is_none());
    assert_eq!(name_of(cx, &format!("{row}-open")), "Review the Change");
    // By the keys: from the list to the first button, which Space presses.
    let at = node(cx, "overview-waiting")
        .unwrap()
        .visible_bounds
        .unwrap();
    cx.simulate_click(point(px(at.x + 20.), px(at.y + 10.)), Modifiers::none());
    cx.simulate_keystrokes("home down tab");
    draw(cx);
    press(cx, "space");
    until(cx, 10, "it is refused by a key", |_| {
        asking.said("answered 902: no")
    });
    asking.clean();
}

/// AK-8 in the window: a request answered elsewhere is not answered from here, and its row says so.
#[gpui::test]
fn a_request_that_has_gone_is_not_answered(cx: &mut TestAppContext) {
    let _turn = alone();
    let (_bench, asking, cx) = opened(
        "wait-gone",
        |cx| Asking::new("wait-gone-other", r#""cargo test""#, cx),
        (1100., 760.),
        cx,
    );
    let row = asking.row();
    click(cx, "overview-button");
    row_drawn(cx, &row);
    pass(cx, 800);
    // The overview was read before this answer.
    let n = asking.pending()[0];
    let no = agent_host::Choice::Option("no".into());
    asking.host.respond(&asking.id, n, no).unwrap();
    let r = node(cx, &format!("{row}-allow"));
    if let Some(r) = r.and_then(|n| n.visible_bounds) {
        let at = point(px(r.x + r.w / 2.), px(r.y + r.h / 2.));
        cx.simulate_click(at, Modifiers::none());
    }
    until(cx, 10, "the row says so", |cx| {
        name_of(cx, &row).contains("This request has gone")
    });
    until(cx, 10, "the other answer came", |_| {
        asking.said("answered 901: no")
    });
    assert!(!asking.said("answered 901: yes"));
    asking.clean();
}

/// AK-13 in part: at both sizes what is needed to decide is drawn whole: command, folder, warning
/// and every button inside the list.
#[gpui::test]
fn nothing_needed_to_decide_is_cut(cx: &mut TestAppContext) {
    let _turn = alone();
    let (_bench, asking, cx) = opened(
        "wait-sizes",
        |cx| {
            Asking::new(
                "wait-sizes-other",
                r#""rm -r target/debug/deps && cargo test --workspace --no-fail-fast --all-features --locked""#,
                cx,
            )
        },
        (1100., 760.),
        cx,
    );
    let row = asking.row();
    click(cx, "overview-button");
    row_drawn(cx, &row);
    for (w, h) in [(1100., 760.), (1440., 900.)] {
        cx.simulate_resize(size(px(w), px(h)));
        draw(cx);
        let list = node(cx, "overview-list").unwrap().visible_bounds.unwrap();
        for part in [
            "text",
            "folder",
            "warning-0",
            "refuse",
            "allow",
            "open",
            "note",
        ] {
            let id = format!("{row}-{part}");
            let n = node(cx, &id).unwrap_or_else(|| panic!("{id} at {w}x{h}"));
            let (b, v) = (n.node.bounds().unwrap(), n.visible_bounds.unwrap());
            let (bw, bh) = (b.width() as f32, b.height() as f32);
            assert!(
                (bw - v.w).abs() < 1. && (bh - v.h).abs() < 1.,
                "{id}: {b:?} {v:?}"
            );
            assert!(v.x + v.w <= list.x + list.w + 1., "{id} at {w}x{h}");
        }
    }
    asking.clean();
}
