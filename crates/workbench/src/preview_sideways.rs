//! A table that is wider than its preview (`SPEC-0394` behaviours 3 and 33): whether it stands below the
//! code, and the bar that rolls it sideways.

use std::cell::Cell;
use std::rc::Rc;

use ferris_idea_i18n::t;
use gpui::{
    Bounds, Context, MouseButton, MouseDownEvent, Pixels, Window, canvas, div, point, prelude::*,
    px, size,
};

use super::PreviewPane;
use crate::palette::Palette;
use crate::scroll_bar::{WIDTH, page_click, rolled_for, thumb};
use crate::semantics::{Annotated, Role, Semantics};
use crate::workbench_view::c;

/// The frame around the content, both sides together.
const FRAME: f32 = 4.;
/// What stays free behind the last column of a table beside the code.
const FREE: f32 = 12.;

/// Where the pointer holds the thumb that is dragged, and whose it is.
#[derive(Clone)]
struct Thumb(gpui::EntityId, Rc<Cell<f32>>);

impl Render for Thumb {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl PreviewPane {
    /// Whether what is shown needs more than `half`, its room beside the code. Once it did, it goes on so
    /// until the room is another one: a table does not jump while it is typed.
    pub(crate) fn needs_more_than(&self, half: f32) -> bool {
        let Some(table) = self.table_width() else {
            return false;
        };
        let wide = table + FRAME + FREE > half;
        let stays = (self.too_wide.get() - half).abs() < 0.5;
        self.too_wide.set(if wide || stays { half } else { 0. });
        wide || stays
    }

    /// Whether a table `whole` wide is cut in the pane as it is.
    pub(super) fn is_cut(&self, whole: f32) -> bool {
        let room = self.width.get();
        room > 0. && whole > room - FRAME + 0.5
    }

    /// The width shown, how much wider the table is and how far it is rolled.
    fn rolled(&self) -> (f32, f32, f32) {
        let table = &self.sideways;
        (
            f32::from(table.bounds().size.width),
            f32::from(table.max_offset().x),
            -f32::from(table.offset().x),
        )
    }

    fn roll_to(&self, rolled: f32, cx: &mut Context<Self>) {
        let y = self.sideways.offset().y;
        self.sideways.set_offset(point(px(-rolled), y));
        cx.notify();
    }

    /// The bar below the rows.
    pub(super) fn sideways_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let me = cx.entity_id();
        let colour = c(Palette::current().ui_dim).opacity(0.6);
        let track: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let (painted, held) = (track.clone(), track.clone());
        let table = cx.entity();
        div()
            .id("preview-sideways")
            .flex_none()
            .relative()
            .h(px(WIDTH))
            .w_full()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        painted.set(bounds);
                        let (view, more, rolled) = table.read(cx).rolled();
                        let long = f32::from(bounds.size.width);
                        if let Some((left, wide)) = thumb(long, view, more, rolled) {
                            let at = bounds.origin + point(px(left), px(2.));
                            let thumb = Bounds::new(at, size(px(wide), px(WIDTH - 4.)));
                            let round = px((WIDTH - 4.) / 2.);
                            window.paint_quad(gpui::fill(thumb, colour).corner_radii(round));
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    let bounds = track.get();
                    let (view, more, rolled) = this.rolled();
                    let long = f32::from(bounds.size.width);
                    if let Some(thumb) = thumb(long, view, more, rolled) {
                        let x = f32::from(e.position.x - bounds.origin.x);
                        this.roll_to(page_click(x, thumb, view, more, rolled), cx);
                    }
                }),
            )
            .on_drag(Thumb(me, Rc::default()), {
                let pane = cx.entity();
                move |drag, at, _, cx| {
                    let (view, more, rolled) = pane.read(cx).rolled();
                    let (x, long) = (f32::from(at.x), f32::from(held.get().size.width));
                    drag.1.set(match thumb(long, view, more, rolled) {
                        Some((left, wide)) if x >= left && x <= left + wide => x - left,
                        Some((_, wide)) => wide / 2.,
                        None => 0.,
                    });
                    cx.new(|_| drag.clone())
                }
            })
            .on_drag_move::<Thumb>(cx.listener(
                move |this, e: &gpui::DragMoveEvent<Thumb>, _, cx| {
                    let drag = e.drag(cx).clone();
                    let (view, more, _) = this.rolled();
                    let long = f32::from(e.bounds.size.width);
                    if drag.0 != me {
                        return;
                    }
                    if let Some((_, wide)) = thumb(long, view, more, 0.) {
                        let left = f32::from(e.event.position.x - e.bounds.origin.x) - drag.1.get();
                        this.roll_to(rolled_for(left, long, wide, more), cx);
                    }
                },
            ))
            .semantics(
                Semantics::new(Role::ScrollBar)
                    .name(t!("preview-of", file = self.file_name()))
                    .test_id(self.id("preview-sideways")),
            )
    }
}
