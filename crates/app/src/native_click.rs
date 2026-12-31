//! Real mouse clicks for the window self-test (`SPEC-0275` behaviour 12, `SPEC-0319` behaviours 20a
//! and 20c).
//!
//! On macOS the clicks are native `NSEvent`s posted to the application's event queue, so they take
//! the same way as a click of the user: the window, the toolkit's view (`rightMouseDown:`,
//! `mouseDown:` with Control held) and the toolkit's translation into its own events. Nothing
//! leaves the process: the events are posted to this application only, not to the system.
//!
//! On Linux (X11 and Wayland) the clicks are the toolkit's own pointer events, handed to the
//! window's input handler — the handler gpui's X11 and Wayland layers call for a real click — after
//! the current frame, as the platform would deliver them. Nothing goes to the X server or the
//! compositor: no XTEST, no event sent through the X server, no virtual pointer, so no other client
//! and no other window can receive them (UISEC-9). The way is `Window::dispatch_event`, called in
//! this file only and for pointer events only ([`dispatch_pointer`]).

/// The kind of click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// The primary button, `count` times in a row (2: a double click).
    Left(usize),
    /// The secondary button (right button, or a two-finger click on a trackpad).
    Right,
    /// The primary button with Control held: a secondary click on macOS.
    ControlLeft,
    /// The primary button, that many times in a row, with these modifiers held (⌥-click on a
    /// stripe button, SPEC-0061 behaviour 50).
    With(usize, gpui::Modifiers),
}

/// The flags AppKit sets on an event while `m` is held.
#[cfg(target_os = "macos")]
fn modifier_flags(m: gpui::Modifiers) -> objc2_app_kit::NSEventModifierFlags {
    use objc2_app_kit::NSEventModifierFlags as Flags;
    [
        (m.control, Flags::Control),
        (m.alt, Flags::Option),
        (m.shift, Flags::Shift),
        (m.platform, Flags::Command),
        (m.function, Flags::Function),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(Flags::empty(), |all, (_, flag)| all | flag)
}

/// Posts `click` at `x`, `y` (window coordinates with the origin at the top left of the content)
/// to the key window, or the first window. Returns whether the events were posted.
#[cfg(target_os = "macos")]
pub fn post(_window: &mut gpui::Window, _cx: &mut gpui::App, x: f32, y: f32, click: Click) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::NSPoint;

    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app
        .keyWindow()
        .or_else(|| app.mainWindow())
        .or_else(|| app.windows().firstObject())
    else {
        return false;
    };
    let Some(content) = window.contentView() else {
        return false;
    };
    // AppKit counts from the bottom left.
    let at = NSPoint::new(f64::from(x), content.frame().size.height - f64::from(y));
    let number = window.windowNumber();
    let (down, up, flags, count) = match click {
        Click::Left(n) => (
            NSEventType::LeftMouseDown,
            NSEventType::LeftMouseUp,
            NSEventModifierFlags::empty(),
            n.max(1),
        ),
        Click::Right => (
            NSEventType::RightMouseDown,
            NSEventType::RightMouseUp,
            NSEventModifierFlags::empty(),
            1,
        ),
        Click::ControlLeft => (
            NSEventType::LeftMouseDown,
            NSEventType::LeftMouseUp,
            NSEventModifierFlags::Control,
            1,
        ),
        Click::With(n, m) => (
            NSEventType::LeftMouseDown,
            NSEventType::LeftMouseUp,
            modifier_flags(m),
            n.max(1),
        ),
    };
    let event = |kind: NSEventType, clicks: usize| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            at,
            flags,
            0.0,
            number,
            None,
            0,
            clicks as isize,
            1.0,
        )
    };
    let button = i64::from(click == Click::Right);
    for clicks in 1..=count {
        for kind in [down, up] {
            let Some(e) = event(kind, clicks) else {
                return false;
            };
            // An event made by `mouseEventWithType` reports button number 0 whatever its type;
            // the hardware sends 1 for the secondary button, so it is set the way it would be.
            let Some(e) = with_button_number(&e, button) else {
                return false;
            };
            app.postEvent_atStart(&e, false);
        }
    }
    true
}

