//! The layout of the mobile IDE (`SPEC-0382` AK-7, AK-8, AK-32 to AK-34).

use ferris_idea_mobile::{
    ControlPlace, FrameBar as B, FrameControl as C, FrameFocus, FrameInsets, FramePlatform,
    FrameRect, FrameWindow, FrameWork, ShellFrame, SizeClass, StripRest, ToolSize, shell_frame,
    size_class, tool_dock,
};

const ALL: [C; 30] = [
    C::ProjectName,
    C::Branch,
    C::Tabs,
    C::Connection,
    C::Position,
    C::StateCell,
    C::More,
    C::Keyboard,
    C::Undo,
    C::Redo,
    C::Search,
    C::Run,
    C::Configuration,
    C::Debug,
    C::Stop,
    C::HideKeyboard,
    C::Escape,
    C::Tab,
    C::CaretLeft,
    C::CaretRight,
    C::ToolProject,
    C::ToolCommit,
    C::ToolAgents,
    C::ToolTerminal,
    C::ToolRun,
    C::ToolDebug,
    C::ToolDatabase,
    C::ToolFind,
    C::ToolProblems,
    C::MoreTools,
];
const LINE: f64 = 21.0;
const BESIDE: Option<ToolSize> = Some(ToolSize::Beside { width: None });

fn rect(x: f64, y: f64, width: f64, height: f64) -> FrameRect {
    FrameRect {
        x,
        y,
        width,
        height,
    }
}

fn right(r: FrameRect) -> f64 {
    r.x + r.width
}

fn bottom(r: FrameRect) -> f64 {
    r.y + r.height
}

fn meets(a: FrameRect, b: FrameRect) -> bool {
    a.x < right(b) - 0.01
        && b.x < right(a) - 0.01
        && a.y < bottom(b) - 0.01
        && b.y < bottom(a) - 0.01
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Left,
    Right,
}
const SIDES: [Side; 2] = [Side::Left, Side::Right];

/// A turned phone; `cut` is (distance from its edge, width, height), centred in the height.
fn turned(
    platform: FramePlatform,
    (width, height): (f64, f64),
    side: Side,
    cut: (f64, f64, f64),
    radius: f64,
) -> FrameWindow {
    let ios = platform == FramePlatform::Ios;
    let x = match side {
        Side::Left => cut.0,
        Side::Right => width - cut.0 - cut.1,
    };
    let (inset, lower) = if ios { (47.0, 21.0) } else { (0.0, 16.0) };
    let (length, thick) = if ios { (134.0, 5.0) } else { (96.0, 4.0) };
    FrameWindow {
        platform,
        width,
        height,
        safe: FrameInsets {
            left: inset,
            top: 0.0,
            right: inset,
            bottom: lower,
        },
        cutout: Some(rect(x, (height - cut.2) / 2.0, cut.1, cut.2)),
        corner_radius: radius,
        indicator: Some(rect(
            (width - length) / 2.0,
            height - 7.0 - thick,
            length,
            thick,
        )),
        keyboard_height: 0.0,
        finger: true,
        text_scale: 1.0,
    }
}

const ISLAND: (f64, f64, f64) = (11.0, 37.0, 125.0);
const HOLE: (f64, f64, f64) = (12.0, 14.0, 14.0);
const NOTCH: (f64, f64, f64) = (0.0, 33.0, 164.0);

fn iphone(side: Side) -> FrameWindow {
    turned(FramePlatform::Ios, (844.0, 390.0), side, ISLAND, 47.0)
}

fn android(side: Side) -> FrameWindow {
    turned(FramePlatform::Android, (780.0, 360.0), side, HOLE, 47.0)
}

fn large(side: Side) -> FrameWindow {
    turned(FramePlatform::Ios, (956.0, 440.0), side, ISLAND, 47.0)
}

