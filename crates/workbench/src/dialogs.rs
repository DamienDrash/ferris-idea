//! Simple confirmations as native alerts (`SPEC-0281` behaviour 6), and questions drawn in the
//! window (`SPEC-0281` v2 behaviour 6, `SPEC-0261` v4 behaviour 5).
//!
//! GPUI 0.2 has no accessibility tree (ADR-0019), so a question Ferris IDEA draws itself is invisible
//! to screen readers. A question whose answers are only buttons is asked with the platform's alert
//! instead (on macOS a system sheet on the window, read and pressed by accessibility clients; on
//! Linux GPUI draws it). The window self-test cannot answer a native alert, so it sets
//! [`DrawnConfirmations`] and gets the same question drawn in the window (behaviour 7).
//!
//! A question that keeps Ferris IDEA from quitting or a window from closing is always drawn
//! ([`DrawnQuestion`]): a system sheet that does not appear (seen with Stage Manager on macOS 27)
//! would leave no way out.

use std::cell::Cell;
use std::time::Instant;

use gpui::{App, Global, Keystroke};

use crate::drawn_prompt::SETTLE;

/// Set by the window self-test: confirmations are drawn in the window instead of native alerts.
pub struct DrawnConfirmations;

impl Global for DrawnConfirmations {}

/// Whether confirmations are asked in native alerts.
pub fn native_alerts(cx: &App) -> bool {
    !cx.has_global::<DrawnConfirmations>()
}

/// What the keyboard did to a [`DrawnQuestion`] since it is shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestionKeys {
    /// The answer Tab or an arrow moved the ring to; `None`: it stands on the default.
    moved: Option<usize>,
    /// When the question was drawn first.
    shown: Cell<Option<Instant>>,
    /// The tick boxes offered under the question, each ticked or not.
    ticks: Vec<(Tick, bool)>,
}

/// A tick box under a question; none is ever ticked at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// "Do this from now on" (`SPEC-0393` behaviour 5).
    FromNowOn,
    /// The cap of running time offered when agents are kept the first time (behaviour 22).
    FourHours,
}

/// A question with buttons, drawn by Ferris IDEA above everything else in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnQuestion {
    /// Headline.
    pub message: String,
    /// Below the headline; line breaks are kept.
    pub detail: String,
    /// Button labels in the order of the answers.
    pub buttons: Vec<String>,
    /// The answer with the focus ring at first, which Return gives until the ring is moved.
    pub default: usize,
    /// The answer Escape gives, if any.
    pub cancel: Option<usize>,
    /// Where the keyboard is in it; a new question starts with the default of this.
    pub keys: QuestionKeys,
}

impl DrawnQuestion {
    /// The quit question of `SPEC-0261` behaviour 2: the first answer is the default, the one
    /// without a choice cancels.
    pub fn quit(q: &crate::quit_model::QuitQuestion) -> Self {
        Self {
            message: q.message.clone(),
            detail: q.detail.clone(),
            buttons: q.answers.iter().map(|(l, _)| worded(l)).collect(),
            default: 0,
            cancel: q.answers.iter().position(|(_, c)| c.is_none()),
            keys: Default::default(),
        }
    }

