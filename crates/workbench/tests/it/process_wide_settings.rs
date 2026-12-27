//! The tests of this program run at the same time, so none may change what every window of the
//! process draws with (`SPEC-0061` behaviour 69, `SPEC-0165`): with the zoom at 110 % the button
//! another test is about to click moves away from the pointer. A test that needs such a change is a
//! program of its own, like `settings_changed_elsewhere.rs` and `theme_switch.rs`.

use std::path::Path;

/// Calls that set the zoom, Compact mode or the theme of every window.
const FOR_EVERY_WINDOW: [&str; 7] = [
    "set_ide_zoom(",
    "ZoomInIdeAction",
    "ZoomOutIdeAction",
    "ResetIdeScaleAction",
    "toggle_compact_mode(",
    "set_compact_mode(",
    "set_current_theme(",
];

#[test]
fn no_test_of_this_program_changes_the_windows_of_the_others() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it");
    let mut found = Vec::new();
    let mut read = 0;
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.ends_with(".rs") || name == "process_wide_settings.rs" {
            continue;
        }
        read += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        for call in FOR_EVERY_WINDOW.iter().filter(|c| text.contains(*c)) {
            found.push(format!("{name}: {call}"));
        }
    }
    assert!(read > 100, "{read} files in {}", folder.display());
    assert!(found.is_empty(), "{found:#?}");
}