/// A copy of `event` with the button number `button`, as the hardware sets it.
#[cfg(target_os = "macos")]
fn with_button_number(
    event: &objc2_app_kit::NSEvent,
    button: i64,
) -> Option<objc2::rc::Retained<objc2_app_kit::NSEvent>> {
    use objc2::encode::{Encoding, RefEncode};
    use objc2::runtime::AnyClass;
    use std::ffi::c_void;

    /// The opaque `CGEvent`, typed so the runtime's type check of the message send passes.
    #[repr(C)]
    struct CgEvent([u8; 0]);
    // SAFETY: the encoding of `CGEventRef` (`^{__CGEvent=}`).
    unsafe impl RefEncode for CgEvent {
        const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateCopy(event: *const c_void) -> *mut c_void;
        fn CGEventSetIntegerValueField(event: *mut c_void, field: u32, value: i64);
        fn CFRelease(cf: *const c_void);
    }
    /// `kCGMouseEventButtonNumber`.
    const BUTTON_NUMBER: u32 = 3;
    // SAFETY: `CGEvent` returns the event's own CGEventRef (not retained, valid while `event`
    // lives); the copy is ours and released after `eventWithCGEvent:` retained what it needs.
    unsafe {
        let cg: *const CgEvent = objc2::msg_send![event, CGEvent];
        if cg.is_null() {
            return None;
        }
        let copy = CGEventCreateCopy(cg.cast());
        if copy.is_null() {
            return None;
        }
        CGEventSetIntegerValueField(copy, BUTTON_NUMBER, button);
        let class = AnyClass::get(c"NSEvent")?;
        let made: Option<objc2::rc::Retained<objc2_app_kit::NSEvent>> =
            objc2::msg_send![class, eventWithCGEvent: copy.cast::<CgEvent>().cast_const()];
        CFRelease(copy);
        made
    }
}

/// Delivers `click` at `x`, `y` (window coordinates, origin at the top left of the content) into
/// `window` after the current frame, through the window's own input handler (module comment).
/// Returns whether the events were queued.
#[cfg(not(target_os = "macos"))]
pub fn post(window: &mut gpui::Window, cx: &mut gpui::App, x: f32, y: f32, click: Click) -> bool {
    deliver_later(window, cx, pointer_inputs(x, y, Some(click)));
    true
}

/// The toolkit events a click (or, with `None`, a pointer coming to rest) at `x`, `y` consists of,
/// in the order gpui's X11 and Wayland layers hand them to the window for real input: the pointer
/// moves there, then each press and release with its click count (a double click is a press and
/// release with count 1, then with count 2). A Control-click carries Control on its events and
/// ends with a move without it, as releasing the key would leave the window's modifiers.
pub fn pointer_inputs(x: f32, y: f32, click: Option<Click>) -> Vec<gpui::PlatformInput> {
    use gpui::{
        Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, point,
        px,
    };
    let position = point(px(x), px(y));
    let rest = |modifiers: Modifiers| {
        PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        })
    };
    let Some(click) = click else {
        return vec![rest(Modifiers::default())];
    };
    let (button, count, modifiers) = match click {
        Click::Left(n) => (MouseButton::Left, n.max(1), Modifiers::default()),
        Click::Right => (MouseButton::Right, 1, Modifiers::default()),
        Click::ControlLeft => (
            MouseButton::Left,
            1,
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
        ),
        Click::With(n, m) => (MouseButton::Left, n.max(1), m),
    };
    let mut events = vec![rest(modifiers)];
    for click_count in 1..=count {
        events.push(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        }));
        events.push(PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        }));
    }
    if modifiers != Modifiers::default() {
        events.push(rest(Modifiers::default()));
    }
    events
}

/// The window level of the UI driver for pointer actions (`SPEC-0319` v7 behaviour 16b), on every
/// platform: the toolkit events of a click (or, with `None`, the pointer coming to rest) at `x`,
/// `y` handed to `window`'s own input handler once the current frame is done, marked as
/// synthesised so they never count as the user's input. Nothing reaches the system's event queue,
/// the display server or another application.
pub fn deliver_in_process(
    window: &mut gpui::Window,
    cx: &mut gpui::App,
    x: f32,
    y: f32,
    click: Option<Click>,
) {
    let events = pointer_inputs(x, y, click);
    window.defer(cx, move |window, cx| {
        ferris_idea_workbench::semantics::synthesizing(|| {
            for event in events {
                dispatch_pointer(window, event, cx);
            }
        });
        window.refresh();
    });
}