    /// A notice with only OK, which Return and Escape both close (`SPEC-0261` behaviour 15).
    pub fn notice(message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            detail: detail.into(),
            buttons: vec!["OK".into()],
            default: 0,
            cancel: Some(0),
            keys: Default::default(),
        }
    }

    /// The question before closing a remote project with `unsaved` files (`SPEC-0317` behaviour
    /// 11, `SPEC-0281` v2 behaviour 6): Save All (default), Don't Save, Cancel.
    pub fn remote_close(unsaved: &[String]) -> Self {
        Self::close(true, unsaved)
    }

    /// [`Self::remote_close`] for a project whose files are on this computer (`SPEC-0317` v15
    /// detail 2).
    pub fn local_close(unsaved: &[String]) -> Self {
        Self::close(false, unsaved)
    }

    fn close(remote: bool, unsaved: &[String]) -> Self {
        let count = unsaved.len();
        let message = if remote {
            ferris_idea_i18n::protected!("f3-unsaved-remote", count = count)
        } else {
            ferris_idea_i18n::protected!("f3-unsaved-files", count = count)
        };
        Self {
            message: message.into(),
            detail: unsaved.join("\n"),
            buttons: vec![
                ferris_idea_i18n::protected!("f3-save-all").into(),
                ferris_idea_i18n::protected!("f3-dont-save").into(),
                ferris_idea_i18n::protected!("close-agents-cancel").into(),
            ],
            default: 0,
            cancel: Some(2),
            keys: Default::default(),
        }
    }

    /// The question with `tick` under it, not ticked.
    pub fn offering(mut self, tick: Tick) -> Self {
        self.keys.ticks.push((tick, false));
        self
    }

    /// The tick boxes, in the order drawn.
    pub fn ticks(&self) -> &[(Tick, bool)] {
        &self.keys.ticks
    }

    /// Whether `tick` is ticked; `None` where it is not offered.
    pub fn ticked(&self, tick: Tick) -> Option<bool> {
        let of = self.keys.ticks.iter().find(|(t, _)| *t == tick);
        of.map(|(_, on)| *on)
    }

    /// Ticks `tick` or takes the tick away.
    pub fn toggle(&mut self, tick: Tick) {
        for (t, on) in &mut self.keys.ticks {
            *on ^= *t == tick;
        }
    }

    /// The tick box the ring is on: their places come before the buttons.
    pub fn ring_on_tick(&self) -> Option<Tick> {
        let at = self.keys.moved?.checked_sub(self.buttons.len())?;
        self.keys.ticks.get(at).map(|(t, _)| *t)
    }

    /// The answer a key gives: Return the one with the ring, Escape the cancel answer.
    pub fn answer_for_key(&self, key: &str) -> Option<usize> {
        match key {
            "enter" => Some(self.focused_answer()),
            "escape" => self.cancel,
            _ => None,
        }
    }

    /// The answer with the focus ring (`SPEC-0261` v12 behaviour 5a).
    pub fn focused_answer(&self) -> usize {
        (self.keys.moved)
            .filter(|i| *i < self.buttons.len())
            .unwrap_or(self.default)
    }

    /// Notes that the question is drawn at `now`; only the first time counts.
    pub fn drawn_at(&self, now: Instant) {
        self.keys.shown.set(self.keys.shown.get().or(Some(now)));
    }

    /// Takes a key pressed at `now` and returns the answer it gives, if any (`SPEC-0261` v12
    /// behaviour 5a). Tab, Shift+Tab, Left and Right move the ring in the order drawn.
    pub fn key(&mut self, stroke: &Keystroke, held: bool, now: Instant) -> Option<usize> {
        let m = &stroke.modifiers;
        if held || m.control || m.alt || m.platform || m.function {
            return None;
        }
        match (stroke.key.as_str(), m.shift) {
            (key @ ("enter" | "escape"), false) => return self.answer_for_key(key),
            // A stray Space quits and closes nothing: it presses only what was chosen, or Cancel.
            ("space", false) => {
                if let Some(tick) = self.ring_on_tick() {
                    self.toggle(tick);
                    return None;
                }
                let at = self.focused_answer();
                return (self.keys.moved.is_some() || self.cancel == Some(at)).then_some(at);
            }
            ("tab", back) => self.move_ring(back, now),
            ("left", false) => self.move_ring(true, now),
            ("right", false) => self.move_ring(false, now),
            // Whoever types on into the question gives at most its default.
            _ if stroke.key_char.as_deref().is_some_and(|c| !c.is_empty()) => {
                self.keys.moved = None;
            }
            _ => {}
        }
        None
    }

    fn move_ring(&mut self, back: bool, now: Instant) {
        let settled = |at: Instant| now.saturating_duration_since(at) >= SETTLE;
        if !self.keys.shown.get().is_some_and(settled) {
            return;
        }
        let n = self.buttons.len();
        let ticks = n..n + self.keys.ticks.len();
        let order: Vec<usize> = ticks.chain(self.drawn_order()).collect();
        let focused = self.keys.moved.unwrap_or(self.default);
        let at = order.iter().position(|i| *i == focused).unwrap_or(0);
        let step = if back { order.len() - 1 } else { 1 };
        self.keys.moved = Some(order[(at + step) % order.len()]);
    }

    /// The buttons as drawn, left to right: the default rightmost (macOS order), the others in
    /// reverse, so Cancel comes first.
    pub fn drawn_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.buttons.len())
            .rev()
            .filter(|i| *i != self.default)
            .collect();
        order.push(self.default);
        order
    }
}

