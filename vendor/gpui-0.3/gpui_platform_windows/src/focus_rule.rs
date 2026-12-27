// Added by Ferris IDEA (change 21, vendor/gpui-0.3/FERRIS_IDEA.md). Plain Rust without Windows types,
// so that its test runs on every system.

/// What Windows says about a window of ours and the keyboard focus.
#[derive(Clone, Copy)]
pub(crate) struct FocusState {
    /// It is the foreground window: no other program and no dialog of ours is in front.
    pub foreground: bool,
    pub minimized: bool,
    /// It takes input; a window behind its own dialog is disabled.
    pub enabled: bool,
    /// The window itself or a child of it has the focus.
    pub has_focus: bool,
}

/// Whether the window lost the keyboard focus although the keys are meant for it.
pub(crate) fn focus_is_missing(state: FocusState) -> bool {
    state.foreground && state.enabled && !state.minimized && !state.has_focus
}
