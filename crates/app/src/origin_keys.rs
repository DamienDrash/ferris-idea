//! Native keys of the self-test on macOS for one question: where the platform says a key came from
//! (`SPEC-0363` behaviour 30). A key a program posted must not count as one a person pressed.
//!
//! Every key goes to this application's own event queue, as `native_click`'s clicks do; nothing
//! reaches the system or another application (UISEC-9). Only a debug build has this file, the
//! build the self-test runs: no released Ferris IDEA can make a key that counts as a person's.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID};
use objc2_foundation::{NSPoint, NSString};

/// Presses F19, which does nothing in Ferris IDEA, in its window: as a program posts a key or, with
/// `keyboard`, marked as one from the keyboard's own event source. Whether it was posted.
pub fn press_f19(keyboard: bool) -> bool {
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
    let text = NSString::from_str("\u{f716}");
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind,
            NSPoint::new(0., 0.),
            NSEventModifierFlags::empty(),
            0.,
            window.windowNumber(),
            None,
            &text,
            &text,
            false,
            80,
        );
        let event = if keyboard {
            event.as_deref().and_then(from_the_keyboard)
        } else {
            event
        };
        let Some(event) = event else {
            return false;
        };
        app.postEvent_atStart(&event, false);
    }
    true
}

/// `event` marked as coming from the keyboard's event source; the mark lives in the event only.
fn from_the_keyboard(event: &NSEvent) -> Option<Retained<NSEvent>> {
    let native = event.CGEvent()?;
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)?;
    CGEvent::set_source(Some(&native), Some(&source));
    NSEvent::eventWithCGEvent(&native)
}
