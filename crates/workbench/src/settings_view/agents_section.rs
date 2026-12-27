//! Settings › Tools › AI Assistant › Agents (`SPEC-0138` v9 behaviour 1): one line per agent with
//! its state and next step — the Claude Agent with Connect… from the Claude block's state
//! (`SPEC-0368` v2.5 behaviour 3), each agent of the agent host's configuration — then Find Agents
//! on This Computer… and Edit Agent Configuration, which open what the + menu opens
//! (`SPEC-0363` behaviour 3).

use ferris_idea_ai::setup::{LineState, NextStep};
use ferris_idea_core::agent_host::{self as host, LoadedHostConfig};
use gpui::{AnyElement, Context, div, prelude::*, px};

use super::{SettingsEvent, SettingsView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

impl SettingsView {
    /// The agent host's configuration beside the settings file, read once per opening of the
    /// page (the + menu reads it again when it opens).
    fn agents_config(&mut self, cx: &gpui::App) -> &LoadedHostConfig {
        if self.agents_config.is_none() {
            let file = crate::appearance::ide_settings_file(cx)
                .and_then(|f| f.parent().map(|d| d.join(host::HOST_FILE)));
            self.agents_config = Some(match (file, self.root.as_deref()) {
                (Some(f), Some(root)) => host::load_host_config(&f, root),
                (Some(f), None) => LoadedHostConfig {
                    file: f,
                    ..LoadedHostConfig::default()
                },
                (None, _) => LoadedHostConfig {
                    problem: Some("no settings folder is known, so no agent is configured".into()),
                    ..LoadedHostConfig::default()
                },
            });
        }
        self.agents_config.as_ref().expect("read above")
    }

    /// The budget across agents as the host keeps it, in lines (`SPEC-0348` v9.8 behaviour 67):
    /// the total's cap and sum, each conductor's cap and sum, and the latest refusal; read once
    /// per opening of the page, after the configuration, whose `[budget]` the host takes. Read
    /// only: nothing here changes `agent-host.toml`.
    fn agents_budget(&mut self) -> Vec<(String, String, String)> {
        if self.agents_budget.is_none() {
            // SPEC-0367 v2 behaviour 13: the grant file lies beside the agent host's file.
            let grant = self
                .agents_config
                .as_ref()
                .map(|c| c.file.with_file_name(ferris_idea_core::GRANT_FILE))
                .filter(|g| g.parent().is_some_and(|d| !d.as_os_str().is_empty()));
            let zone = jiff::tz::TimeZone::system();
            self.agents_budget = Some(match self.root.as_deref() {
                Some(root) => {
                    let mut lines = limit_lines(grant.as_deref(), root, &zone);
                    lines.extend(budget_lines(root, &zone));
                    lines
                }
                None => Vec::new(),
            });
        }
        self.agents_budget.clone().unwrap_or_default()
    }

    /// The section's rows.
    pub(super) fn agents_section(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let off = !self.ide.ai.enabled;
        let plan = self.ide.ai.claude_plan_mode;
        let config = self.agents_config(cx);
        let configured: Vec<(String, String, String)> = config
            .config
            .agent
            .iter()
            .map(|a| {
                let name = a.name.clone().unwrap_or_else(|| a.id.clone());
                let name = if crate::agents_view::is_claude_acp(&a.command) {
                    format!("{name} — {}", crate::agents_view::claude_acp_label(plan))
                } else {
                    name
                };
                // Its record and limits in words (`SPEC-0348` v9.3 behaviour 59).
                (a.id.clone(), name, crate::agents_view::record_words(a))
            })
            .collect();
        let problem = config.problem.clone();
        let file = config.file.clone();
        let budget = self.agents_budget();
        let state = self.claude_state(cx);
        let line = |id: String, name: String, text: String, warn: bool| {
            div()
                .id(gpui::ElementId::Name(id.clone().into()))
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .relative()
                .semantics(
                    Semantics::new(Role::ListItem)
                        .name(name.clone())
                        .value(text.clone())
                        .test_id(id),
                )
                .child(
                    div()
                        .w(px(132.))
                        .flex_none()
                        .text_color(c(p.ui_muted))
                        .child(name),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c(if warn { p.ui_text } else { p.ui_muted }))
                        .child(text),
                )
        };
        let button = |id: &'static str, label: String| {
            crate::metrics::button(id, label.clone(), false)
                .flex_none()
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
        };
        let mut rows = div().flex().flex_col().gap_1();
        // The Claude Agent, once Claude Code was checked (behaviour 5: listed whenever found).
        if let Some(agent) = &state.agent {
            let text = if off {
                "AI features are off.".to_owned()
            } else {
                agent.text.clone()
            };
            let mut row = line(
                "settings-ai-agents-claude".into(),
                "Claude Agent".into(),
                text,
                agent.state == LineState::Needs,
            );
            if matches!(state.next, Some(NextStep::Connect | NextStep::ReplaceToken)) {
                let label = state.next.map(|n| n.label()).unwrap_or_default();
                row = row.child(
                    button("settings-ai-agents-claude-connect", label.to_owned()).on_click(
                        cx.listener(|_, _: &gpui::ClickEvent, _, cx| {
                            cx.emit(SettingsEvent::ConnectClaudeAgent)
                        }),
                    ),
                );
            }
            rows = rows.child(row);
        }
        for (id, name, words) in configured {
            let text = if off {
                "AI features are off.".to_owned()
            } else {
                words
            };
            rows = rows.child(line(
                format!("settings-ai-agents-agent-{id}"),
                name,
                text,
                false,
            ));
        }
        for (id, name, text) in budget {
            let text = crate::agents_view::masked(&text);
            rows = rows.child(line(id, crate::agents_view::masked(&name), text, false));
        }
        if let Some(problem) = problem {
            rows = rows.child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(problem.clone())
                            .test_id("settings-ai-agents-problem"),
                    )
                    .child(problem),
            );
        }
        // Without a project (the Welcome screen) there is no AI Chat window and no editor.
        if self.root.is_none() {
            return rows.into_any_element();
        }
        let mut actions = div().flex().items_center().gap_2().px_2().child(
            button(
                "settings-ai-agents-find",
                "Find Agents on This Computer…".into(),
            )
            .on_click(
                cx.listener(|_, _: &gpui::ClickEvent, _, cx| cx.emit(SettingsEvent::FindAgents)),
            ),
        );
        if !file.as_os_str().is_empty() {
            actions = actions.child(
                button(
                    "settings-ai-agents-edit-config",
                    "Edit Agent Configuration".into(),
                )
                .on_click(cx.listener(move |_, _: &gpui::ClickEvent, _, cx| {
                    cx.emit(SettingsEvent::EditAgentConfiguration(file.clone()))
                })),
            );
        }
        rows.child(actions).into_any_element()
    }
}