/// The pointer actions of an external client (`SPEC-0319` v23 behaviour 56h): the same events as
/// [`deliver_in_process`] and [`deliver_drag_in_process`], handed to the window at once, so nothing
/// comes between the check and the input. `may` is asked before each press of the button; at the
/// first refusal the rest stays away. Only between frames, never while the window draws.
pub fn deliver_now(
    window: &mut gpui::Window,
    cx: &mut gpui::App,
    events: Vec<gpui::PlatformInput>,
    may: &dyn Fn(&gpui::Window, &gpui::App) -> Result<(), ferris_idea_uidriver::UiError>,
) -> Result<(), ferris_idea_uidriver::UiError> {
    let mut presses = 0;
    for event in events {
        if matches!(event, gpui::PlatformInput::MouseDown(_)) {
            may(window, cx).map_err(|mut e| {
                if presses > 0 {
                    e.hint = format!("the click was delivered {presses} times, then no more");
                }
                e
            })?;
            presses += 1;
        }
        dispatch_pointer(window, event, cx);
    }
    window.refresh();
    Ok(())
}

/// A screen reader's press at `x`, `y` of `window` (`SPEC-0319` behaviour 45): the pointer comes
/// there and the primary button is clicked once. It is the person's own input, so it is not marked
/// as synthesised; what may be pressed is decided before.
pub fn press_for_screen_reader(x: f32, y: f32, window: &mut gpui::Window, cx: &mut gpui::App) {
    for event in pointer_inputs(x, y, Some(Click::Left(1))) {
        dispatch_pointer(window, event, cx);
    }
}

/// Hands a pointer event (move, button down or up, exit, scroll) to `window`'s input handler, the
/// one the platform layer calls for real input. Everything else — keys, files, touch — is refused
/// and not dispatched; keys have `Window::dispatch_keystroke`. Returns whether it was dispatched.
fn dispatch_pointer(
    window: &mut gpui::Window,
    event: gpui::PlatformInput,
    cx: &mut gpui::App,
) -> bool {
    use gpui::PlatformInput;
    let pointer = matches!(
        event,
        PlatformInput::MouseMove(_)
            | PlatformInput::MouseDown(_)
            | PlatformInput::MouseUp(_)
            | PlatformInput::MouseExited(_)
            | PlatformInput::Scroll(_)
    );
    if pointer {
        window.dispatch_event(event, cx);
    }
    pointer
}

/// The toolkit events of a drag with the primary button along `path` (window coordinates): the
/// pointer rests on the first point, the button goes down there, the pointer moves through the
/// other points with the button held and the button comes up on the last one (`SPEC-0319` v8
/// behaviour 16c). Fewer than two points give no events.
pub fn drag_inputs(path: &[(f32, f32)]) -> Vec<gpui::PlatformInput> {
    use gpui::{
        Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, point,
        px,
    };
    let (Some(&(x0, y0)), Some(&(x1, y1))) = (path.first(), path.last()) else {
        return Vec::new();
    };
    if path.len() < 2 {
        return Vec::new();
    }
    let at = |x: f32, y: f32| point(px(x), px(y));
    let mut events = vec![
        PlatformInput::MouseMove(MouseMoveEvent {
            position: at(x0, y0),
            pressed_button: None,
            modifiers: Modifiers::default(),
        }),
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: at(x0, y0),
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        }),
    ];
    for &(x, y) in &path[1..] {
        events.push(PlatformInput::MouseMove(MouseMoveEvent {
            position: at(x, y),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        }));
    }
    events.push(PlatformInput::MouseUp(MouseUpEvent {
        button: MouseButton::Left,
        position: at(x1, y1),
        modifiers: Modifiers::default(),
        click_count: 1,
    }));
    events
}

/// The window level of the UI driver for `drag` (`SPEC-0319` v8 behaviour 16c): the events of
/// [`drag_inputs`] handed to `window`'s own input handler once the current frame is done, marked
/// as synthesised. The element under each event is found in the frame drawn last, as for the
/// user's own drag. Nothing reaches the system's event queue, the display server or another
/// application.
pub fn deliver_drag_in_process(window: &mut gpui::Window, cx: &mut gpui::App, path: &[(f32, f32)]) {
    let events = drag_inputs(path);
    window.defer(cx, move |window, cx| {
        ferris_idea_workbench::semantics::synthesizing(|| {
            for event in events {
                dispatch_pointer(window, event, cx);
            }
        });
        window.refresh();
    });
}

