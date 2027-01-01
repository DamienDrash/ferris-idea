//! The close button in the title row of Settings (`SPEC-0388` behaviour 1).

use gpui::{Context, KeyDownEvent, Window, div, prelude::*, px};

use super::{KeyZone, SettingsView, key_zones::focus_outline};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;
use ferris_idea_i18n::t;

/// The button's width and height.
const SIZE: f32 = 28.;

impl SettingsView {
    pub(super) fn close_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let has_keys = self.key_zone() == KeyZone::Close;
        div()
            .id("settings-close")
            .relative()
            .flex_none()
            .size(px(SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|s| s.bg(c(p.tree_hover)))
            .child(crate::icon_images::icon("general/closeSmall"))
            .when(has_keys, |d| d.child(focus_outline()))
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| this.close(window, cx)))
            .semantics(
                Semantics::new(Role::Button)
                    .name(t!("settings-close"))
                    .test_id("settings-close")
                    .selected(has_keys)
                    .announced(has_keys)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
    }

    /// A key pressed while the focus was outside the dialog (behaviour 1a): the dialog takes the
    /// focus back and the key acts in it.
    pub(crate) fn take_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.on_key(event, window, cx);
        cx.notify();
    }
}
