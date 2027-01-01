//! The highlighting level popup, the problem indicator and the error stripe in the workbench. Moved
//! out of `workbench_view.rs` without a change (ROADMAP M8.8).

use super::*;
use ferris_idea_i18n::t;

impl WorkbenchView {
    /// The active editor of the main group.
    /// Whether the highlighting level popup of the indicator is shown (SPEC-0070 v6 behaviour 11).
    pub fn level_popup_shown(&self) -> bool {
        self.indicator_hover.0 || self.indicator_hover.1 || self.level_popup.is_some()
    }

    /// `PopupHector`: opens the level popup for the keyboard with the current level marked.
    pub(super) fn open_level_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.active_editor() else {
            return false;
        };
        let level = editor.read(cx).highlight_level();
        let at = crate::diagnostics_model::HighlightLevel::ALL
            .iter()
            .position(|l| *l == level)
            .unwrap_or(3);
        self.level_popup = Some(at);
        window.focus(&self.level_popup_focus, cx);
        cx.notify();
        true
    }

    pub(super) fn on_level_popup_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.level_popup else {
            return;
        };
        let n = crate::diagnostics_model::HighlightLevel::ALL.len();
        // The first and the last level (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge(&event.keystroke, n) {
            self.level_popup = Some(to);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => self.level_popup = Some((at + 1) % n),
            "up" => self.level_popup = Some((at + n - 1) % n),
            "enter" => {
                self.set_file_highlight_level(
                    crate::diagnostics_model::HighlightLevel::ALL[at],
                    cx,
                );
                self.level_popup = None;
                self.focus_active(window, cx);
            }
            "escape" => {
                self.level_popup = None;
                self.focus_active(window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Sets the highlighting level of the active file, stores it in `.ferris-idea/highlighting.json`
    /// and shows the editor's problems accordingly (SPEC-0070 v6 behaviour 11).
    pub fn set_file_highlight_level(
        &mut self,
        level: crate::diagnostics_model::HighlightLevel,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some(path)) = (self.active_editor(), self.active_path()) else {
            return;
        };
        if let Err(e) = ferris_idea_languages::highlighting::set_level(&self.root, &path, level) {
            self.status = Some(t!("small-level-not-stored", why = e.to_string()));
        }
        editor.update(cx, |e, cx| {
            e.set_highlight_level(level);
            cx.notify();
        });
        cx.notify();
    }

    /// The popup below the indicator: the summary, the hidden count and the four levels.
    pub(super) fn level_popup_element(
        &self,
        summary: &str,
        level: crate::diagnostics_model::HighlightLevel,
        hidden: usize,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        use crate::diagnostics_model::HighlightLevel;
        if !self.level_popup_shown() {
            return None;
        }
        let p = Palette::current();
        let marked = self.level_popup;
        let rows = HighlightLevel::ALL.iter().enumerate().map(|(i, l)| {
            let l = *l;
            let on = l == level;
            div()
                .id(("highlight-level", i))
                .h(px(24.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(4.))
                .when(marked == Some(i), |d| d.bg(c(p.tree_selection)))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(if on { "◉" } else { "○" })
                .child(l.label())
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.set_file_highlight_level(l, cx);
                    if this.level_popup.take().is_some() {
                        this.focus_active(window, cx);
                    }
                    cx.notify();
                }))
        });
        Some(
            div()
                .id("highlight-level-popup")
                .track_focus(&self.level_popup_focus)
                .on_key_down(cx.listener(Self::on_level_popup_key))
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    this.indicator_hover.1 = *hovered;
                    cx.notify();
                }))
                .occlude()
                .absolute()
                .top(px(20.))
                .right_0()
                .w(px(240.))
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .bg(c(p.island))
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(6.))
                .shadow_lg()
                .text_color(c(p.ui_text))
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(summary.to_owned()),
                )
                .children(
                    crate::diagnostics_model::hidden_words(hidden)
                        .map(|w| div().text_color(c(p.ui_muted)).child(w)),
                )
                .child(
                    div()
                        .pt_1()
                        .text_color(c(p.ui_muted))
                        .child(t!("small-level")),
                )
                .children(rows)
                .into_any_element(),
        )
    }

    /// The problem indicator at the editor's top right: a check mark, or the counts; a click opens
    /// the Problems tool window (SPEC-0070 v4 behaviour 3).
    pub(super) fn problem_indicator(
        &self,
        editor: &Entity<EditorView>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        // A narrow view gets the compact indicator (SPEC-0070 v7 behaviour 12).
        let width = editor.read(cx).view_width();
        if width > 0.0 && width < crate::diagnostics_model::COMPACT_BELOW {
            return self.compact_indicator(editor, false, cx);
        }
        let p = Palette::current();
        let sign = |n: usize, rgb: u32, sign: &'static str| {
            div()
                .flex()
                .gap_1()
                .child(div().text_color(rgb_color(rgb)).child(sign))
                .child(format!("{n}"))
        };
        let (counts, level, hidden) = {
            let e = editor.read(cx);
            (
                e.status().problems,
                e.highlight_level(),
                e.hidden_by_level(),
            )
        };
        // The summary in words and the level choice in the popup (SPEC-0070 v5 behaviour 9, v6
        // behaviour 11).
        let summary = crate::diagnostics_model::summary_words(counts);
        // Marked for the window self-test, which looks for it and clicks it (SPEC-0275 behaviour
        // 12); the hover popup replaced the tooltip that used to mark it.
        let mut widget = div()
            .id("problem-indicator")
            .relative()
            .children(crate::hit_targets::mark("problem-indicator"))
            .px_1()
            .rounded(px(4.))
            .flex()
            .gap_2()
            .text_color(c(p.ui_text))
            .hover(|st| st.bg(c(p.toolbar_hover)))
            .on_click(cx.listener(|this, _, window, cx| {
                this.menu_action("ActivateProblemsViewToolWindow", window, cx)
            }));
        if let Some(mark) = crate::diagnostics_model::level_mark(level) {
            widget = widget.child(div().text_color(c(p.ui_muted)).child(mark));
        }
        match crate::diagnostics_model::indicator(counts) {
            _ if level == crate::diagnostics_model::HighlightLevel::None => {}
            crate::diagnostics_model::Indicator::Clean => {
                widget = widget.child(div().text_color(c(p.success_text)).child("✓"));
            }
            crate::diagnostics_model::Indicator::Counts {
                errors,
                warnings,
                weak,
            } => {
                if errors > 0 {
                    widget = widget.child(sign(errors, p.problem_mark("ERRORS_ATTRIBUTES"), "●"));
                }
                if warnings > 0 {
                    widget =
                        widget.child(sign(warnings, p.problem_mark("WARNING_ATTRIBUTES"), "▲"));
                }
                if weak > 0 {
                    widget =
                        widget.child(sign(weak, p.problem_mark("WEAK_WARNING_ATTRIBUTES"), "▲"));
                }
            }
        }
        // ↑ ↓ act as ⇧F2 and F2 (SPEC-0070 v5 behaviour 9).
        let arrow = |id: &'static str,
                     tip: &'static ferris_idea_ui::tooltip::Control,
                     glyph: &'static str,
                     forward: bool,
                     cx: &mut Context<Self>| {
            div()
                .id(id)
                .px_1()
                .rounded(px(4.))
                .text_color(c(p.ui_muted))
                .hover(|st| st.bg(c(p.toolbar_hover)))
                .tip(tip)
                .child(glyph)
                .on_click(cx.listener(move |this, _, _, cx| this.goto_problem(forward, cx)))
        };
        let clean = matches!(
            crate::diagnostics_model::indicator(counts),
            crate::diagnostics_model::Indicator::Clean
        );
        let popup = self.level_popup_element(&summary, level, hidden, cx);
        div()
            .id("problem-indicator-area")
            .cursor_default()
            .absolute()
            .top(px(4.))
            .right(px(18.))
            .flex()
            .items_center()
            .gap_1()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.indicator_hover.0 = *hovered;
                cx.notify();
            }))
            .child(widget)
            .children(popup)
            .when(!clean, |d| {
                d.child(arrow(
                    "problem-previous",
                    declared!(EDITOR_TABS, "problem-previous"),
                    "⌃",
                    false,
                    cx,
                ))
                .child(arrow(
                    "problem-next",
                    declared!(EDITOR_TABS, "problem-next"),
                    "⌄",
                    true,
                    cx,
                ))
            })
            .into_any_element()
    }

    /// The compact problem indicator of a narrow view or of the second group's view: one sign
    /// and the sum on the editor's background; a click opens the Problems tool window (SPEC-0070
    /// v7 behaviour 12).
    pub(super) fn compact_indicator(
        &self,
        editor: &Entity<EditorView>,
        second: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        use crate::diagnostics_model::{Compact, compact};
        let p = Palette::current();
        let (counts, level) = {
            let e = editor.read(cx);
            (e.status().problems, e.highlight_level())
        };
        let (sign, rgb) = match compact(counts, level) {
            Compact::Off => ("⊘", p.ui_muted),
            Compact::Clean => ("✓", p.success_text),
            Compact::Sum { severity, total } => {
                let (key, sign) = match severity {
                    0 => ("ERRORS_ATTRIBUTES", "●"),
                    1 => ("WARNING_ATTRIBUTES", "▲"),
                    _ => ("WEAK_WARNING_ATTRIBUTES", "▲"),
                };
                let colour = p.problem_mark(key);
                return self
                    .compact_frame(second, cx)
                    .child(div().text_color(rgb_color(colour)).child(sign))
                    .child(total.to_string())
                    .into_any_element();
            }
        };
        self.compact_frame(second, cx)
            .child(div().text_color(c(rgb)).child(sign))
            .into_any_element()
    }

    pub(super) fn compact_frame(
        &self,
        second: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        let id = if second {
            "problem-indicator-compact-2"
        } else {
            "problem-indicator-compact"
        };
        div()
            .id(id)
            .children(crate::hit_targets::mark(id))
            .cursor_default()
            .absolute()
            .top(px(4.))
            .right(px(18.))
            .max_w(px(crate::diagnostics_model::COMPACT_MAX_WIDTH))
            .overflow_hidden()
            .px_1()
            .flex()
            .items_center()
            .gap_1()
            .bg(rgb_color(p.background))
            .border_1()
            .border_color(c(p.popup_border))
            .rounded(px(4.))
            .text_color(c(p.ui_text))
            .hover(|st| st.bg(c(p.toolbar_hover)))
            .on_click(cx.listener(|this, _, window, cx| {
                this.menu_action("ActivateProblemsViewToolWindow", window, cx)
            }))
    }

    /// The error stripe along the editor's right edge: a mark per line with problems at the line's
    /// height in the whole file; a click jumps there, the tooltip lists the line's messages
    /// (SPEC-0070 v5 behaviour 8).
    pub(super) fn error_stripe(
        &self,
        editor: &Entity<EditorView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::current();
        let (marks, lines) = {
            let e = editor.read(cx);
            (e.stripe_marks(), e.line_count())
        };
        // The find bar's matches in the active editor get marks of their own (SPEC-0065 v4
        // behaviour 9, OBS-0023 L25).
        let find_lines: Vec<(usize, usize)> = match (&self.find, self.active_editor()) {
            (Some(bar), Some(active)) if active == *editor => {
                let e = editor.read(cx);
                let mut v: Vec<(usize, usize)> = bar
                    .state
                    .matches
                    .iter()
                    .map(|m| (e.line_of(m.start), m.start))
                    .collect();
                v.dedup_by_key(|(l, _)| *l);
                v
            }
            _ => Vec::new(),
        };
        // The usages of the symbol at the caret, marked like find results and drawn below the
        // problems (SPEC-0295 behaviour 6).
        let occurrence_lines: Vec<(usize, usize, u32)> = {
            let e = editor.read(cx);
            crate::occurrence_model::stripe_lines(e.occurrence_marks(), |o| e.line_of(o))
                .into_iter()
                .filter_map(|l| {
                    let key = crate::occurrence_model::scheme_key(l.kind);
                    let colour = p.scheme_stripe(key).or_else(|| p.scheme_background(key))?;
                    Some((l.line, l.offset, colour))
                })
                .collect()
        };
        let find_colour = p
            .scheme_stripe("TEXT_SEARCH_RESULT_ATTRIBUTES")
            .or_else(|| p.scheme_background("TEXT_SEARCH_RESULT_ATTRIBUTES"))
            .unwrap_or(0x2f6f6f);
        let colour = |m: &crate::diagnostics_model::StripeMark| {
            let key = if m.unused {
                "NOT_USED_ELEMENT_ATTRIBUTES"
            } else {
                match m.severity {
                    crate::diagnostics_model::Severity::Error => "ERRORS_ATTRIBUTES",
                    crate::diagnostics_model::Severity::Warning => "WARNING_ATTRIBUTES",
                    crate::diagnostics_model::Severity::Weak => "WEAK_WARNING_ATTRIBUTES",
                }
            };
            p.scheme_stripe(key)
                .or_else(|| p.scheme_effect(key))
                .unwrap_or(0xf2c55c)
        };
        div()
            .id("error-stripe")
            .cursor_default()
            .absolute()
            .top(px(28.))
            .bottom(px(4.))
            .right(px(2.))
            .w(px(12.))
            .children(occurrence_lines.into_iter().map(|(line, offset, colour)| {
                let fraction = crate::diagnostics_model::stripe_fraction(line, lines);
                div()
                    .id(("occurrence-stripe-mark", line))
                    .absolute()
                    .top(gpui::relative(fraction))
                    .left(px(2.))
                    .w(px(8.))
                    .h(px(4.))
                    .cursor_pointer()
                    .child(div().w_full().h(px(2.)).bg(rgb_color(colour)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.jump_to_offset(offset, window, cx)
                    }))
            }))
            .children(find_lines.into_iter().map(|(line, offset)| {
                let fraction = crate::diagnostics_model::stripe_fraction(line, lines);
                div()
                    .id(("find-stripe-mark", line))
                    .absolute()
                    .top(gpui::relative(fraction))
                    .left(px(2.))
                    .w(px(8.))
                    .h(px(4.))
                    .cursor_pointer()
                    .child(div().w_full().h(px(2.)).bg(rgb_color(find_colour)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.jump_to_offset(offset, window, cx)
                    }))
            }))
            .children(marks.into_iter().map(|m| {
                let fraction = crate::diagnostics_model::stripe_fraction(m.line, lines);
                let offset = m.offset;
                // The mark keeps no inspection id: an own message has its source in front.
                let shown = |s: &String| crate::finding_words::problem(s, None);
                let tip = ferris_idea_ui::tooltip::Tip {
                    title: m.messages.first().map(shown).unwrap_or_default(),
                    shortcut: String::new(),
                    details: m.messages.iter().skip(1).map(shown).collect(),
                };
                div()
                    .id(("stripe-mark", m.line))
                    .absolute()
                    .top(gpui::relative(fraction))
                    .left(px(2.))
                    .w(px(8.))
                    .h(px(6.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(div().w_full().h(px(3.)).bg(rgb_color(colour(&m))))
                    .tip_text(format!("stripe-mark-{}", m.line), tip)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.jump_to_offset(offset, window, cx)
                    }))
            }))
    }

    /// Puts the caret of the active editor at char `offset` and focuses it (stripe marks).
    pub(super) fn jump_to_offset(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        self.remember_place(cx);
        editor.update(cx, |e, cx| e.select_range(offset..offset, cx));
        self.focus_active(window, cx);
        cx.notify();
    }
}