/// A window that is not a turned phone.
fn upright(platform: FramePlatform, width: f64, height: f64, top: f64, lower: f64) -> FrameWindow {
    FrameWindow {
        platform,
        width,
        height,
        safe: FrameInsets {
            top,
            bottom: lower,
            ..FrameInsets::default()
        },
        cutout: None,
        corner_radius: 0.0,
        indicator: Some(rect(width / 2.0 - 67.0, height - 12.0, 134.0, 5.0)),
        keyboard_height: 0.0,
        finger: true,
        text_scale: 1.0,
    }
}

fn typing(mut window: FrameWindow, keyboard_height: f64) -> FrameWindow {
    window.keyboard_height = keyboard_height;
    window
}

fn work() -> FrameWork {
    FrameWork {
        focus: FrameFocus::Code,
        tool: None,
        strip_offers: false,
        debugging: false,
        lite: false,
        wired: ALL.to_vec(),
    }
}

fn with_tool(tool: Option<ToolSize>, focus: FrameFocus) -> FrameWork {
    FrameWork {
        tool,
        focus,
        ..work()
    }
}

fn names(frame: &ShellFrame, bar: B) -> Vec<C> {
    frame
        .bars
        .iter()
        .filter(|b| b.bar == bar)
        .flat_map(|b| b.controls.iter().map(|c| c.control))
        .collect()
}

fn bars(frame: &ShellFrame) -> Vec<B> {
    frame.bars.iter().map(|b| b.bar).collect()
}

fn full_lines(area: FrameRect) -> u32 {
    let mut n = 0;
    while f64::from(n + 1) * LINE <= area.height {
        n += 1;
    }
    n
}

// ---- the rules, checked on any frame --------------------------------------------------------

/// Whether the glass with round corners holds the point.
fn on_glass(window: &FrameWindow, x: f64, y: f64) -> bool {
    let r = window.corner_radius;
    let dx = (r - x).max(x - (window.width - r)).max(0.0);
    let dy = (r - y).max(y - (window.height - r)).max(0.0);
    dx.hypot(dy) <= r + 0.01 || dx == 0.0 || dy == 0.0
}

/// The rules of behaviours 50 and 51 this frame breaks.
fn broken(window: &FrameWindow, frame: &ShellFrame) -> Vec<String> {
    let mut found = Vec::new();
    let glass = rect(
        0.0,
        0.0,
        window.width,
        window.height - window.keyboard_height,
    );
    // Chips and code keys fill these two, so the whole area takes touches.
    for bar in &frame.bars {
        let forbidden = [window.cutout, window.indicator];
        if matches!(bar.bar, B::Strip | B::KeyRow)
            && forbidden.iter().flatten().any(|&f| meets(bar.area, f))
        {
            found.push(format!("{:?} under the cut-out or the indicator", bar.bar));
        }
    }
    let controls: Vec<_> = frame.bars.iter().flat_map(|b| &b.controls).collect();
    for (i, c) in controls.iter().enumerate() {
        let (t, m) = (c.touch, c.mark);
        let mut rule = |broken: bool, what: &str| {
            if broken {
                found.push(format!("{:?} {what}: {t:?} {m:?}", c.control));
            }
        };
        let small = t.width < frame.row - 0.01 || t.height < frame.row - 0.01;
        rule(window.finger && small, "smaller than a finger");
        rule(
            t.x < -0.01
                || t.y < -0.01
                || right(t) > right(glass) + 0.01
                || bottom(t) > bottom(glass) + 0.01,
            "outside the window or under the keyboard",
        );
        rule(
            window.cutout.is_some_and(|c| meets(t, c)),
            "under the cut-out",
        );
        rule(
            window.indicator.is_some_and(|i| meets(t, i)),
            "under the indicator",
        );
        rule(
            m.x < t.x - 0.01 || right(m) > right(t) + 0.01,
            "icon outside its target",
        );
        let corners = [
            (m.x, m.y),
            (right(m), m.y),
            (m.x, bottom(m)),
            (right(m), bottom(m)),
        ];
        rule(
            corners.iter().any(|&(x, y)| !on_glass(window, x, y)),
            "icon in a round corner",
        );
        let mut on = 0;
        for a in 0..20 {
            for b in 0..20 {
                let x = t.x + (f64::from(a) + 0.5) / 20.0 * t.width;
                let y = t.y + (f64::from(b) + 0.5) / 20.0 * t.height;
                on += i32::from(on_glass(window, x, y));
            }
        }
        rule(on * 3 < 400 * 2, "less than two thirds on the glass");
        for other in &controls[i + 1..] {
            rule(meets(t, other.touch), &format!("on {:?}", other.control));
            rule(c.control == other.control, "offered twice");
        }
        rule(
            frame.code.is_some_and(|code| meets(t, code)),
            "over the code",
        );
    }
    found
}

