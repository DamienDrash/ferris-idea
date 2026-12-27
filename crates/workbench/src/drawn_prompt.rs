//! The question Ferris IDEA draws where the platform has no alert of its own, on Linux and Windows
//! (`SPEC-0281` v6 behaviour 9). It takes the place of gpui's fallback prompt: Return gives the
//! answer with the focus ring, long text wraps and scrolls, and the colours are the theme's.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Pixels,
    PromptButton, PromptHandle, PromptLevel, PromptResponse, RenderablePromptHandle, ScrollHandle,
    WeakEntity, Window, canvas, div, point, prelude::*, px,
};

use crate::palette::Palette;
use crate::workbench_view::c;

/// How long a new question lets no Tab move the focus: Tab and Return typed into the editor just as
/// the question appears give at most the safe answer (`SPEC-0281` v6 behaviour 9.4).
pub const SETTLE: Duration = Duration::from_millis(500);

/// Width of the question, and the space it keeps to the window's edges.
const WIDTH: f32 = 440.;
const MARGIN: f32 = 16.;
/// How far one arrow key scrolls a long text.
const LINE: f32 = 40.;

thread_local! {
    /// The latest question of each window, by `semantics::window_id`.
    static SHOWN: RefCell<HashMap<u64, WeakEntity<DrawnPrompt>>> = RefCell::default();
}

/// Draws the questions of every window; for [`App::set_prompt_builder`].
pub fn renderer(
    _: PromptLevel,
    message: &str,
    detail: Option<&str>,
    answers: &[PromptButton],
    handle: PromptHandle,
    window: &mut Window,
    cx: &mut App,
) -> RenderablePromptHandle {
    let asked = cx.background_executor().now();
    let prompt = cx.new(|cx| DrawnPrompt {
        message: message.to_owned(),
        detail: detail.filter(|d| !d.is_empty()).map(ToOwned::to_owned),
        answers: answers.to_vec(),
        focus: cx.focus_handle(),
        focused: gpui::prompt_focused_answer(answers),
        asked,
        scroll: ScrollHandle::new(),
        question: Rc::default(),
        painted: answers.iter().map(|_| Rc::default()).collect(),
    });
    SHOWN.with_borrow_mut(|shown| {
        shown.retain(|_, p| p.upgrade().is_some());
        shown.insert(crate::semantics::window_id(window), prompt.downgrade());
    });
    handle.with_view(prompt, window, cx)
}

/// The question drawn over `window` now, if one is shown.
pub fn shown(window: &Window) -> Option<Entity<DrawnPrompt>> {
    if !window.has_active_prompt() {
        return None;
    }
    SHOWN.with_borrow(|shown| shown.get(&crate::semantics::window_id(window))?.upgrade())
}

type Painted = Rc<Cell<Option<Bounds<Pixels>>>>;

/// A question over the window with one button per answer.
pub struct DrawnPrompt {
    message: String,
    detail: Option<String>,
    answers: Vec<PromptButton>,
    focus: FocusHandle,
    /// The answer with the focus ring, which Return and Space give.
    focused: Option<usize>,
    asked: Instant,
    scroll: ScrollHandle,
    question: Painted,
    painted: Vec<Painted>,
}

impl DrawnPrompt {
    /// The question itself.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The text below it.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// The answers, top to bottom.
    pub fn answers(&self) -> &[PromptButton] {
        &self.answers
    }

    /// The answer with the focus ring: the one Return and Space give.
    pub fn focused_answer(&self) -> Option<usize> {
        self.focused
    }

    /// The answer Escape gives.
    pub fn cancel_answer(&self) -> Option<usize> {
        self.answers.iter().position(PromptButton::is_cancel)
    }

    /// Where the question was painted last, in window coordinates.
    pub fn question_bounds(&self) -> Option<Bounds<Pixels>> {
        self.question.get()
    }

