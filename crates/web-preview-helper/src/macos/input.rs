//! A person's input as the system's events for the page (`SPEC-0395` behaviour 21, `SPEC-0396` behaviour 13). The events are made
//! here and handed to the view alone; none goes through the system, so no other program sees them.

use ferris_idea_web_preview::wire::{Button, Held, Motion};
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_graphics::{CGEvent, CGScrollEventUnit};
use objc2_foundation::{NSPoint, NSString};

fn flags(held: Held) -> NSEventModifierFlags {
    let mut flags = NSEventModifierFlags::empty();
    for (on, flag) in [
        (held.shift, NSEventModifierFlags::Shift),
        (held.control, NSEventModifierFlags::Control),
        (held.option, NSEventModifierFlags::Option),
        (held.command, NSEventModifierFlags::Command),
    ] {
        if on {
            flags |= flag;
        }
    }
    flags
}

/// The kind of the system's event for a button and what it does.
pub fn kind(motion: Motion, button: Button) -> NSEventType {
    match (motion, button) {
        (Motion::Down, Button::Left) => NSEventType::LeftMouseDown,
        (Motion::Up, Button::Left) => NSEventType::LeftMouseUp,
        (Motion::Drag, Button::Left) => NSEventType::LeftMouseDragged,
        (Motion::Down, Button::Right) => NSEventType::RightMouseDown,
        (Motion::Up, Button::Right) => NSEventType::RightMouseUp,
        (Motion::Drag, Button::Right) => NSEventType::RightMouseDragged,
        (Motion::Down, Button::Middle) => NSEventType::OtherMouseDown,
        (Motion::Up, Button::Middle) => NSEventType::OtherMouseUp,
        (Motion::Drag, Button::Middle) => NSEventType::OtherMouseDragged,
        (Motion::Move, _) => NSEventType::MouseMoved,
    }
}

/// A mouse event at `at` in the window's own points, from its lower left corner.
pub fn mouse(
    kind: NSEventType,
    at: NSPoint,
    clicks: u8,
    held: Held,
    time: f64,
    window: isize,
) -> Option<Retained<NSEvent>> {
    let pressed = !matches!(kind, NSEventType::MouseMoved);
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        at,
        flags(held),
        time,
        window,
        None,
        0,
        isize::from(clicks),
        if pressed { 1. } else { 0. },
    )
}

/// A turn of the wheel by points at `at`.
pub fn wheel(at: NSPoint, by: (f64, f64), held: Held) -> Option<Retained<NSEvent>> {
    let part = |d: f64| d.clamp(-10_000., 10_000.).round() as i32;
    let event = CGEvent::new_scroll_wheel_event2(
        None,
        CGScrollEventUnit::Pixel,
        2,
        part(by.1),
        part(by.0),
        0,
    )?;
    // The system counts this event's place from the upper left of the first screen, the page's from the lower left of its
    // window; for an event without a window both begin at the same corner. The screen's height is what the upper edge gives.
    CGEvent::set_location(Some(&event), NSPoint::new(0., 0.));
    let top = NSEvent::eventWithCGEvent(&event)?.locationInWindow().y;
    CGEvent::set_location(Some(&event), NSPoint::new(at.x, top - at.y));
    CGEvent::set_flags(
        Some(&event),
        objc2_core_graphics::CGEventFlags(flags(held).0 as u64),
    );
    NSEvent::eventWithCGEvent(&event)
}

/// A key; `types` is what it types with the keys held, and without them.
pub fn key(
    down: bool,
    types: (&str, &str),
    code: u16,
    again: bool,
    held: Held,
    time: f64,
    window: isize,
) -> Option<Retained<NSEvent>> {
    let kind = if down {
        NSEventType::KeyDown
    } else {
        NSEventType::KeyUp
    };
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind,
        NSPoint::new(0., 0.),
        flags(held),
        time,
        window,
        None,
        &NSString::from_str(types.0),
        &NSString::from_str(types.1),
        again,
        code,
    )
}