/// Every bar with its side (left half, right half or across the middle) and its controls in order.
fn sides(window: &FrameWindow, frame: &ShellFrame) -> Vec<(B, Option<Side>, Vec<C>)> {
    let middle = window.width / 2.0;
    frame
        .bars
        .iter()
        .map(|b| {
            let side = if right(b.area) <= middle {
                Some(Side::Left)
            } else if b.area.x >= middle {
                Some(Side::Right)
            } else {
                None
            };
            (b.bar, side, b.controls.iter().map(|c| c.control).collect())
        })
        .collect()
}

/// Every state of a turned phone.
fn states() -> Vec<(FrameWork, bool)> {
    let mut all = Vec::new();
    let dragged = Some(ToolSize::Beside {
        width: Some(9999.0),
    });
    for tool in [None, BESIDE, dragged, Some(ToolSize::Whole)] {
        for (offers, lite, debugging) in [
            (false, false, false),
            (true, false, true),
            (true, true, false),
        ] {
            let state = FrameWork {
                strip_offers: offers,
                lite,
                debugging,
                ..with_tool(tool, FrameFocus::Code)
            };
            all.push((state, false));
        }
        for focus in [
            FrameFocus::Code,
            FrameFocus::ToolField,
            FrameFocus::Terminal,
        ] {
            all.push((with_tool(tool, focus), true));
        }
    }
    all
}

// ---- numbers --------------------------------------------------------------------------------

#[test]
fn a_turned_phone_reads_with_the_measured_area() {
    for side in SIDES {
        for (window, width, height, share, lines, clear) in [
            (iphone(side), 748.0, 346.0, 0.786, 16, 15),
            (android(side), 684.0, 312.0, 0.760, 14, 14),
            (large(side), 860.0, 396.0, 0.810, 18, 18),
        ] {
            let frame = shell_frame(&window, &work());
            let code = frame.code.expect("the code");
            assert_eq!((code.width, code.height), (width, height), "{side:?}");
            let measured = code.width * code.height / (window.width * window.height);
            assert!((measured - share).abs() < 0.001, "{measured}");
            assert_eq!(full_lines(code), lines);
            assert_eq!(full_lines(frame.caret_area.expect("caret area")), clear);
            assert_eq!(bars(&frame), [B::TopRow, B::LeftRail, B::RightRail]);
            assert_eq!(frame.strip_rest, StripRest::Absent);
            assert!(frame.clock.is_some_and(|c| c.height >= 64.0));
        }
    }
    assert!(shell_frame(&android(Side::Left), &work()).hides_status_bar);
    assert!(!shell_frame(&iphone(Side::Left), &work()).hides_status_bar);
}

