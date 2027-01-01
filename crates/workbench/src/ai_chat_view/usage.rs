//! The last turn's use and the plan's limits above the status line of an agent session
//! (`SPEC-0368` v2.12 behaviour 29). Only figures the agent reported are drawn; a part that did
//! not come is said in words, never as a 0. Nothing here is opened or chosen, so it needs no key.

use ferris_idea_ai::claude_session::{limit_state, window_name};
use ferris_idea_core::agent_host::reported::{LimitWindow, ModelUse, Reported};
use ferris_idea_i18n::t;
use gpui::{Context, Div, div, prelude::*, px};

use super::AiChatView;
use crate::agents_view::{CLAUDE_PLAN_AGENT, masked};
use crate::git_log_model::{LocalZone, civil};
use crate::palette::{Palette, Status as Tone};
use crate::semantics::{Annotated, Role, Semantics};
use crate::workbench_view::c;

/// `12,345`, with the separator of the language.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let separator = t!("ai-chat-usage-thousands");
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&separator);
        }
        out.push(d);
    }
    out
}

fn clock(local: i64) -> String {
    let day = local.rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
}

/// `Mon 28 Dec, 14:00` in `zone`.
fn day_and_time(at: u64, zone: &LocalZone) -> String {
    // Agent data: a time no calendar has is cut, not computed with.
    let at = i64::try_from(at).unwrap_or(i64::MAX).min(253_402_300_799);
    let local = at + zone.offset_at(at);
    let days = local.div_euclid(86_400);
    let (_, month, day) = civil(days);
    t!(
        "ai-chat-when",
        weekday = t!("ai-chat-weekday", n = days.rem_euclid(7)),
        day = day.to_string(),
        month = t!(
            "ai-chat-month",
            n = (month as usize).saturating_sub(1).min(11)
        ),
        time = clock(local)
    )
}

fn model_line(turn: u64, m: &ModelUse) -> String {
    let mut parts = vec![t!("ai-chat-usage-turn", turn = turn)];
    if !m.model.is_empty() {
        parts.push(masked(&m.model));
    }
    if let Some(n) = m.input_tokens {
        let n = grouped(n);
        parts.push(match m.cached_tokens.filter(|c| *c > 0) {
            Some(cached) => t!("ai-chat-usage-in-cache", n = n, cached = grouped(cached)),
            None => t!("ai-chat-usage-in", n = n),
        });
    }
    if let Some(n) = m.output_tokens {
        parts.push(if m.input_tokens.is_some() {
            t!("ai-chat-usage-out", n = grouped(n))
        } else {
            t!("ai-chat-usage-out-only", n = grouped(n))
        });
    }
    if m.input_tokens.is_none() && m.output_tokens.is_none() {
        parts.push(t!("ai-chat-usage-no-tokens"));
    }
    parts.push(match m.cost_micros {
        Some(c) => {
            let cost = format!("{:.4}", c as f64 / 1e6);
            let cost = cost.replace('.', &t!("ai-chat-usage-decimal"));
            t!("ai-chat-usage-cost", cost = cost)
        }
        None => t!("ai-chat-usage-no-cost"),
    });
    parts.join(" · ")
}

fn limit_line(l: &LimitWindow, zone: &LocalZone) -> String {
    let limit = match l.window.as_str() {
        "seven_day" => t!("ai-chat-limit-week"),
        "five_hour" => t!("ai-chat-limit-hours"),
        other => {
            // A window this version does not know keeps the agent's own word.
            let name = masked(&window_name(other));
            match name.chars().next() {
                Some(first) => {
                    let rest = &name[first.len_utf8()..];
                    let name = format!("{}{rest}", first.to_uppercase());
                    t!("ai-chat-limit-named", name = name)
                }
                None => t!("ai-chat-limit"),
            }
        }
    };
    let state = match l.status.as_str() {
        "" => t!("ai-chat-limit-unknown"),
        "allowed" => t!("ai-chat-limit-within"),
        "allowed_warning" => t!("ai-chat-limit-close"),
        "rejected" => t!("ai-chat-limit-reached"),
        other => masked(&limit_state(other)),
    };
    let mut parts = vec![t!("ai-chat-limit-is", limit = limit, state = state)];
    if let Some(n) = l.used_percent {
        parts.push(t!("ai-chat-limit-used", n = n.to_string()));
    }
    if let Some(at) = l.resets_at {
        parts.push(t!("ai-chat-limit-resets", when = day_and_time(at, zone)));
    }
    parts.join(" · ")
}

/// The lines for `r`, each with whether it is drawn in the warning style. `plan`: the session
/// runs on the person's plan, so a missing report is said.
fn lines(r: &Reported, name: &str, plan: bool, zone: &LocalZone) -> Vec<(String, bool)> {
    if r.turn == 0 || (!plan && r.models.is_empty() && r.limits.is_empty()) {
        return Vec::new();
    }
    let turn = r.turn;
    let mut out: Vec<(String, bool)> = r
        .models
        .iter()
        .map(|m| (model_line(turn, m), false))
        .collect();
    if r.models.is_empty() {
        out.push((t!("ai-chat-usage-none", turn = turn, name = name), false));
    }
    if r.models
        .iter()
        .any(|m| m.cost_micros.is_some() && m.billed == Some(false))
    {
        out.push((t!("ai-chat-usage-estimate"), false));
    }
    // Limits a later turn did not repeat say when they were true.
    let at = i64::try_from(r.limits_at).unwrap_or(0);
    let as_of = if r.limits_turn == turn {
        String::new()
    } else {
        let time = clock(at + zone.offset_at(at));
        format!(" · {}", t!("ai-chat-usage-as-of", time = time))
    };
    out.extend(r.limits.iter().map(|l| {
        let words = format!("{}{as_of}", limit_line(l, zone));
        (words, l.status != "allowed")
    }));
    if r.limits.is_empty() && plan {
        out.push((t!("ai-chat-usage-no-limits", name = name), false));
    }
    if r.extra_usage {
        out.push((format!("{}{as_of}", t!("ai-chat-usage-extra")), true));
    }
    out
}

