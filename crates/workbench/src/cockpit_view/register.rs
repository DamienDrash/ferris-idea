//! The agent register in the Cockpit window (`SPEC-0374` v2 behaviours 10–12): a table of the
//! agents with what was measured of each, "no data" where nothing was recorded, the selected
//! row's reasons and models, and the records the figures come from. The workbench computes the
//! register in the background (`workbench_cockpit.rs`).

use ferris_idea_i18n::t;
use gpui::{Context, div, prelude::*, px};
use serde_json::Value;

use super::{CockpitEvent, CockpitToolView};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// What a cell shows without a recorded value (behaviour 10).
pub const NO_DATA: &str = "no data"; // not-shown: the English of b2-cockpit-no-data, for tests

fn no_data() -> String {
    t!("b2-cockpit-no-data")
}

/// The columns' headings, in the order of [`row_cells`].
pub fn register_headings() -> [String; 8] {
    [
        t!("b2-cockpit-r-agent"),
        t!("b2-cockpit-r-sessions"),
        t!("b2-cockpit-r-median"),
        t!("b2-cockpit-r-p90"),
        t!("b2-cockpit-r-errors"),
        t!("b2-cockpit-r-tools"),
        t!("b2-cockpit-r-success"),
        t!("b2-cockpit-r-cost"),
    ]
}

/// The register as the window shows it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AgentRegister {
    /// The answer of `ferris_idea_vcs::agent_register::register`; `None` while it is computed.
    pub answer: Option<Value>,
    /// The selected row.
    pub selected: Option<usize>,
}

/// A count or `no data`.
fn count(v: &Value) -> String {
    v.as_u64().map_or_else(no_data, |n| n.to_string())
}

/// Milliseconds as seconds with one place, or `no data`.
fn millis(v: &Value) -> String {
    v.as_u64()
        .map_or_else(no_data, |ms| format!("{:.1} s", ms as f64 / 1000.0))
}