#[test]
fn a_turned_phone_types_with_the_measured_lines() {
    for (window, keyboard, left, turned_right, lines, chips) in [
        (iphone as fn(Side) -> _, 171.0, 592.0, 572.0, 10, 2),
        (android, 166.0, 516.0, 510.0, 9, 2),
        (large, 171.0, 704.0, 684.0, 12, 3),
    ] {
        for (side, width) in [(Side::Left, left), (Side::Right, turned_right)] {
            let frame = shell_frame(&typing(window(side), keyboard), &work());
            let code = frame.code.expect("the code");
            assert_eq!(code.width, width, "{side:?}");
            assert_eq!(full_lines(code), lines);
            assert_eq!(frame.chip_rows, chips);
            assert_eq!(bars(&frame), [B::LeftRail, B::Strip, B::KeyRow]);
            let keys = frame.bars[2].area;
            assert!(keys.height >= 2.0 * frame.row, "two rows of code keys");
            assert_eq!(keys.width, 4.0 * frame.row);
            assert_eq!(
                names(&frame, B::LeftRail),
                [C::HideKeyboard, C::Undo, C::Redo]
            );
            assert_eq!(names(&frame, B::Strip), [C::StateCell]);
        }
    }
}

#[test]
fn a_wide_notch_keeps_three_quarters_for_the_code() {
    for side in SIDES {
        let window = turned(FramePlatform::Ios, (844.0, 390.0), side, NOTCH, 47.0);
        let frame = shell_frame(&window, &work());
        let code = frame.code.expect("the code");
        assert!(code.width * code.height >= 0.75 * 844.0 * 390.0, "{code:?}");
        assert_eq!(broken(&window, &frame), Vec::<String>::new());
    }
}

#[test]
fn the_tool_window_stands_beside_the_code() {
    for (window, width) in [
        (iphone(Side::Left), 314.0),
        (android(Side::Left), 287.0),
        (large(Side::Right), 340.0),
    ] {
        let frame = shell_frame(&window, &with_tool(BESIDE, FrameFocus::Code));
        let (tool, code) = (frame.tool.expect("tool"), frame.code.expect("code"));
        assert_eq!(tool.width, width);
        assert!(code.width > tool.width && right(tool) == code.x);
        assert!(names(&frame, B::TopRow).contains(&C::StateCell));
    }
    let width = |wish: f64| {
        let tool = Some(ToolSize::Beside { width: Some(wish) });
        let frame = shell_frame(&iphone(Side::Left), &with_tool(tool, FrameFocus::Code));
        frame.tool.expect("tool").width
    };
    assert_eq!(
        [width(10.0), width(400.0), width(9999.0)],
        [264.0, 400.0, 508.0]
    );
}

#[test]
fn a_whole_tool_window_leaves_the_state_cell_in_its_place() {
    let window = iphone(Side::Left);
    let cell = |work: &FrameWork| {
        let frame = shell_frame(&window, work);
        let all = frame.bars.into_iter().flat_map(|b| b.controls);
        all.into_iter()
            .find(|c| c.control == C::StateCell)
            .expect("the state cell")
            .touch
    };
    let whole = with_tool(Some(ToolSize::Whole), FrameFocus::Code);
    assert_eq!(cell(&whole), cell(&work()));
    assert_eq!(cell(&with_tool(BESIDE, FrameFocus::Code)), cell(&work()));
    assert_eq!(shell_frame(&window, &whole).code, None);
}

#[test]
fn typing_in_a_tool_window_gives_it_the_middle() {
    let window = typing(iphone(Side::Right), 171.0);
    let field = shell_frame(&window, &with_tool(BESIDE, FrameFocus::ToolField));
    assert_eq!((field.code, field.tool_title), (None, true));
    // The title row begins beside the left keys, clear of the round corner (it was at 24).
    assert_eq!(field.tool, Some(rect(44.0, 0.0, 572.0, 219.0)));
    assert_eq!(
        names(&field, B::LeftRail),
        [C::HideKeyboard, C::CaretLeft, C::CaretRight]
    );
    let terminal = shell_frame(&window, &with_tool(BESIDE, FrameFocus::Terminal));
    assert!(!terminal.tool_title && full_lines(terminal.tool.expect("tool")) >= 8);
    assert_eq!(
        names(&terminal, B::LeftRail),
        [C::HideKeyboard, C::Escape, C::Tab]
    );
}