impl AiChatView {
    /// The shown session's use and limits, once a turn ended.
    pub(super) fn usage_lines(&self, _: &mut Context<Self>) -> Option<Div> {
        let s = self.sessions_registry.host().snapshot(&self.shown).ok()?;
        let name = masked(&self.shown_entry()?.name);
        let plan = s.agent == CLAUDE_PLAN_AGENT;
        let lines = lines(&s.reported, &name, plan, &LocalZone::system());
        let p = Palette::current();
        (!lines.is_empty()).then(|| {
            div()
                .flex_none()
                .w_full()
                .min_w_0()
                .px_3()
                .py_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .border_t_1()
                .border_color(c(p.separator))
                .text_xs()
                .text_color(c(p.ui_muted))
                .relative()
                .semantics(
                    Semantics::new(Role::List)
                        .name(t!("ai-chat-usage"))
                        .test_id("ai-usage"),
                )
                .children(lines.into_iter().enumerate().map(|(i, (words, warning))| {
                    div()
                        .w_full()
                        .min_w_0()
                        .when(warning, |d| d.text_color(c(p.status_text(Tone::Warning))))
                        .relative()
                        .semantics(
                            Semantics::new(Role::ListItem)
                                .name(words.clone())
                                .test_id(format!("ai-usage-{i}")),
                        )
                        .child(words)
                }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(r: &Reported, plan: bool) -> Vec<String> {
        let lines = lines(r, "Claude Agent", plan, &LocalZone::Fixed(3600));
        lines.into_iter().map(|(w, _)| w).collect()
    }

    /// SPEC-0368 AK-38: the reported figures in words, the reset in local time, the warning style
    /// for every state but "within limits"; limits of an earlier turn say of when they are.
    #[test]
    fn reported_figures_are_said() {
        let mut r = Reported {
            turn: 3,
            models: vec![ModelUse {
                model: "sonnet-5-5".into(),
                input_tokens: Some(12_345),
                cached_tokens: Some(10_000),
                output_tokens: Some(512),
                cost_micros: Some(12_300),
                billed: Some(false),
            }],
            limits: vec![
                LimitWindow {
                    window: "seven_day".into(),
                    status: "allowed_warning".into(),
                    used_percent: Some(73),
                    resets_at: Some(1_766_930_400),
                },
                LimitWindow {
                    window: "five_hour".into(),
                    status: "allowed".into(),
                    ..LimitWindow::default()
                },
            ],
            limits_turn: 3,
            limits_at: 1_766_930_400,
            ..Reported::default()
        };
        assert_eq!(
            lines(&r, "Claude Agent", true, &LocalZone::Fixed(3600)),
            [
                ("Turn 3 · sonnet-5-5 · 12,345 tokens in (10,000 from the cache) · 512 out · about $0.0123 at API prices".to_owned(), false),
                ("An estimate. Your plan is not billed per token.".to_owned(), false),
                ("Weekly limit: close to the limit · 73 % used · resets Sun 28 Dec, 15:00".to_owned(), true),
                ("5-hour limit: within limits".to_owned(), false),
            ]
        );
        r.turn = 4;
        r.extra_usage = true;
        assert_eq!(
            words(&r, true)[3..],
            [
                "5-hour limit: within limits · as of 15:00",
                "Using extra usage · as of 15:00"
            ]
        );
    }

    /// SPEC-0368 AK-38: what was not reported is said and never a 0; nothing before the first
    /// turn ends, and nothing for another agent that reports nothing.
    #[test]
    fn missing_figures_are_said_and_never_zero() {
        let mut r = Reported::default();
        assert!(words(&r, true).is_empty());
        r.turn = 1;
        assert!(words(&r, false).is_empty());
        let nothing = [
            "Turn 1: Claude Agent reported no usage.",
            "Claude Agent has not reported your plan's limits.",
        ];
        assert_eq!(words(&r, true), nothing);
        r.models = vec![ModelUse {
            cost_micros: Some(10_000),
            billed: Some(true),
            ..ModelUse::default()
        }];
        assert_eq!(
            words(&r, true)[0],
            "Turn 1 · tokens not reported · about $0.0100 at API prices"
        );
        assert_eq!(words(&r, true).len(), 2, "billed: no word of the plan");
        r.models[0] = ModelUse {
            output_tokens: Some(7),
            ..ModelUse::default()
        };
        assert_eq!(
            words(&r, true)[0],
            "Turn 1 · 7 tokens out · cost not reported"
        );
        // An agent's absurd time and a name that is no ASCII are drawn, not a crash.
        r.limits = vec![LimitWindow {
            window: "été".into(),
            resets_at: Some(u64::MAX),
            ..LimitWindow::default()
        }];
        assert!(words(&r, true)[1].contains("limit: state not reported · resets"));
    }
}