/// The cost per currency, each `CUR amount` with two places, never summed across currencies.
fn cost(v: &Value) -> String {
    let Some(by) = v["by_currency"].as_object().filter(|b| !b.is_empty()) else {
        return no_data();
    };
    by.iter()
        .map(|(cur, parts)| {
            let micros: u64 = ["priced_micros", "estimated_micros", "not_billed_micros"]
                .iter()
                .filter_map(|k| parts[*k].as_u64())
                .sum();
            format!("{cur} {:.2}", micros as f64 / 1_000_000.0)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The cells of one agent's row (behaviour 10).
pub fn row_cells(agent: &Value) -> Vec<String> {
    let rt = &agent["runtime"];
    let success = &agent["success"];
    let decided = ["kept", "rejected", "undone"]
        .iter()
        .filter_map(|k| success[*k].as_u64())
        .sum::<u64>();
    vec![
        agent["agent"].as_str().unwrap_or_default().to_owned(),
        count(&rt["sessions"]),
        millis(&rt["median_turn_ms"]),
        millis(&rt["p90_turn_ms"]),
        count(&rt["turn_errors"]),
        count(&rt["tool_calls"]),
        success["rate"].as_f64().map_or_else(no_data, |r| {
            t!(
                "b2-cockpit-of-decided",
                rate = format!("{r:.2}"),
                decided = decided.to_string()
            )
        }),
        cost(&agent["cost"]),
    ]
}

/// The selected row's detail: each empty value's reason, then each model (behaviour 11).
pub fn row_detail(agent: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    for (what, v, key) in [
        (t!("b2-cockpit-d-runtime"), &agent["runtime"], "reason"),
        (t!("b2-cockpit-d-turns"), &agent["runtime"], "turn_reason"),
        (t!("b2-cockpit-r-success"), &agent["success"], "reason"),
        (t!("b2-cockpit-r-cost"), &agent["cost"], "reason"),
    ] {
        if let Some(why) = v[key].as_str() {
            lines.push(format!(
                "{what}: {why} ({})",
                v["source"].as_str().unwrap_or_default()
            ));
        }
    }
    if let Some(models) = agent["models"].as_object() {
        for (model, m) in models {
            let rate = m["success"]["rate"]
                .as_f64()
                .map_or_else(no_data, |r| format!("{r:.2} %"));
            lines.push(t!(
                "b2-cockpit-model-line",
                model = model.as_str(),
                rate = rate,
                cost = cost(&m["cost"])
            ));
        }
    }
    lines
}

/// The sources' lines: kind, path and newest record, or why there is none (behaviour 12).
pub fn source_lines(answer: &Value) -> Vec<String> {
    answer["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let kind = s["kind"].as_str().unwrap_or_default();
            let path = s["path"].as_str().unwrap_or("—");
            match (s["newest"].as_u64(), s["reason"].as_str()) {
                (Some(t), _) => t!(
                    "b2-cockpit-source-newest",
                    kind = kind,
                    path = path,
                    day = day(t)
                ),
                (None, Some(why)) => format!("{kind}: {path} ({why})"),
                (None, None) => format!("{kind}: {path}"),
            }
        })
        .collect()
}

/// Seconds since the epoch as the UTC day `YYYY-MM-DD`.
fn day(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    // Civil from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

impl CockpitToolView {
    /// The agent register, while it is shown instead of the tiles.
    pub fn register(&self) -> Option<&AgentRegister> {
        self.register.as_ref()
    }

    /// Shows the agent register instead of the tiles, or the tiles again (behaviour 10).
    pub fn show_register(&mut self, on: bool, cx: &mut Context<Self>) {
        self.register = on.then(AgentRegister::default);
        if on {
            self.portfolio = None;
            cx.emit(CockpitEvent::Register);
        }
        cx.notify();
    }

    /// The computed register.
    pub fn set_register(&mut self, answer: Value, cx: &mut Context<Self>) {
        if let Some(r) = self.register.as_mut() {
            r.answer = Some(answer);
            cx.notify();
        }
    }

    /// Selects the row at `index`.
    pub fn select_register_row(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.register.as_mut() {
            r.selected = Some(index);
            cx.notify();
        }
    }

    /// The table, the selected row's detail and the sources.
    pub(super) fn register_table(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let reg = self.register.clone().unwrap_or_default();
        let width = px(110.);
        let heading = div().flex().flex_none().text_color(c(p.ui_dim)).children(
            register_headings()
                .into_iter()
                .map(move |h| div().w(width).flex_none().child(h)),
        );
        let agents: Vec<Value> = reg
            .answer
            .as_ref()
            .and_then(|a| a["agents"].as_array().cloned())
            .unwrap_or_default();
        let rows: Vec<_> = agents
            .iter()
            .enumerate()
            .map(|(i, agent)| {
                let cells = row_cells(agent);
                let on = reg.selected == Some(i);
                let label = register_headings()
                    .iter()
                    .zip(&cells)
                    .map(|(h, v)| format!("{h}: {v}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                div()
                    .id(gpui::SharedString::from(format!(
                        "cockpit-register-row-{i}"
                    )))
                    .flex()
                    .flex_none()
                    .rounded(px(4.))
                    .when(on, |d| d.bg(c(p.tree_selection)))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .children(cells.into_iter().map(move |v| {
                        div()
                            .w(width)
                            .flex_none()
                            .when(v == no_data(), |d| d.text_color(c(p.ui_dim)))
                            .child(v)
                    }))
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(label)
                            .test_id(format!("cockpit-register-row-{i}"))
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.select_register_row(i, cx);
                    }))
            })
            .collect();
        let detail = reg
            .selected
            .and_then(|i| agents.get(i))
            .map(row_detail)
            .unwrap_or_default();
        let sources = reg.answer.as_ref().map(source_lines).unwrap_or_default();
        let computing = reg.answer.is_none();
        div()
            .id("cockpit-register")
            .flex_1()
            .min_h_0()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_scroll()
            .when(computing, |d| {
                d.child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(t!("b2-cockpit-computing-cell")),
                )
            })
            .when(!computing && agents.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(t!("b2-cockpit-no-record")),
                )
            })
            .child(heading)
            .children(rows)
            .when(!detail.is_empty(), |d| {
                d.child(
                    div()
                        .id("cockpit-register-detail")
                        .pt_2()
                        .flex()
                        .flex_col()
                        .text_color(c(p.ui_dim))
                        .children(detail.into_iter().map(|l| div().child(l))),
                )
            })
            .child(
                div()
                    .id("cockpit-register-sources")
                    .pt_2()
                    .flex()
                    .flex_col()
                    .text_color(c(p.ui_dim))
                    .child(t!("b2-cockpit-measured-from"))
                    .children(sources.into_iter().map(|l| div().child(l))),
            )
            .semantics(
                Semantics::new(Role::List)
                    .name(t!("b2-cockpit-register"))
                    .test_id("cockpit-register"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// SPEC-0374 v2 AK-4 (model): cells, reasons, models and sources.
    #[test]
    fn rows_say_no_data_and_name_their_sources() {
        let agent = json!({
            "agent": "claude",
            "runtime": {"sessions": 2, "turns": 3, "median_turn_ms": 300, "p90_turn_ms": 500,
                "turn_errors": 1, "tool_calls": 4, "source": "session history"},
            "success": {"kept": 1, "rejected": 1, "undone": 1, "open": 0, "rate": 33.33,
                "source": "change sets"},
            "cost": {"by_currency": {"EUR": {"priced_micros": 700_000}, "USD":
                {"priced_micros": 2_000_000, "estimated_micros": 500_000}}, "source": "session history"},
            "models": {"opus": {"success": {"rate": 50.0}, "cost": {"by_currency":
                {"USD": {"priced_micros": 2_000_000}}}}},
        });
        assert_eq!(
            row_cells(&agent),
            [
                "claude",
                "2",
                "0.3 s",
                "0.5 s",
                "1",
                "4",
                "33.33 % of 3",
                "EUR 0.70, USD 2.50"
            ]
        );
        assert_eq!(
            row_detail(&agent),
            ["Model opus: success 50.00 %, cost USD 2.00"]
        );
        let bare = json!({
            "agent": "codex",
            "runtime": {"sessions": 1, "tool_calls": 0, "median_turn_ms": null,
                "p90_turn_ms": null, "turn_errors": null, "turn_reason": "no turn recorded",
                "source": "session history"},
            "success": {"rate": null, "reason": "no change set was decided in the period",
                "source": "change sets"},
            "cost": {"value": null, "reason": "no cost recorded", "source": "session history"},
            "models": {},
        });
        assert_eq!(
            row_cells(&bare),
            [
                "codex", "1", NO_DATA, NO_DATA, NO_DATA, "0", NO_DATA, NO_DATA
            ]
        );
        assert_eq!(
            row_detail(&bare),
            [
                "Turns: no turn recorded (session history)",
                "Success: no change set was decided in the period (change sets)",
                "Cost: no cost recorded (session history)",
            ]
        );
        let answer = json!({"sources": [
            {"kind": "session history", "path": "/h", "newest": 1_795_000_000},
            {"kind": "change sets", "path": "/p/.ferris-idea/change-sets", "newest": null,
                "reason": "not recorded"},
        ]});
        assert_eq!(
            source_lines(&answer),
            [
                "session history: /h (newest 2026-11-18)",
                "change sets: /p/.ferris-idea/change-sets (not recorded)",
            ]
        );
    }
}