/// Spent of a cap in words: `$0.0045 of $0.01 spent`, or `$0.0045 spent, no cap`.
fn spent_of(spent: u64, cap: Option<u64>) -> String {
    let dollars = crate::agents_view::agents_text::dollars;
    match cap {
        Some(cap) => format!("{} of {} spent", dollars(spent), dollars(cap)),
        None => format!("{} spent, no cap", dollars(spent)),
    }
}

/// What the total does not contain (`SPEC-0348` v10.7 behaviour 69): turns without a price, and
/// that they hold the budget. Empty when every turn had one.
fn unpriced_words(turns: u64, holds: bool) -> String {
    let n = match turns {
        0 => return String::new(),
        1 => "1 turn".to_owned(),
        n => format!("{n} turns"),
    };
    let held = if holds {
        "; the budget counts as used up until the configuration is read once without a budget"
    } else {
        ""
    };
    format!(", plus {n} whose price was not reported{held}")
}

/// The lines of the budget across agents of the host of `root` (`SPEC-0348` v9.8 behaviour 67):
/// test id, name and text. Nothing when no budget is set, nothing was spent and nothing refused.
pub(crate) fn budget_lines(
    root: &std::path::Path,
    zone: &jiff::tz::TimeZone,
) -> Vec<(String, String, String)> {
    let view = host::shared(root).budget_view();
    let micros = |v: &serde_json::Value| v.as_u64();
    let total = micros(&view["total_micros"]);
    let each = micros(&view["per_conductor_micros"]);
    let spent = micros(&view["spent_micros"]).unwrap_or(0);
    let conductors = view["conductors"].as_object().cloned().unwrap_or_default();
    let refusal = host::budget_refusal::latest_refusal(root);
    let unpriced = micros(&view["unpriced_turns"]).unwrap_or(0);
    let holds = micros(&view["unjudged_turns"]).is_some();
    let used = spent > 0 || unpriced > 0 || !conductors.is_empty();
    if total.is_none() && each.is_none() && !used && refusal.is_none() {
        return Vec::new();
    }
    let mut lines = vec![(
        "settings-ai-agents-budget-total".to_owned(),
        "All agents".to_owned(),
        spent_of(spent, total) + &unpriced_words(unpriced, holds),
    )];
    for (caller, v) in &conductors {
        lines.push((
            format!("settings-ai-agents-budget-conductor-{caller}"),
            caller.clone(),
            spent_of(micros(&v["spent_micros"]).unwrap_or(0), each),
        ));
    }
    if conductors.is_empty()
        && let Some(cap) = each
    {
        lines.push((
            "settings-ai-agents-budget-conductors".to_owned(),
            "Each conductor".to_owned(),
            format!(
                "{} each; no conductor started an agent yet",
                crate::agents_view::agents_text::dollars(cap)
            ),
        ));
    }
    if let Some(r) = refusal {
        let when = crate::history_model::stamp(r.time.saturating_mul(1000), zone);
        lines.push((
            "settings-ai-agents-budget-refusal".to_owned(),
            "Last refusal".to_owned(),
            format!("{when}, {} of {}: {}", r.refused, r.agent, r.reason),
        ));
    }
    lines
}