    /// Where answer `ix` was painted last, in window coordinates.
    pub fn answer_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.painted.get(ix)?.get()
    }

    /// The bounds of the text as laid out, and how far it can scroll.
    pub fn text_extent(&self) -> (Bounds<Pixels>, Pixels) {
        (self.scroll.bounds(), self.scroll.max_offset().y)
    }

    /// How far the text is scrolled down.
    pub fn scrolled(&self) -> Pixels {
        -self.scroll.offset().y
    }

    fn answer(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        if let Some(ix) = ix {
            cx.emit(PromptResponse(ix));
        }
    }

    fn move_focus(&mut self, back: bool, cx: &mut Context<Self>) {
        let count = self.answers.len();
        let settled = cx.background_executor().now() - self.asked >= SETTLE;
        let Some(at) = self.focused.filter(|_| settled) else {
            return;
        };
        self.focused = Some((at + if back { count - 1 } else { 1 }) % count);
        cx.notify();
    }

    fn scroll_by(&mut self, by: Pixels, cx: &mut Context<Self>) {
        let y = (self.scroll.offset().y - by).clamp(-self.scroll.max_offset().y, px(0.));
        self.scroll.set_offset(point(px(0.), y));
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // Nothing behind the question gets the key.
        cx.stop_propagation();
        let stroke = &event.keystroke;
        let m = &stroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        let page = self.scroll.bounds().size.height;
        match stroke.key.as_str() {
            // Reading on is the one thing a held key may do.
            "down" => return self.scroll_by(px(LINE), cx),
            "up" => return self.scroll_by(px(-LINE), cx),
            "pagedown" => return self.scroll_by(page, cx),
            "pageup" => return self.scroll_by(-page, cx),
            _ if event.is_held => return,
            _ => {}
        }
        match (stroke.key.as_str(), m.shift) {
            ("enter" | "space", false) => self.answer(self.focused, cx),
            ("escape", false) => self.answer(self.cancel_answer(), cx),
            ("tab", back) => self.move_focus(back, cx),
            // Typing: whoever types on into the question gives at most the safe answer.
            _ if stroke.key_char.as_deref().is_some_and(|c| !c.is_empty()) => {
                self.focused = gpui::prompt_focused_answer(&self.answers);
                cx.notify();
            }
            _ => {}
        }
    }
}

/// Remembers in `slot` where its parent is painted.
fn note(slot: &Painted) -> impl IntoElement + use<> {
    let slot = slot.clone();
    canvas(move |bounds, _, _| slot.set(Some(bounds)), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

impl Render for DrawnPrompt {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let room = window.viewport_size();
        let text = div()
            .id("prompt-text")
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .w_full()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(self.message.clone()),
            )
            .children(
                self.detail
                    .clone()
                    .map(|detail| div().w_full().pt_2().child(detail)),
            );
        let answers = self.answers.iter().enumerate().map(|(ix, answer)| {
            let focused = self.focused == Some(ix);
            // The focus ring: a 2-pixel frame around the button, invisible around the others.
            div()
                .flex_none()
                .p(px(1.))
                .rounded(px(7.))
                .border_2()
                .border_color(if focused {
                    c(p.focus)
                } else {
                    gpui::transparent_black()
                })
                .child(
                    crate::metrics::button(
                        ix,
                        div().min_w_0().text_center().child(answer.label().clone()),
                        focused,
                    )
                    .relative()
                    // A long label wraps instead of leaving the button.
                    .h_auto()
                    .min_h(px(crate::metrics::CONTROL_HEIGHT))
                    .cursor_pointer()
                    .child(note(&self.painted[ix]))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(PromptResponse(ix));
                    })),
                )
        });
        let question = div()
            .relative()
            .flex()
            .flex_col()
            .w(px(WIDTH).min(room.width - px(2. * MARGIN)))
            .max_h(room.height - px(2. * MARGIN))
            .p_4()
            .bg(c(p.dialog))
            .border_1()
            .border_color(c(p.popup_border))
            .rounded(px(8.))
            .shadow_lg()
            .child(note(&self.question))
            .child(text)
            .child(div().flex_none().h(px(12.)))
            .children(answers);
        // The cover: the pointer reaches nothing behind the question.
        div()
            .id("prompt-cover")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .size_full()
            .occlude()
            .cursor_default()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::black().opacity(0.4))
            .text_size(px(13.))
            .text_color(c(p.ui_text))
            .child(question)
    }
}

impl EventEmitter<PromptResponse> for DrawnPrompt {}

impl Focusable for DrawnPrompt {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