#[test]
fn the_strip_comes_under_the_code_and_moves_no_rail() {
    let window = iphone(Side::Left);
    let offers = FrameWork {
        strip_offers: true,
        ..work()
    };
    let (rest, with) = (shell_frame(&window, &work()), shell_frame(&window, &offers));
    assert_eq!(rest.bars[..], with.bars[..3]);
    assert_eq!(with.bars[3].area, rect(52.0, 325.0, 748.0, 44.0));
    assert_eq!(with.code.expect("the code").height, 281.0);
}

#[test]
fn a_phone_upright_has_three_bars_and_two_while_typing() {
    let window = upright(FramePlatform::Ios, 390.0, 844.0, 47.0, 34.0);
    let frame = shell_frame(&window, &work());
    assert_eq!(
        bars(&frame),
        [B::Header, B::TabRow, B::Strip, B::CommandBar, B::ToolBar]
    );
    assert_eq!(frame.code, Some(rect(0.0, 135.0, 390.0, 529.0)));
    assert_eq!(frame.strip_rest, StripRest::ConnectionAndPosition);
    assert_eq!(
        names(&frame, B::CommandBar),
        [C::Run, C::Configuration, C::Stop, C::Search, C::Undo]
    );
    assert_eq!(
        names(&frame, B::ToolBar),
        [
            C::ToolProject,
            C::ToolCommit,
            C::ToolAgents,
            C::ToolRun,
            C::ToolTerminal,
            C::MoreTools,
            C::Keyboard
        ]
    );
    let frame = shell_frame(&typing(window.clone(), 280.0), &work());
    assert_eq!(bars(&frame), [B::Header, B::TabRow, B::Strip, B::KeyRow]);
    assert_eq!(names(&frame, B::KeyRow), [C::HideKeyboard]);
    assert_eq!(names(&frame, B::Strip), [C::StateCell]);
    let terminal = with_tool(BESIDE, FrameFocus::Terminal);
    let frame = shell_frame(&typing(window, 280.0), &terminal);
    assert_eq!(bars(&frame), [B::Header, B::Strip, B::KeyRow]);
    let output = frame.tool.expect("the terminal").height - frame.row;
    assert!(output >= 8.0 * LINE, "{output}");
}

#[test]
fn foldable_and_tablet_have_their_bars() {
    let fold = upright(FramePlatform::Android, 673.0, 841.0, 28.0, 20.0);
    let frame = shell_frame(&fold, &work());
    let expected = [
        B::Header,
        B::LeftRail,
        B::TabRow,
        B::CommandBar,
        B::Strip,
        B::StatusBar,
    ];
    assert_eq!(
        (frame.class, bars(&frame)),
        (SizeClass::Medium, expected.to_vec())
    );
    assert_eq!(frame.strip_rest, StripRest::PathAndScope);
    assert_eq!(
        names(&frame, B::Header),
        [C::ProjectName, C::Branch, C::More]
    );

    for (width, height, class) in [
        (834.0, 1194.0, SizeClass::Medium),
        (1194.0, 834.0, SizeClass::Expanded),
    ] {
        let mut tablet = upright(FramePlatform::Ios, width, height, 24.0, 20.0);
        let frame = shell_frame(&tablet, &work());
        assert_eq!(frame.class, class);
        assert!(!bars(&frame).contains(&B::CommandBar));
        assert!(names(&frame, B::Header).contains(&C::Run));
        assert!(!bars(&frame).contains(&B::StatusBar));
        assert_eq!(frame.strip_rest, StripRest::PathAndScope);
        tablet.finger = false;
        let frame = shell_frame(&tablet, &work());
        assert!(!bars(&frame).contains(&B::Strip));
        assert!(names(&frame, B::StatusBar).contains(&C::StateCell));
    }
}