/// Hands `events` to `window`'s input handler once the current frame is done (a click inside a
/// frame would run the window's handlers while it draws), then asks for a frame, as a platform
/// event does.
#[cfg(not(target_os = "macos"))]
fn deliver_later(window: &mut gpui::Window, cx: &mut gpui::App, events: Vec<gpui::PlatformInput>) {
    window.defer(cx, move |window, cx| {
        for event in events {
            dispatch_pointer(window, event, cx);
        }
        window.refresh();
    });
}

/// Posts a pointer move to `x`, `y` (window coordinates, origin at the top left of the content) to
/// the key window, or the first window, as the hardware sends it when the pointer comes to rest
/// there (`SPEC-0294` AK-7). Returns whether the event was posted.
///
/// The pointer's own moves reach the toolkit's view through its tracking area; a window of the
/// toolkit asks AppKit for no others. AppKit asks a tracking area only for moves of the real
/// pointer, so for the posted ones the window of the self-test takes moves the other way too: to
/// its first responder, the same view and the same `mouseMoved:`. That the view has the tracking
/// area is checked, as no posted move shows it.
#[cfg(target_os = "macos")]
pub fn post_move(_window: &mut gpui::Window, _cx: &mut gpui::App, x: f32, y: f32) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSTrackingAreaOptions,
    };
    use objc2_foundation::NSPoint;

    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(window) = app
        .keyWindow()
        .or_else(|| app.mainWindow())
        .or_else(|| app.windows().firstObject())
    else {
        return false;
    };
    let Some(content) = window.contentView() else {
        return false;
    };
    let wanted = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::ActiveAlways;
    let tracked = content.subviews().iter().any(|view| {
        let areas = view.trackingAreas();
        areas.iter().any(|area| area.options().contains(wanted))
    });
    if !tracked {
        return false;
    }
    window.setAcceptsMouseMovedEvents(true);
    let at = NSPoint::new(f64::from(x), content.frame().size.height - f64::from(y));
    let Some(event) = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::MouseMoved,
        at,
        NSEventModifierFlags::empty(),
        0.0,
        window.windowNumber(),
        None,
        0,
        0,
        0.0,
    ) else {
        return false;
    };
    app.postEvent_atStart(&event, false);
    true
}