/// The lines of the limits beyond the money budget (`SPEC-0367` v2 behaviour 13): the emergency
/// stop, the rate limit per MCP client, the session budgets, each delegate's share and the newest
/// sessions' use. Read only.
pub(crate) fn limit_lines(
    grant_file: Option<&std::path::Path>,
    root: &std::path::Path,
    zone: &jiff::tz::TimeZone,
) -> Vec<(String, String, String)> {
    let view = ferris_idea_core::agent_limits::overview(grant_file, root, &[]);
    let stop = &view["emergency_stop"];
    let stop_text = match (stop["holds"].as_bool(), stop["since"].as_str()) {
        (Some(true), Some(since)) => {
            let when = since
                .parse::<jiff::Timestamp>()
                .map(|t| crate::history_model::stamp(t.as_millisecond().max(0) as u64, zone))
                .unwrap_or_else(|_| since.to_owned());
            format!("Holds since {when}; Tools › Resume Agents lifts it")
        }
        (Some(true), None) => stop["reason"].as_str().unwrap_or("Holds").to_owned(),
        _ => "Not set".to_owned(),
    };
    let mut lines = vec![
        (
            "settings-ai-agents-stop".to_owned(),
            "Emergency stop".to_owned(),
            stop_text,
        ),
        (
            "settings-ai-agents-rate".to_owned(),
            "Rate limit".to_owned(),
            format!(
                "{} changes per minute for each MCP client",
                view["rate_limit"]["changes_per_minute"]
            ),
        ),
    ];
    let budget = &view["budget"];
    let caps: Vec<String> = [
        ("session_calls", "tool calls"),
        ("session_files", "files"),
        ("session_seconds", "s running time"),
    ]
    .iter()
    .filter_map(|(k, what)| budget[*k].as_u64().map(|n| format!("{n} {what}")))
    .collect();
    if !caps.is_empty() {
        lines.push((
            "settings-ai-agents-session-caps".to_owned(),
            "Each session".to_owned(),
            caps.join(", "),
        ));
    }
    if let Some(shares) = budget["shares"].as_object() {
        let dollars = crate::agents_view::agents_text::dollars;
        for (id, h) in shares {
            lines.push((
                format!("settings-ai-agents-share-{id}"),
                id.clone(),
                format!(
                    "{} of a {} share of `{}` spent",
                    dollars(h["spent_micros"].as_u64().unwrap_or(0)),
                    dollars(h["share_micros"].as_u64().unwrap_or(0)),
                    h["caller"].as_str().unwrap_or("")
                ),
            ));
        }
    }
    if let Some(sessions) = budget["sessions"].as_array() {
        for u in sessions.iter().rev().take(5) {
            let key = u["session"].as_str().unwrap_or("");
            lines.push((
                format!("settings-ai-agents-session-{key}"),
                key.to_owned(),
                format!(
                    "{} tool calls, {} files, {} s",
                    u["calls"], u["files"], u["seconds"]
                ),
            ));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0348 AK-36: the total says what it does not contain, and what that means.
    #[test]
    fn the_total_says_how_many_turns_had_no_price() {
        assert_eq!(unpriced_words(0, false), "");
        assert_eq!(
            spent_of(4_500, None) + &unpriced_words(1, false),
            "$0.0045 spent, no cap, plus 1 turn whose price was not reported"
        );
        assert_eq!(
            spent_of(4_500, Some(10_000)) + &unpriced_words(2, true),
            "$0.0045 of $0.01 spent, plus 2 turns whose price was not reported; the budget counts \
             as used up until the configuration is read once without a budget"
        );
    }
}
