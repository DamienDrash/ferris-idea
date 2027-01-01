//! Tooltips on the window's controls (`SPEC-0294`): `.tip(declared!(AREA, "name"))` gives an element
//! the tooltip of its declared control, `.tip_text(name, tip)` one made for this moment. Both draw
//! the shared view of `ferris_idea_ui::tooltip`, note the control for the inspection (MCP
//! `ui_tooltips`, window self-test) and mark it for the self-test's pointer. A person reads them in
//! the window's language (`SPEC-0369`, `tooltips.ftl`); agents and the self-test read them in English.

use ferris_idea_i18n::{self as i18n, t};
use ferris_idea_ui::keymap::local_keys;
use ferris_idea_ui::tooltip::{self, Control, Tip, view::TooltipView};
use gpui::{App, ParentElement, StatefulInteractiveElement};

pub use ferris_idea_ui::declared;

/// Whether shortcuts are written the macOS way.
pub fn macos() -> bool {
    cfg!(target_os = "macos")
}

/// The tooltip view saying `tip` in the current theme.
pub fn view(tip: Tip, cx: &mut App) -> gpui::AnyView {
    TooltipView::build(tip, crate::palette::Palette::current().tooltip, cx)
}

// i18n-id: tip-*

/// The title of `control` in the window's language, also its name for a screen reader.
pub fn title(control: &Control) -> String {
    i18n::message(&format!("tip-{}", control.name))
}

/// The tooltip of `control` in the window's language, with the shortcut in the keymap in use.
pub fn of(control: &Control) -> Tip {
    let mut tip = Tip::of(control, &crate::keymaps::current(), macos());
    tip.title = title(control);
    if control.detail.is_some() {
        let detail = i18n::message(&format!("tip-{}.detail", control.name));
        tip.details = vec![local_keys(&detail, macos())];
    }
    tip
}

/// Hides shown tooltips on every key press (behaviour 6).
pub fn install(cx: &mut App) {
    cx.intercept_keystrokes(|_, window, _| {
        if tooltip::shown().is_some() {
            tooltip::dismiss_all();
            window.refresh();
        } else {
            tooltip::dismiss_all();
        }
    })
    .detach();
}

/// Hides the shown tooltip when its control is pressed: a button that opens a menu or popup left
/// its tooltip standing next to it (`SPEC-0294` v4 behaviour 6). Runs in the capture phase, so a
/// control that stops the event still hides it.
fn hide_on_press(_: &gpui::MouseDownEvent, window: &mut gpui::Window, _: &mut App) {
    if tooltip::shown().is_some() {
        tooltip::dismiss_all();
        window.refresh();
    }
}