/// From 700 wide path, connection, state cell and position share one row of a finger's height; under it
/// the strip shares its row with the command bar and the status bar stays.
#[test]
fn a_tablet_has_one_row_at_the_lower_edge() {
    let end = [C::Connection, C::StateCell, C::Position];
    for platform in [FramePlatform::Ios, FramePlatform::Android] {
        for (width, one) in [(699.0, false), (700.0, true), (834.0, true), (1366.0, true)] {
            let window = upright(platform, width, 1000.0, 24.0, 20.0);
            let frame = shell_frame(&window, &work());
            assert_eq!(!bars(&frame).contains(&B::StatusBar), one, "{width}");
            if !one {
                continue;
            }
            for text_scale in [1.0, 1.5, 3.2] {
                let mut window = window.clone();
                window.text_scale = text_scale;
                let frame = shell_frame(&window, &work());
                let strip = frame.bars.iter().find(|b| b.bar == B::Strip).unwrap();
                assert_eq!(strip.area, rect(0.0, 980.0 - frame.row, width, frame.row));
                assert_eq!(bottom(frame.code.unwrap()), strip.area.y);
                assert_eq!(names(&frame, B::Strip), end);
                // The path keeps the left half, the controls end at the right edge.
                assert!(strip.controls[0].touch.x >= width / 2.0);
                assert_eq!(right(strip.controls[2].touch), width);
                assert_eq!(broken(&window, &frame), Vec::<String>::new());

                // Typing moves none of them sideways; chips take only the connection's place.
                let typed = shell_frame(&typing(window.clone(), 300.0), &work());
                let across = |f: &ShellFrame| -> Vec<(C, f64, f64)> {
                    let strip = f.bars.iter().find(|b| b.bar == B::Strip).unwrap();
                    let place = |c: &ControlPlace| (c.control, c.touch.x, c.touch.width);
                    strip.controls.iter().map(place).collect()
                };
                assert_eq!(across(&typed), across(&frame));
                let offers = FrameWork {
                    strip_offers: true,
                    ..work()
                };
                assert_eq!(across(&shell_frame(&window, &offers)), across(&frame)[1..]);
            }
        }
    }
}

#[test]
fn a_tool_window_of_a_tablet_stands_beside_the_code() {
    let beside = |width| ToolSize::Beside { width };
    for (width, height, expected) in [
        (673.0, 841.0, 264.0),
        (834.0, 1194.0, 294.0),
        (1194.0, 834.0, 340.0),
        // An open foldable's least width: the editor keeps its 320.
        (560.0, 800.0, 180.0),
    ] {
        let window = upright(FramePlatform::Android, width, height, 24.0, 20.0);
        let frame = shell_frame(&window, &work());
        let whole = frame.code.unwrap();
        for dragged in [None, Some(100.0), Some(300.0), Some(5000.0)] {
            let dock = tool_dock(&frame, beside(dragged)).unwrap();
            let (tabs, code) = (dock.tabs.unwrap(), dock.code.unwrap());
            assert_eq!(right(dock.tool), code.x);
            assert_eq!((right(code), bottom(code)), (right(whole), bottom(whole)));
            assert_eq!(bottom(dock.tool), bottom(code));
            assert_eq!(
                (dock.tool.y, tabs.x, bottom(tabs)),
                (tabs.y, code.x, code.y)
            );
            assert!(code.width >= 320.0 && code.width >= whole.width / 2.0);
            if dragged.is_none() {
                assert_eq!(dock.tool.width, expected);
            }
        }
        let dock = tool_dock(&frame, ToolSize::Whole).unwrap();
        assert_eq!((dock.tabs, dock.code), (None, None));
        assert_eq!(
            (dock.tool.width, bottom(dock.tool)),
            (whole.width, bottom(whole))
        );
    }
    let phone = upright(FramePlatform::Android, 412.0, 915.0, 24.0, 24.0);
    assert_eq!(tool_dock(&shell_frame(&phone, &work()), beside(None)), None);
}

