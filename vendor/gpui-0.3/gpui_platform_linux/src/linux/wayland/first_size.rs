// Added by Ferris IDEA (change 24, vendor/gpui-0.3/FERRIS_IDEA.md). Plain Rust without Wayland types,
// so that its test runs on every system.

/// The size a new window takes instead of `wanted` when the desktop leaves the size to it: width and
/// height cut to `room`, the usable area it named; a side of 0 is unknown. `None` when nothing
/// changes.
pub(crate) fn first_size(wanted: (f32, f32), room: (f32, f32)) -> Option<(f32, f32)> {
    let cut = |wanted: f32, room: f32| if room > 0. { wanted.min(room) } else { wanted };
    let size = (cut(wanted.0, room.0), cut(wanted.1, room.1));
    (size != wanted).then_some(size)
}