/// The tooltip of a control, as an element builder.
pub trait Tipped: Sized {
    /// The tooltip of the declared `control`, its text made from the keymap in use when it appears.
    fn tip(self, control: &'static Control) -> Self;
    /// A tooltip made for this moment for the control `name`.
    fn tip_text(self, name: impl Into<String>, tip: Tip) -> Self;
    /// A tooltip for the control `name` made by `make` when it appears (its shortcut from the
    /// keymap in use at that moment).
    fn tip_with(self, name: impl Into<String>, make: impl Fn() -> Tip + 'static) -> Self;
}

impl<E: StatefulInteractiveElement + ParentElement> Tipped for E {
    fn tip(self, control: &'static Control) -> Self {
        tooltip::declare_control(control);
        self.capture_any_mouse_down(hide_on_press)
            .children(crate::hit_targets::mark(control.name))
            .tooltip(move |_, cx| view(of(control), cx))
    }

    fn tip_text(self, name: impl Into<String>, tip: Tip) -> Self {
        let name = name.into();
        // An empty tip marks the control without a tooltip (a tab without its path, SPEC-0059 v9
        // behaviour 17).
        let shown = !(tip.title.is_empty() && tip.details.is_empty());
        if shown {
            tooltip::declare(&name, &tip);
        }
        let marked = self
            .capture_any_mouse_down(hide_on_press)
            .children(crate::hit_targets::mark(name));
        if shown {
            marked.tooltip(move |_, cx| view(tip.clone(), cx))
        } else {
            marked
        }
    }

    fn tip_with(self, name: impl Into<String>, make: impl Fn() -> Tip + 'static) -> Self {
        let name = name.into();
        tooltip::declare(&name, &i18n::in_english(&make));
        self.capture_any_mouse_down(hide_on_press)
            .children(crate::hit_targets::mark(name))
            .tooltip(move |_, cx| view(make(), cx))
    }
}

/// A ▶ run marker in the gutter (`SPEC-0294` behaviour 4).
pub fn run_marker() -> Tip {
    run_marker_in(&crate::keymaps::current(), macos())
}

fn run_marker_in(keymap: &ferris_idea_ui::keymap::Keymap, macos: bool) -> Tip {
    Tip::of_action(t!("menu-group-run"), "RunClass", keymap, macos)
        .with_detail(t!("gutter-run-hint"))
}

/// A folding mark in the gutter (behaviour 4).
pub fn fold_mark(folded: bool) -> Tip {
    Tip::plain(if folded {
        t!("gutter-unfold")
    } else {
        t!("gutter-fold")
    })
}

/// What a breakpoint does besides stopping, for its tooltip.
#[derive(Debug, Clone, Copy, Default)]
pub struct BreakpointFacts<'a> {
    /// Switched off.
    pub disabled: bool,
    /// Condition expression.
    pub condition: Option<&'a str>,
    /// Pass count.
    pub hit_condition: Option<&'a str>,
    /// Message logged instead of stopping.
    pub log_message: Option<&'a str>,
    /// Why the running debug session could not bind it (`SPEC-0127` v5 behaviour 14).
    pub not_bound: Option<&'a str>,
}

/// A breakpoint in the gutter (behaviour 4).
pub fn breakpoint(facts: BreakpointFacts<'_>) -> Tip {
    let mut tip = Tip::plain(if facts.disabled {
        t!("gutter-breakpoint-off")
    } else {
        t!("gutter-breakpoint")
    });
    if let Some(c) = facts.condition {
        tip = tip.with_detail(t!("gutter-condition", condition = c));
    }
    if let Some(h) = facts.hit_condition {
        tip = tip.with_detail(t!("gutter-pass-count", count = h));
    }
    if let Some(m) = facts.log_message {
        tip = tip.with_detail(t!("gutter-logs", message = m));
        tip = tip.with_detail(t!("gutter-goes-on"));
    }
    if let Some(r) = facts.not_bound {
        tip = tip.with_detail(t!("gutter-not-bound", why = r));
    }
    tip.with_detail(t!("gutter-edit-hint"))
}

/// The tooltip of a breakpoint with `props` (`SPEC-0294` behaviour 4), and why the running
/// session did not bind it (`SPEC-0127` v5 behaviour 14).
pub fn breakpoint_tip(props: &crate::debug_model::BreakpointProps, not_bound: Option<&str>) -> Tip {
    breakpoint(BreakpointFacts {
        disabled: props.disabled,
        condition: props.condition.as_deref(),
        hit_condition: props.hit_condition.as_deref(),
        log_message: props.log_message.as_deref(),
        not_bound,
    })
}

/// The tooltips of the breakpoints of one file with properties or not bound, by 0-based line;
/// others say they are plain line breakpoints.
pub fn breakpoint_tips(
    props: Option<&std::collections::BTreeMap<usize, crate::debug_model::BreakpointProps>>,
    unbound: Option<&std::collections::BTreeMap<usize, String>>,
) -> std::collections::BTreeMap<usize, Tip> {
    let plain = crate::debug_model::BreakpointProps::default();
    let lines: std::collections::BTreeSet<usize> = props
        .into_iter()
        .flat_map(|m| m.keys())
        .chain(unbound.into_iter().flat_map(|m| m.keys()))
        .copied()
        .collect();
    lines
        .into_iter()
        .map(|l| {
            let p = props.and_then(|m| m.get(&l)).unwrap_or(&plain);
            let reason = unbound.and_then(|m| m.get(&l)).map(String::as_str);
            (l, breakpoint_tip(p, reason))
        })
        .collect()
}

/// The tooltips of a line's gutter icons as the hint below the caret shows them (`SPEC-0294`
/// v5 behaviour 12): one icon after the other, its title with the shortcut in brackets, then
/// its detail lines; an icon without any text is left out.
pub fn gutter_tips_text(tips: &[Tip]) -> String {
    tips.iter()
        .filter_map(|t| {
            let mut lines = Vec::new();
            let title = t.title.trim();
            match (title.is_empty(), t.shortcut.is_empty()) {
                (false, false) => lines.push(format!("{title} ({})", t.shortcut)),
                (false, true) => lines.push(title.to_owned()),
                (true, false) => lines.push(t.shortcut.clone()),
                (true, true) => {}
            }
            lines.extend(t.details.iter().filter(|d| !d.trim().is_empty()).cloned());
            (!lines.is_empty()).then(|| lines.join("\n"))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0369 behaviours 2 and 3: every declared title and detail is the English message of its
    /// name, one text per name, and no message is left over.
    #[test]
    fn every_declared_tooltip_is_an_english_message() {
        let english = i18n::Catalog::new("en");
        let mut wanted = std::collections::BTreeSet::new();
        let areas = tooltip::AREAS.iter().flat_map(|a| a.controls);
        let own = crate::tickets_view::controls()
            .into_iter()
            .chain(crate::cockpit_view::controls());
        for control in areas.chain(own) {
            let id = format!("tip-{}", control.name);
            assert_eq!(english.format(&id, &[]), control.title, "{id}");
            wanted.insert(id.clone());
            if let Some(detail) = control.detail {
                let id = format!("{id}.detail");
                let shown = local_keys(&english.format(&id, &[]), macos());
                assert_eq!(shown, detail, "{id}");
                wanted.insert(id);
            }
        }
        let ids: Vec<&str> = (wanted.iter().map(String::as_str))
            .filter(|id| !id.contains('.'))
            .collect();
        crate::menu_texts::in_every_language(ids);
        let nothing = english.format("tip-start-nothing", &[]);
        assert_eq!(nothing, "Nothing to run in the current file");
        for id in i18n::syntax::message_ids(i18n::SOURCE) {
            if id.starts_with("tip-") && !id.starts_with("tip-start-") {
                assert!(wanted.contains(&id), "{id} has no control any more");
            }
        }
    }

    // SPEC-0294 AK-4.
    #[test]
    fn gutter_icons_explain_themselves() {
        let mac = ferris_idea_ui::keymap::Keymap::bundled_macos();
        assert_eq!(
            run_marker_in(&mac, true).text(),
            "Run ⌃⇧R\nClick to run or debug"
        );
        assert_eq!(fold_mark(false).text(), "Click to fold");
        assert_eq!(fold_mark(true).text(), "Click to unfold");
        assert_eq!(
            breakpoint(BreakpointFacts::default()).text(),
            "Line breakpoint\nRight click to edit"
        );
        let full = breakpoint(BreakpointFacts {
            disabled: true,
            condition: Some("i > 3"),
            hit_condition: Some("2"),
            log_message: Some("i={i}"),
            not_bound: None,
        });
        assert_eq!(
            full.text(),
            "Line breakpoint (disabled)\nCondition: i > 3\nPass count: 2\nLogs: i={i}\nDoes not suspend\nRight click to edit"
        );
        let long = breakpoint(BreakpointFacts {
            condition: Some(&"x".repeat(300)),
            ..BreakpointFacts::default()
        });
        assert_eq!(long.details[0].chars().count(), tooltip::MAX_DETAIL_CHARS);
        assert!(long.details[0].ends_with('…'));
    }

    // SPEC-0127 v5 AK-9: a breakpoint the session did not bind says why, before the edit hint.
    #[test]
    fn breakpoint_not_bound_line() {
        let tip = breakpoint(BreakpointFacts {
            condition: Some("n == 2"),
            not_bound: Some("no code at this line"),
            ..BreakpointFacts::default()
        });
        assert_eq!(
            tip.text(),
            "Line breakpoint\nCondition: n == 2\nNot bound: no code at this line\nRight click to edit"
        );
    }

    /// SPEC-0294 AK-12 (v5): the tips of a line read as one text, icon after icon.
    #[test]
    fn gutter_tips_read_as_one_text() {
        let run = Tip {
            title: "Run 'main'".into(),
            shortcut: "⌃⇧R".into(),
            details: Vec::new(),
        };
        let mark = Tip {
            title: "Bookmark".into(),
            shortcut: String::new(),
            details: vec!["Mnemonic 3".into(), " ".into()],
        };
        assert_eq!(
            gutter_tips_text(std::slice::from_ref(&run)),
            "Run 'main' (⌃⇧R)"
        );
        assert_eq!(
            gutter_tips_text(&[run, Tip::plain(""), mark]),
            "Run 'main' (⌃⇧R)\n\nBookmark\nMnemonic 3"
        );
        assert_eq!(gutter_tips_text(&[]), "");
    }

    // SPEC-0294 AK-4: the breakpoint's tooltip comes from its saved properties.
    #[test]
    fn breakpoint_tips_come_from_the_properties() {
        let mut props = std::collections::BTreeMap::new();
        props.insert(
            4,
            crate::debug_model::BreakpointProps {
                condition: Some("n == 2".into()),
                ..Default::default()
            },
        );
        props.insert(
            9,
            crate::debug_model::BreakpointProps {
                log_message: Some("n is {n}".into()),
                disabled: true,
                ..Default::default()
            },
        );
        let tips = breakpoint_tips(Some(&props), None);
        assert_eq!(
            tips[&4].text(),
            "Line breakpoint\nCondition: n == 2\nRight click to edit"
        );
        assert_eq!(
            tips[&9].text(),
            "Line breakpoint (disabled)\nLogs: n is {n}\nDoes not suspend\nRight click to edit"
        );
        assert!(breakpoint_tips(None, None).is_empty());
        // SPEC-0127 v5: a plain breakpoint the session did not bind gets a tip of its own.
        let unbound = std::collections::BTreeMap::from([(2, "no code".to_owned())]);
        let tips = breakpoint_tips(None, Some(&unbound));
        assert_eq!(
            tips[&2].text(),
            "Line breakpoint\nNot bound: no code\nRight click to edit"
        );
    }
}