#[test]
fn the_classes_change_at_their_limits() {
    for (width, height, class) in [
        (559.0, 800.0, SizeClass::Compact),
        (560.0, 800.0, SizeClass::Medium),
        (899.0, 800.0, SizeClass::Medium),
        (900.0, 800.0, SizeClass::Expanded),
        (900.0, 479.0, SizeClass::Short),
        (900.0, 480.0, SizeClass::Expanded),
        (560.0, 479.0, SizeClass::Short),
        (559.0, 479.0, SizeClass::Compact),
    ] {
        let window = upright(FramePlatform::Ios, width, height, 0.0, 0.0);
        assert_eq!(size_class(&window), class, "{width}x{height}");
        assert_eq!(
            size_class(&typing(window, 300.0)),
            class,
            "with the keyboard"
        );
    }
}

// ---- the rules over many windows ------------------------------------------------------------

#[test]
fn no_target_meets_a_forbidden_area() {
    let sizes = [
        (568.0, 320.0),
        (667.0, 375.0),
        (780.0, 360.0),
        (812.0, 375.0),
        (844.0, 390.0),
        (852.0, 393.0),
        (874.0, 402.0),
        (932.0, 430.0),
        (956.0, 440.0),
    ];
    let mut checked = 0;
    for platform in [FramePlatform::Ios, FramePlatform::Android] {
        for size in sizes {
            for (cut, radii) in [
                (ISLAND, &[47.0, 55.0, 62.0][..]),
                ((14.0, 37.0, 125.0), &[55.0, 62.0]),
                (HOLE, &[0.0, 20.0, 47.0]),
                (NOTCH, &[0.0, 39.0, 47.0, 53.0]),
            ] {
                for &radius in radii {
                    // No glass is rounder than its height allows (62 on phones from 402).
                    let most = match size.1 {
                        h if h < 360.0 => 20.0,
                        h if h < 375.0 => 47.0,
                        h if h < 400.0 => 55.0,
                        _ => 62.0,
                    };
                    if radius > most {
                        continue;
                    }
                    for side in SIDES {
                        for corner in [false, true] {
                            let mut window = turned(platform, size, side, cut, radius);
                            window.safe.left = 0.0;
                            window.safe.right = 0.0;
                            if corner {
                                window.cutout = Some(rect(size.0 - 40.0, 14.0, 14.0, 14.0));
                            }
                            for (state, types) in states() {
                                let keyboard = if types { size.1 * 0.45 } else { 0.0 };
                                let window = typing(window.clone(), keyboard);
                                let frame = shell_frame(&window, &state);
                                let broken = broken(&window, &frame);
                                assert!(broken.is_empty(), "{window:?} {state:?}: {broken:#?}");
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 5000, "{checked}");
    for (width, height) in [
        (320.0, 568.0),
        (360.0, 780.0),
        (390.0, 844.0),
        (440.0, 956.0),
        (673.0, 841.0),
        (841.0, 673.0),
        (834.0, 1194.0),
        (1194.0, 834.0),
        (1366.0, 1024.0),
    ] {
        for platform in [FramePlatform::Ios, FramePlatform::Android] {
            for (state, types) in states() {
                let window = upright(platform, width, height, 28.0, 20.0);
                let window = typing(window, if types { 290.0 } else { 0.0 });
                let frame = shell_frame(&window, &state);
                assert_eq!(broken(&window, &frame), Vec::<String>::new(), "{window:?}");
            }
        }
    }
}

/// The checker itself: a control moved into each forbidden area is found.
#[test]
fn the_check_sees_a_broken_frame() {
    let window = iphone(Side::Left);
    let good = shell_frame(&window, &work());
    assert_eq!(broken(&window, &good), Vec::<String>::new());
    for (touch, what) in [
        (rect(0.0, 100.0, 52.0, 44.0), "under the cut-out"),
        (rect(400.0, 346.0, 44.0, 44.0), "under the indicator"),
        (rect(0.0, 0.0, 44.0, 30.0), "smaller than a finger"),
        (rect(820.0, 0.0, 44.0, 44.0), "outside the window"),
        (rect(300.0, 100.0, 44.0, 44.0), "over the code"),
    ] {
        let mut frame = good.clone();
        let control = &mut frame.bars[1].controls[0];
        control.touch = touch;
        let found = broken(&window, &frame);
        assert!(found.iter().any(|f| f.contains(what)), "{what}: {found:?}");
    }
    let mut frame = good.clone();
    frame.bars[1].controls[0].mark = rect(2.0, 2.0, 20.0, 20.0);
    assert!(broken(&window, &frame)[0].contains("icon in a round corner"));
}

#[test]
fn turning_the_phone_changes_no_side_and_no_order() {
    for window in [iphone as fn(Side) -> FrameWindow, android, large] {
        for (state, types) in states() {
            let keyboard = if types { 171.0 } else { 0.0 };
            let [left, right] = SIDES.map(|side| {
                let window = typing(window(side), keyboard);
                sides(&window, &shell_frame(&window, &state))
            });
            assert_eq!(left, right, "{state:?}");
        }
    }
}

#[test]
fn a_control_without_an_action_is_not_offered() {
    let windows = [
        iphone(Side::Left),
        typing(iphone(Side::Left), 171.0),
        upright(FramePlatform::Ios, 390.0, 844.0, 47.0, 34.0),
        upright(FramePlatform::Ios, 834.0, 1194.0, 24.0, 20.0),
    ];
    for window in &windows {
        let offered = |wired: &[C]| -> Vec<C> {
            let state = FrameWork {
                wired: wired.to_vec(),
                ..work()
            };
            let frame = shell_frame(window, &state);
            assert_eq!(broken(window, &frame), Vec::<String>::new());
            frame
                .bars
                .iter()
                .flat_map(|b| b.controls.iter().map(|c| c.control))
                .collect()
        };
        assert_eq!(offered(&[]), []);
        for out in ALL {
            let wired: Vec<C> = ALL.into_iter().filter(|c| *c != out).collect();
            assert!(!offered(&wired).contains(&out), "{out:?}");
        }
    }
}

#[test]
fn a_window_lower_than_its_rail_drops_the_least_needed() {
    let window = turned(
        FramePlatform::Android,
        (800.0, 200.0),
        Side::Left,
        HOLE,
        0.0,
    );
    let frame = shell_frame(&window, &work());
    assert_eq!(broken(&window, &frame), Vec::<String>::new());
    let right = names(&frame, B::RightRail);
    assert_eq!(right, [C::More, C::Search, C::Run, C::Stop]);
}

#[test]
fn a_cut_out_at_the_upper_edge_moves_the_layout_down() {
    let mut window = android(Side::Left);
    window.cutout = Some(rect(380.0, 10.0, 14.0, 14.0));
    let frame = shell_frame(&window, &work());
    assert!(frame.bars.iter().all(|b| b.area.y >= 24.0));
    assert_eq!(broken(&window, &frame), Vec::<String>::new());
}

#[test]
fn a_debug_session_takes_the_place_of_run() {
    let state = FrameWork {
        debugging: true,
        ..work()
    };
    for window in [
        iphone(Side::Left),
        upright(FramePlatform::Android, 360.0, 780.0, 28.0, 20.0),
    ] {
        let frame = shell_frame(&window, &state);
        let all: Vec<C> = [B::LeftRail, B::ToolBar]
            .into_iter()
            .flat_map(|bar| names(&frame, bar))
            .collect();
        assert!(all.contains(&C::ToolDebug) && !all.contains(&C::ToolRun));
    }
}
