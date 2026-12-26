//! The question before a connector plugin first connects is the person's (`SPEC-0319` UISEC-4,
//! behaviours 34a and 56e; `SPEC-0314` behaviour 7): it is a modal, reserved question in the tree,
//! and a key the UI driver sends neither chooses nor confirms.

#![cfg(target_os = "macos")]

use std::cell::RefCell;
use std::rc::Rc;

use ferris_idea_workbench::semantics::{self, Consumer, Reserved};
use ferris_idea_workbench::{PluginNetworkDialog, PluginNetworkDialogEvent};
use gpui::{Context, Entity, Render, TestAppContext, VisualTestContext, Window, div, prelude::*};

struct Host(Entity<PluginNetworkDialog>);

impl Render for Host {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        semantics::begin_frame(window);
        div()
            .relative()
            .size_full()
            .child(self.0.clone())
            .children(semantics::frame_end(false))
    }
}

#[gpui::test]
fn a_plugin_connects_only_after_the_persons_answer(cx: &mut TestAppContext) {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let seen = answers.clone();
    let (host, cx) = cx.add_window_view(|window, cx| {
        let warning = ferris_idea_plugins::network_warning(None, "demo", "Demo", "beta", None);
        let dialog = cx.new(|cx| PluginNetworkDialog::new(warning, cx));
        window.focus(&dialog.read(cx).focus(), cx);
        cx.subscribe(&dialog, move |_, _, e: &PluginNetworkDialogEvent, _| {
            seen.borrow_mut().push(*e)
        })
        .detach();
        Host(dialog)
    });
    let cx: &mut VisualTestContext = cx;
    let dialog = host.read_with(cx, |h, _| h.0.clone());

    semantics::synthesizing(|| cx.simulate_keystrokes("tab enter"));
    assert!(answers.borrow().is_empty(), "{:?}", answers.borrow());
    assert!(!dialog.read_with(cx, |d, _| d.allow_selected()));

    // It stays on, as in the other tests of this program: the switch holds for the whole process.
    semantics::set_consumer(Consumer::SelfTest, true);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let tree = cx.update(|window, _| semantics::tree(semantics::window_id(window)));
    let tree = tree.expect("a tree");
    let question = tree.reserved_modal().expect("a reserved question");
    assert_eq!(question.test_id(), Some("plugin-network-dialog"));
    for id in ["plugin-network-allow", "plugin-network-cancel"] {
        let node = tree.iter().find(|n| n.test_id() == Some(id)).expect(id);
        assert_eq!(node.reserved, Some(Reserved::Decision), "{id}");
    }

    // The person's keys answer it.
    cx.simulate_keystrokes("tab enter");
    assert_eq!(*answers.borrow(), [PluginNetworkDialogEvent::Allow]);
}