/// The label of a quit or close answer in the window's language; `key` is the English label the
/// question's model gives it.
fn worded(key: &str) -> String {
    use ferris_idea_i18n::protected;
    String::from(match key {
        "Stop and Quit" => protected!("f3-quit-stop"), // not-shown: the answers' keys
        "Save All and Quit" => protected!("f3-quit-save"), // not-shown: the answers' keys
        "Quit Without Saving" => protected!("f3-quit-discard"), // not-shown: the answers' keys
        "Quit" => protected!("f3-quit"),               // not-shown: the answers' keys
        "Stop and Close" => protected!("f3-close-stop"), // not-shown: the answers' keys
        "Save All and Close" => protected!("f3-close-save"), // not-shown: the answers' keys
        "Close Without Saving" => protected!("f3-close-discard"), // not-shown: the answers' keys
        _ => protected!("close-agents-cancel"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quit_model::question;

    #[test]
    fn the_quit_question_is_drawn_with_its_message_detail_and_buttons() {
        let q = question(
            &["a.txt".into()],
            &["web: run configuration \"dev\"".into()],
        )
        .unwrap();
        let d = DrawnQuestion::quit(&q);
        assert_eq!(d.message, "Save changes before quitting?");
        assert_eq!(d.detail, q.detail);
        assert!(d.detail.contains("a.txt") && d.detail.contains("Still running"));
        assert_eq!(
            d.buttons,
            ["Save All and Quit", "Quit Without Saving", "Cancel"]
        );
        assert_eq!(d.answer_for_key("enter"), Some(0));
        assert_eq!(d.answer_for_key("escape"), Some(2));
        assert_eq!(d.answer_for_key("x"), None);
        assert_eq!(d.drawn_order(), [2, 1, 0]);

        let running = question(&[], &["web: run configuration \"dev\"".into()]).unwrap();
        let d = DrawnQuestion::quit(&running);
        assert_eq!(d.message, "Stop running processes and quit?");
        assert_eq!(d.buttons, ["Stop and Quit", "Cancel"]);
        assert_eq!(d.answer_for_key("escape"), Some(1));
        assert_eq!(d.drawn_order(), [1, 0]);
    }

    #[test]
    fn the_notice_has_only_ok() {
        let d = DrawnQuestion::notice("Ferris IDEA did not quit", "not saved: a.txt");
        assert_eq!(d.buttons, ["OK"]);
        assert_eq!(d.answer_for_key("enter"), Some(0));
        assert_eq!(d.answer_for_key("escape"), Some(0));
        assert_eq!(d.drawn_order(), [0]);
    }

    #[test]
    fn the_remote_close_question_names_the_files() {
        let d = DrawnQuestion::remote_close(&["a.rs".into(), "b.rs".into()]);
        assert_eq!(d.message, "2 remote files are unsaved");
        assert_eq!(d.detail, "a.rs\nb.rs");
        assert_eq!(d.buttons, ["Save All", "Don't Save", "Cancel"]);
        assert_eq!(d.answer_for_key("escape"), Some(2));
        assert_eq!(
            DrawnQuestion::remote_close(&["a.rs".into()]).message,
            "1 remote file is unsaved"
        );
        let local = DrawnQuestion::local_close(&["/w/a.rs".into()]);
        assert_eq!(local.message, "1 file is unsaved");
        assert_eq!(
            (local.detail.as_str(), &local.buttons),
            ("/w/a.rs", &d.buttons)
        );
    }

    /// Presses `key` at `now`, as the window does.
    fn press(d: &mut DrawnQuestion, key: &'static str, now: Instant) -> Option<usize> {
        let mut stroke = Keystroke::parse(key).unwrap();
        if key == "x" || key == "space" {
            stroke.key_char = Some(if key == "x" { "x" } else { " " }.into());
        }
        d.key(&stroke, false, now)
    }

    /// `SPEC-0261` v12 behaviour 5a: the ring reaches every answer, wraps, and only a chosen one
    /// is pressed.
    #[test]
    fn the_ring_reaches_every_answer() {
        let start = Instant::now();
        let late = start + SETTLE;
        let new = || {
            let d = DrawnQuestion::local_close(&["a.rs".into()]);
            d.drawn_at(start);
            d.drawn_at(late);
            d
        };
        for (keys, answer) in [
            ("enter", Some(0)),
            ("tab enter", Some(2)),
            ("tab tab enter", Some(1)),
            ("tab tab space", Some(1)),
            ("tab tab tab enter", Some(0)),
            ("shift-tab enter", Some(1)),
            ("left enter", Some(1)),
            ("left left enter", Some(2)),
            ("right enter", Some(2)),
            ("left escape", Some(2)),
            // Nothing chosen: a stray Space neither saves nor closes.
            ("space", None),
            // Typing on takes the choice back.
            ("left x enter", Some(0)),
            ("left x space", None),
            ("left ctrl-enter", None),
            ("left cmd-enter", None),
            ("left alt-enter", None),
        ] {
            let mut d = new();
            let given = keys
                .split(' ')
                .filter_map(|k| press(&mut d, k, late))
                .last();
            assert_eq!(given, answer, "{keys}");
        }
        // Tab and Return typed just as the question appears give the default.
        let mut d = new();
        let early = late - std::time::Duration::from_millis(1);
        assert_eq!(press(&mut d, "left", early), None);
        assert_eq!(press(&mut d, "tab", early), None);
        assert_eq!(press(&mut d, "enter", early), Some(0));
        // So does a question no frame has shown yet; a held key gives nothing.
        let mut d = DrawnQuestion::local_close(&["a.rs".into()]);
        assert_eq!(press(&mut d, "left", late), None);
        assert_eq!(d.focused_answer(), 0);
        assert_eq!(d.key(&Keystroke::parse("enter").unwrap(), true, late), None);
        // The notice's only answer is its cancel answer, so Space closes it.
        let mut d = DrawnQuestion::notice("Not closed", "why");
        assert_eq!(press(&mut d, "space", late), Some(0));
    }

    /// SPEC-0393 behaviour 5: "Do this from now on" is one stop of the ring, only Space ticks it, and
    /// Return there still gives the default.
    #[test]
    fn the_tick_box_is_reached_and_ticked_by_keys() {
        let q = crate::close_model::agents_question(&["shop".into()], &["a".into()]);
        let mut q = q.unwrap();
        let shown = Instant::now();
        q.drawn_at(shown);
        let now = shown + SETTLE;
        let press = |q: &mut DrawnQuestion, key: &'static str| {
            q.key(&Keystroke::parse(key).unwrap(), false, now)
        };
        assert_eq!(q.ticked(Tick::FromNowOn), Some(false));
        assert_eq!(press(&mut q, "space"), None, "a stray Space ticks nothing");
        assert_eq!(q.ticked(Tick::FromNowOn), Some(false));
        press(&mut q, "tab");
        assert_eq!(q.ring_on_tick(), Some(Tick::FromNowOn));
        assert_eq!(press(&mut q, "space"), None);
        assert_eq!(q.ticked(Tick::FromNowOn), Some(true));
        assert_eq!(q.answer_for_key("enter"), Some(q.default));
        press(&mut q, "tab");
        assert_eq!(q.ring_on_tick(), None);
        assert_eq!(q.answer_for_key("enter"), Some(2), "Cancel is next");
        press(&mut q, "shift-tab");
        press(&mut q, "space");
        assert_eq!(q.ticked(Tick::FromNowOn), Some(false));
        let quit = crate::quit_model::agents_question(&["a".into()]).unwrap();
        assert!(quit.ticks().is_empty(), "quitting always asks");
        // SPEC-0393 behaviour 22: the offered cap is a stop of its own.
        let mut quit = quit.offering(Tick::FourHours);
        quit.drawn_at(shown);
        press(&mut quit, "tab");
        press(&mut quit, "space");
        assert_eq!(quit.ticks(), [(Tick::FourHours, true)]);
    }
}
