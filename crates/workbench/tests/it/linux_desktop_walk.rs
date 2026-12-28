//! Faults a walk on real Linux desktops found (2026-12-28), in project windows of the test harness:
//! Save As works in a
//! project of this machine (`SPEC-0317` detail 9), and Update Project is started and left by mouse
//! alone.

#![cfg(target_os = "macos")]

use std::cell::Cell;
use std::rc::Rc;

use ferris_idea_core::UpdateMethod;
use ferris_idea_workbench::{UpdateEvent, UpdateView};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px};

use crate::local_in_process_window::{handle_of, scratch, settings, wait_for, window_of};

#[gpui::test]
fn save_as_writes_a_copy_in_a_project_of_this_machine(cx: &mut TestAppContext) {
    let dir = scratch("walk");
    settings(&dir, cx);
    let root = dir.join("project");
    cx.update(|cx| ferris_idea_workbench::project_windows::open_project(&root, cx))
        .unwrap();
    let bench = window_of(&root, cx);
    let handle = handle_of(&bench, cx);
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    bench.update_in(cx, |b, window, cx| b.open(&root.join("a.txt"), window, cx));
    wait_for(cx, "a.txt is shown", |cx| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).state.buffer.text().starts_with("hello"))
        })
    });
    bench.update_in(cx, |b, window, cx| b.menu_action("SaveAs", window, cx));
    cx.run_until_parked();
    assert!(
        cx.did_prompt_for_new_path(),
        "Save As opens the save dialog"
    );
    let copy = root.join("copy.txt");
    let target = copy.clone();
    cx.simulate_new_path_selection(move |_| Some(target));
    cx.run_until_parked();
    assert_eq!(
        std::fs::read_to_string(&copy).unwrap(),
        std::fs::read_to_string(root.join("a.txt")).unwrap()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui::test]
fn update_project_is_started_and_left_by_mouse(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| UpdateView::new(UpdateMethod::Merge, cx));
    let (run, close) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (r, c) = (run.clone(), close.clone());
    let _seen = cx.update(|_, cx| {
        cx.subscribe(&view, move |_, e: &UpdateEvent, _| match e {
            UpdateEvent::Close => c.set(c.get() + 1),
            _ => r.set(r.get() + 1),
        })
    });
    for button in ["update-run", "update-cancel"] {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let at = cx.debug_bounds(button).expect(button).center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }
    assert_eq!((run.get(), close.get()), (1, 1));
}
