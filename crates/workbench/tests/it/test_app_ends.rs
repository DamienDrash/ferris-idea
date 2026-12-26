//! The toolkit's test harness ends the app of a test with the test (change 15 in
//! `vendor/gpui-0.3/FERRIS_IDEA.md`): the windows of one test, with their open documents, threads
//! and language servers, never reach the tests that follow in the same process.
#![cfg(target_os = "macos")]

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};

struct Held(Rc<Cell<bool>>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

impl Render for Held {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[test]
fn the_windows_of_a_test_end_with_its_context() {
    let gone = Rc::new(Cell::new(false));
    let mut cx = TestAppContext::single();
    let held = gone.clone();
    let window = cx.add_window(move |_, _| Held(held));
    // As the window tests do it; the context it gives stays valid until the test ends.
    let visual = VisualTestContext::from_window(window.into(), &cx).into_mut();
    visual.run_until_parked();
    drop(cx.clone());
    assert!(!gone.get(), "a clone ends nothing");
    drop(cx);
    assert!(gone.get(), "the window lives on after its test");
}
