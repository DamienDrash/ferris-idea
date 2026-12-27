//! User interface layer for Ferris IDEA. Toolkit decision: `docs/adr/0003-ui-toolkit.md`.
//!
//! Implements `SPEC-0028` (keymaps) and `SPEC-0060` (themes and editor colour schemes) and `SPEC-0167`
//! (tool window layout) and `SPEC-0294` (tooltips: registry, texts and the shared view), and embeds
//! the app icon (`brand`, ADR-0018). The views themselves live in `ferris-idea-workbench`.

pub mod brand;
pub mod icons;
pub mod keymap;
pub mod menus;
pub mod metrics;
pub mod theme;
pub mod tool_windows;
pub mod tooltip;
pub mod window_layouts;

/// What every window of Ferris IDEA starts from. gpui 0.3.0 draws a window that is not the active
/// one, and every window in the system's low power mode, at 30 frames a second unless told
/// otherwise. A log beside the editor, a floating tool window and the start picture keep the
/// display's rate, as on gpui 0.2.2 (ADR-0019; ADR-0003 criterion 4). The limit of 60 frames on an
/// overheating computer stays.
#[cfg(feature = "view")]
pub fn window_defaults() -> gpui::WindowOptions {
    gpui::WindowOptions {
        inactive_frame_interval: None,
        low_power_frame_interval: None,
        ..Default::default()
    }
}
