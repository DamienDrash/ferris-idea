//! `SPEC-0061` AK-56 (v31, behaviour 79): a new window on Wayland fits the area the desktop names. The
//! rule of the vendored toolkit is plain Rust; its crate builds for Linux only, so it is tested here.

#[path = "../../../../vendor/gpui-0.3/gpui_platform_linux/src/linux/wayland/first_size.rs"]
mod first_size;

use first_size::first_size;

/// A project window on a screen of 1280 x 800 with a panel of 44, as KDE Plasma names it.
#[test]
fn a_new_window_is_cut_to_the_named_room() {
    let wanted = (1300., 900.);
    assert_eq!(first_size(wanted, (1280., 756.)), Some((1280., 756.)));
    assert_eq!(first_size(wanted, (1920., 756.)), Some((1300., 756.)));
    // It fits, or the desktop names nothing.
    assert_eq!(first_size(wanted, (1920., 1036.)), None);
    assert_eq!(first_size(wanted, (0., 0.)), None);
}
