//! `SPEC-0369` behaviour 2: macOS lists the open windows in the menu the application names, also when
//! the menus are translated (change 25 of the vendored toolkit).

/// One test: the name is one value for the whole process.
#[test]
fn the_window_menu_is_the_one_the_application_names() {
    assert!(gpui::is_window_menu("Window"));
    assert!(!gpui::is_window_menu("Fenster"));
    gpui::set_window_menu_name("Fenster");
    assert!(gpui::is_window_menu("Fenster"));
    assert!(!gpui::is_window_menu("Window"));
    gpui::set_window_menu_name("Window");
    assert!(gpui::is_window_menu("Window"));
}