/// Delivers a pointer move to `x`, `y` into `window` after the current frame, as gpui's X11 and
/// Wayland layers deliver the pointer coming to rest there (`SPEC-0294` AK-7). Returns whether the
/// event was queued.
#[cfg(not(target_os = "macos"))]
pub fn post_move(window: &mut gpui::Window, cx: &mut gpui::App, x: f32, y: f32) -> bool {
    deliver_later(window, cx, pointer_inputs(x, y, None));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, MouseButton, PlatformInput};

    /// A short form of an event: kind, button, click count, Control held.
    fn shape(e: &PlatformInput) -> (&'static str, Option<MouseButton>, usize, bool) {
        match e {
            PlatformInput::MouseMove(m) => ("move", None, 0, m.modifiers.control),
            PlatformInput::MouseDown(d) => {
                ("down", Some(d.button), d.click_count, d.modifiers.control)
            }
            PlatformInput::MouseUp(u) => ("up", Some(u.button), u.click_count, u.modifiers.control),
            _ => ("other", None, 0, false),
        }
    }

    #[test]
    fn a_double_click_is_a_move_then_two_presses_with_rising_counts() {
        let events = pointer_inputs(10., 20., Some(Click::Left(2)));
        let shapes: Vec<_> = events.iter().map(shape).collect();
        let left = Some(MouseButton::Left);
        assert_eq!(
            shapes,
            [
                ("move", None, 0, false),
                ("down", left, 1, false),
                ("up", left, 1, false),
                ("down", left, 2, false),
                ("up", left, 2, false),
            ]
        );
        for e in &events {
            let at = match e {
                PlatformInput::MouseMove(m) => m.position,
                PlatformInput::MouseDown(d) => d.position,
                PlatformInput::MouseUp(u) => u.position,
                _ => unreachable!(),
            };
            assert_eq!(at, gpui::point(gpui::px(10.), gpui::px(20.)));
        }
    }

    /// `SPEC-0319` v8 behaviour 16c: rest on the start, press there, move with the button held,
    /// release on the end; fewer than two points give nothing.
    #[test]
    fn a_drag_presses_moves_with_the_button_held_and_releases_on_the_end() {
        let events = super::drag_inputs(&[(10., 20.), (30., 20.), (50., 40.)]);
        let shapes: Vec<_> = events.iter().map(shape).collect();
        assert_eq!(
            shapes,
            vec![
                ("move", None, 0, false),
                ("down", Some(MouseButton::Left), 1, false),
                ("move", None, 0, false),
                ("move", None, 0, false),
                ("up", Some(MouseButton::Left), 1, false),
            ]
        );
        let held: Vec<bool> = events
            .iter()
            .map(|e| matches!(e, PlatformInput::MouseMove(m) if m.pressed_button == Some(MouseButton::Left)))
            .collect();
        assert_eq!(held, vec![false, false, true, true, false]);
        match events.last() {
            Some(PlatformInput::MouseUp(u)) => {
                assert_eq!(u.position, gpui::point(gpui::px(50.), gpui::px(40.)))
            }
            other => panic!("ends with a release: {other:?}"),
        }
        assert!(super::drag_inputs(&[(1., 1.)]).is_empty());
    }

    #[test]
    fn a_secondary_and_a_control_click_and_a_hover() {
        let right = Some(MouseButton::Right);
        let shapes: Vec<_> = pointer_inputs(1., 1., Some(Click::Right))
            .iter()
            .map(shape)
            .collect();
        assert_eq!(
            shapes,
            [
                ("move", None, 0, false),
                ("down", right, 1, false),
                ("up", right, 1, false)
            ]
        );
        let left = Some(MouseButton::Left);
        let shapes: Vec<_> = pointer_inputs(1., 1., Some(Click::ControlLeft))
            .iter()
            .map(shape)
            .collect();
        // Control on the click, and the window's modifiers are clear again afterwards.
        assert_eq!(
            shapes,
            [
                ("move", None, 0, true),
                ("down", left, 1, true),
                ("up", left, 1, true),
                ("move", None, 0, false),
            ]
        );
        // Every modifier held is on the press and the release, and clear again afterwards.
        let alt = Modifiers::alt();
        let held: Vec<_> = pointer_inputs(1., 1., Some(Click::With(1, alt)))
            .iter()
            .map(|e| match e {
                PlatformInput::MouseMove(m) => m.modifiers,
                PlatformInput::MouseDown(d) => d.modifiers,
                PlatformInput::MouseUp(u) => u.modifiers,
                e => panic!("{e:?}"),
            })
            .collect();
        assert_eq!(held, [alt, alt, alt, Modifiers::default()]);
        let hover = pointer_inputs(3., 4., None);
        assert!(matches!(
            hover.as_slice(),
            [PlatformInput::MouseMove(m)] if m.pressed_button.is_none() && m.modifiers == Modifiers::default()
        ));
    }

    /// UISEC-9 on Linux, live on an X server (`xvfb-run cargo test -p ferris-idea --bin ferris-idea
    /// native_click`); returns early without an X11 session. A gpui window of this process gets the
    /// clicks `post` delivers, while an observer with its own X connection — a window under the
    /// whole screen that takes button and motion events, and the raw input of every device on the
    /// root window (XInput 2.2, which XTEST input and every real device produce) — sees no input,
    /// and the pointer of the display has not moved.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_click_reaches_this_window_and_no_other_x_client() {
        use std::cell::RefCell;
        use std::rc::Rc;
        use std::time::Duration;

        use gpui::{
            AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement,
            ParentElement as _, Render, Styled as _, Window, WindowBounds, WindowOptions, div,
            point, px, size,
        };
        use x11rb::connection::Connection;
        use x11rb::protocol::Event;
        use x11rb::protocol::xinput::{self, ConnectionExt as _};
        use x11rb::protocol::xproto::{
            ConnectionExt as _, CreateWindowAux, EventMask, WindowClass,
        };
        use x11rb::wrapper::ConnectionExt as _;

        if !ferris_idea_workbench::x11_wake::uses_x11(
            std::env::var_os("DISPLAY").as_deref(),
            std::env::var_os("WAYLAND_DISPLAY").as_deref(),
        ) {
            eprintln!("skipped: no X11 session");
            return;
        }

        // The observer: another client of the same display.
        let (obs, screen) = x11rb::connect(None).expect("X connection");
        let setup = obs.setup().roots[screen].clone();
        let root = setup.root;
        let version = obs.xinput_xi_query_version(2, 2).unwrap().reply().unwrap();
        assert!(
            (version.major_version, version.minor_version) >= (2, 2),
            "XInput 2.2"
        );
        let raw = xinput::XIEventMask::RAW_BUTTON_PRESS
            | xinput::XIEventMask::RAW_BUTTON_RELEASE
            | xinput::XIEventMask::RAW_MOTION;
        obs.xinput_xi_select_events(
            root,
            &[xinput::EventMask {
                deviceid: xinput::Device::ALL.into(),
                mask: vec![raw],
            }],
        )
        .unwrap();
        let under = obs.generate_id().unwrap();
        obs.create_window(
            0,
            under,
            root,
            0,
            0,
            setup.width_in_pixels,
            setup.height_in_pixels,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new().event_mask(
                EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            ),
        )
        .unwrap();
        obs.map_window(under).unwrap();
        obs.sync().unwrap();
        while obs.poll_for_event().unwrap().is_some() {}
        let pointer = |c: &x11rb::rust_connection::RustConnection| {
            let p = c.query_pointer(root).unwrap().reply().unwrap();
            (p.root_x, p.root_y, p.mask)
        };
        let before = pointer(&obs);

        // This process's window, which records what reaches it.
        struct Probe(Rc<RefCell<Vec<String>>>);
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let seen = |what: &'static str, log: &Rc<RefCell<Vec<String>>>| {
                    let log = log.clone();
                    move |e: &gpui::MouseDownEvent, _: &mut Window, _: &mut gpui::App| {
                        log.borrow_mut().push(format!("{what} {}", e.click_count));
                    }
                };
                let up = self.0.clone();
                div()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, seen("left", &self.0))
                    .on_mouse_down(MouseButton::Right, seen("right", &self.0))
                    .on_mouse_up(MouseButton::Left, move |e, _, _| {
                        up.borrow_mut().push(format!("up {}", e.click_count));
                    })
                    .child("probe")
            }
        }
        let log = Rc::new(RefCell::new(Vec::new()));
        let in_app = log.clone();
        gpui_platform::application().run(move |cx| {
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(200.), px(200.)));
            cx.open_window_sync(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..ferris_idea_ui::window_defaults()
                },
                move |window, cx| {
                    ferris_idea_workbench::x11_wake::until_first_frame(window);
                    window.on_next_frame(|window, cx| {
                        assert!(post(window, cx, 50., 50., Click::Left(2)));
                        assert!(post(window, cx, 60., 60., Click::Right));
                        assert!(post_move(window, cx, 70., 70.));
                        // The frame after the delivery, and one more, then the end.
                        window.on_next_frame(|window, _| {
                            window.on_next_frame(|_, cx| cx.quit());
                            window.refresh();
                        });
                    });
                    cx.new(|_| Probe(in_app))
                },
            )
            .expect("window");
            // A run that hangs fails the test instead of holding it.
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });

        assert_eq!(
            *log.borrow(),
            ["left 1", "up 1", "left 2", "up 2", "right 1"],
            "the clicks reach this process's window"
        );
        obs.sync().unwrap();
        let mut input = Vec::new();
        while let Some(e) = obs.poll_for_event().unwrap() {
            if matches!(
                e,
                Event::ButtonPress(_)
                    | Event::ButtonRelease(_)
                    | Event::MotionNotify(_)
                    | Event::XinputRawButtonPress(_)
                    | Event::XinputRawButtonRelease(_)
                    | Event::XinputRawMotion(_)
            ) {
                input.push(format!("{e:?}"));
            }
        }
        assert!(input.is_empty(), "input reached the X server: {input:?}");
        assert_eq!(
            pointer(&obs),
            before,
            "the display's pointer stays where it was"
        );
    }
}
