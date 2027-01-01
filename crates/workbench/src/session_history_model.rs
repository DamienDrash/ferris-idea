//! What the Session History tool window shows (`SPEC-0344` v2 behaviours 17–21): the sessions of
//! the project from [`ferris_idea_core::session_history`], the selected session's summary with its
//! cost and check gates, and its timeline as rows of two text lines. Every text the window shows
//! passes the secret masker once more (behaviour 20). The view is
//! [`crate::session_history_view`].

use ferris_idea_i18n::t;
use std::path::Path;

use ferris_idea_core::session_history::{
    self as history, Event, Outcome, ReadLine, SessionList, SessionPage, SessionSummary,
};

/// The most sessions behaviour 10 keeps: the window lists them all.
pub const MAX_SESSIONS: usize = 100;
/// The most lines behaviour 11 keeps: the window reads a session whole.
pub const MAX_LINES: usize = 5000;
/// The cut of an argument's text in a row (behaviour 19).
pub const ARGUMENTS_SHOWN: usize = 200;

/// `text` with the secret patterns masked (behaviour 20).
pub fn mask(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

/// The project's sessions newest first (behaviour 17); blocking.
pub fn list(dir: &Path, root: &Path) -> SessionList {
    history::list_sessions(dir, root, 0, MAX_SESSIONS)
}

/// Session `id` whole (behaviour 18); blocking.
pub fn read(dir: &Path, root: &Path, id: &str) -> Result<SessionPage, String> {
    history::read_session(dir, root, id, 0, MAX_LINES, &[])
}

/// The session kept if it is still listed, else the newest (behaviour 18).
pub fn selection(list: &SessionList, kept: Option<&str>) -> Option<String> {
    kept.and_then(|k| list.sessions.iter().find(|s| s.id == k))
        .or_else(|| list.sessions.first())
        .map(|s| s.id.clone())
}

/// A duration in words: `850 ms`, `1.2 s`, `3 min 4 s`.
pub fn duration(ms: u64) -> String {
    match ms {
        // not-shown: unit symbols, the same in every language
        0..1000 => format!("{ms} ms"),
        1000..60_000 => format!("{:.1} s", ms as f64 / 1000.),
        // not-shown: unit symbols, the same in every language
        _ => format!("{} min {} s", ms / 60_000, ms % 60_000 / 1000),
    }
}

/// The calls of a session in words: "12 calls · 1 error · 2 refused".
pub fn calls_text(s: &SessionSummary) -> String {
    let mut parts = vec![t!("b2-history-calls", n = s.tool_calls)];
    if s.errors > 0 {
        parts.push(t!("b2-history-errors", n = s.errors));
    }
    if s.refused > 0 {
        parts.push(t!("b2-history-refused", n = s.refused));
    }
    parts.join(" · ")
}

/// A label of [`summary`] in the window's language.
pub fn label_words(label: &str) -> String {
    match label {
        "Client" => t!("b2-history-client"),     // not-shown: the key
        "Started" => t!("b2-history-started"),   // not-shown: the key
        "Calls" => t!("b2-history-calls-label"), // not-shown: the key
        "Check gates" => t!("b2-history-gates"), // not-shown: the key
        "Cost" => t!("b2-history-cost"),         // not-shown: the key
        _ => t!("b2-history-unreadable"),
    }
}

/// The second line of a session's row (behaviour 17).
pub fn row_text(s: &SessionSummary) -> String {
    let mut t = format!("{} · {}", calls_text(s), duration(s.duration_ms));
    if s.truncated {
        t.push_str(" · ");
        t.push_str(&t!("b2-history-truncated"));
    }
    t
}

/// What a cost without a price says (SPEC-0344 behaviour 7 v2: no price was in force).
pub const NO_PRICE: &str = "no price"; // not-shown: the English of b2-history-no-price

/// A price in micro-units as `0.0400 USD`, without a currency `0.0400`, `None` as "no price".
pub fn price_text(micros: Option<u64>, currency: Option<&str>) -> String {
    match micros {
        None => t!("b2-history-no-price"),
        Some(m) => format!("{:.4} {}", m as f64 / 1e6, currency.unwrap_or_default())
            .trim_end()
            .to_owned(),
    }
}

/// The summary of the selected session (behaviour 18), as label and value lines.
pub fn summary(page: &SessionPage, zone: &jiff::tz::TimeZone) -> Vec<(&'static str, String)> {
    let s = &page.session;
    let (mut tokens_in, mut tokens_out, mut unpriced) = (0u64, 0u64, 0usize);
    // Summed micro-units per currency ("" when a line gave none), in the order first seen.
    let mut prices: Vec<(String, u64)> = Vec::new();
    let mut models: Vec<String> = Vec::new();
    let (mut passed, mut failed) = (0u64, Vec::<String>::new());
    for l in &page.lines {
        match &l.line.event {
            Event::Cost {
                model,
                input_tokens,
                output_tokens,
                cost_micros,
                currency,
                estimate,
                billed,
            } => {
                tokens_in += input_tokens;
                tokens_out += output_tokens;
                match cost_micros {
                    Some(m) => {
                        let mut c = currency.clone().unwrap_or_default();
                        // An agent's own estimate is summed apart from prices (SPEC-0344 v5).
                        if *estimate {
                            c.push(' ');
                            c.push_str(&match billed {
                                Some(false) => t!("b2-history-estimate-unbilled"),
                                _ => t!("b2-history-estimate"),
                            });
                        }
                        match prices.iter_mut().find(|(k, _)| *k == c) {
                            Some((_, sum)) => *sum += m,
                            None => prices.push((c, *m)),
                        }
                    }
                    None => unpriced += 1,
                }
                if !models.contains(model) {
                    models.push(model.clone());
                }
            }
            Event::CheckGate { passed: true, .. } => passed += 1,
            Event::CheckGate { gate, .. } => failed.push(gate.clone()),
            _ => {}
        }
    }
    let gates = match (passed, failed.len()) {
        (0, 0) => t!("b2-history-no-gates"),
        (p, 0) => t!("b2-history-passed", n = p),
        (p, _) => t!(
            "b2-history-passed-failed",
            passed = p,
            failed = failed.len(),
            names = failed.join(", ")
        ),
    };
    // Turns whose agent reported no use: said apart, never as a number (SPEC-0344 v6).
    let unknown = s.cost_unknown;
    let cost = if models.is_empty() && unknown > 0 {
        t!("b2-history-cost-unknown-turns", n = unknown)
    } else if models.is_empty() {
        t!("b2-history-no-cost")
    } else {
        let mut price = prices
            .iter()
            .map(|(c, m)| price_text(Some(*m), Some(c)))
            .collect::<Vec<_>>()
            .join(" + ");
        if price.is_empty() {
            price = t!("b2-history-no-price");
        } else if unpriced > 0 {
            price.push_str(" · ");
            price.push_str(&t!("b2-history-partly"));
        }
        if unknown > 0 {
            price.push_str(" · ");
            price.push_str(&t!("b2-history-unknown-for", n = unknown));
        }
        t!(
            "b2-history-totals",
            input = tokens_in,
            out = tokens_out,
            price = price,
            models = models.join(", ")
        )
    };
    let mut lines = vec![
        ("Client", s.client.clone()), // not-shown: a key, worded by label_words
        (
            "Started", // not-shown: a key
            format!(
                "{} · {}",
                crate::history_model::stamp(s.started, zone),
                duration(s.ended.saturating_sub(s.started))
            ),
        ),
        ("Calls", calls_text(s)), // not-shown: a key
        ("Check gates", gates),   // not-shown: a key
        ("Cost", cost),           // not-shown: a key
    ];
    if s.unreadable > 0 {
        // not-shown: a key
        lines.push(("Unreadable", t!("b2-history-lines", n = s.unreadable)));
    }
    lines.into_iter().map(|(l, v)| (l, mask(&v))).collect()
}

/// One row of the timeline (behaviour 19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRow {
    /// The line's `seq`.
    pub seq: u64,
    /// Milliseconds from the session's start.
    pub offset_ms: u64,
    /// The first line: offset, kind and what happened.
    pub title: String,
    /// The second line: arguments, error or fields.
    pub detail: String,
    /// A failed or refused call, or a failed gate.
    pub failed: bool,
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut t: String = text.chars().take(max).collect();
    t.push('…');
    t
}

/// The timeline of `lines` (behaviour 19).
pub fn timeline(lines: &[ReadLine]) -> Vec<TimelineRow> {
    lines
        .iter()
        .map(|l| {
            let (what, detail, failed) = match &l.line.event {
                Event::Start { version, client } => (
                    t!("b2-history-start", client = client.as_str()),
                    t!("b2-history-format", version = version.to_string()),
                    false,
                ),
                // A hosted agent's turn (`SPEC-0344` v4 behaviour 26).
                Event::Turn {
                    turn,
                    prompt_chars,
                    duration_ms,
                    stop_reason,
                    cost_unknown,
                } => (
                    t!(
                        "b2-history-turn",
                        turn = turn.to_string(),
                        reason = stop_reason.as_str(),
                        duration = duration(*duration_ms)
                    ),
                    // No number is made up for a turn whose agent reported no use (v6).
                    {
                        let chars = t!("b2-history-prompt-chars", n = *prompt_chars);
                        if *cost_unknown {
                            format!("{chars} · {}", t!("b2-history-cost-unknown"))
                        } else {
                            chars
                        }
                    },
                    stop_reason == "error",
                ),
                Event::ToolCall(c) => {
                    let outcome = match c.outcome {
                        Outcome::Ok => t!("b2-history-ok"),
                        Outcome::Error => t!("b2-history-error"),
                        Outcome::Refused => t!("b2-history-was-refused"),
                        Outcome::Cancelled => t!("b2-history-cancelled"),
                    };
                    let what = t!(
                        "b2-history-tool-line",
                        tool = c.tool.as_str(),
                        outcome = outcome,
                        duration = duration(c.duration_ms),
                        bytes = c.result_bytes
                    );
                    let detail = c.error.clone().unwrap_or_else(|| c.arguments.to_string());
                    let failed = matches!(c.outcome, Outcome::Error | Outcome::Refused);
                    (what, detail, failed)
                }
                Event::Context {
                    target,
                    pieces,
                    chars,
                } => (
                    t!("b2-history-context", target = target.as_str()),
                    t!("b2-history-pieces", pieces = *pieces, chars = *chars),
                    false,
                ),
                Event::ChangeSet { id, files, state } => (
                    t!(
                        "b2-history-change-set",
                        id = id.to_string(),
                        state = state.to_string()
                    ),
                    files.join(", "),
                    false,
                ),
                Event::CheckGate {
                    gate,
                    passed,
                    findings,
                } => (
                    t!(
                        "b2-history-gate",
                        gate = gate.as_str(),
                        result = if *passed {
                            t!("b2-history-gate-passed")
                        } else {
                            t!("b2-history-gate-failed")
                        }
                    ),
                    t!("b2-history-findings", n = *findings),
                    !passed,
                ),
                Event::Cost {
                    model,
                    input_tokens,
                    output_tokens,
                    cost_micros,
                    currency,
                    estimate,
                    billed,
                } => (
                    t!("b2-history-cost-line", model = model.as_str()),
                    {
                        let price = price_text(*cost_micros, currency.as_deref());
                        let tokens = t!(
                            "b2-history-tokens",
                            input = *input_tokens,
                            out = *output_tokens,
                            price = price
                        );
                        match (estimate, billed) {
                            (false, _) => tokens,
                            (true, Some(false)) => {
                                format!("{tokens} {}", t!("b2-history-estimate-unbilled"))
                            }
                            (true, _) => format!("{tokens} {}", t!("b2-history-estimate")),
                        }
                    },
                    false,
                ),
                Event::Truncated { reason } => (
                    t!("b2-history-truncated"),
                    t!("b2-history-limit", reason = reason.to_string()),
                    false,
                ),
            };
            TimelineRow {
                seq: l.line.seq,
                offset_ms: l.offset_ms,
                title: mask(&format!("+{} · {what}", duration(l.offset_ms))),
                detail: mask(&cut(&detail, ARGUMENTS_SHOWN)),
                failed,
            }
        })
        .collect()
}

/// The speeds of a replay, in turn (behaviour 22).
pub const SPEEDS: [u32; 4] = [1, 2, 4, 10];
/// The longest wait between two lines of a replay, whatever the session's pause (behaviour 22).
pub const MAX_WAIT_MS: u64 = 5000;

/// A replay of a timeline by `offset_ms` (behaviour 22): the lines up to `cursor` are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Replay {
    /// The index of the current line.
    pub cursor: usize,
    /// Whether it plays.
    pub playing: bool,
    /// The speed factor, one of [`SPEEDS`].
    pub speed: u32,
}

impl Replay {
    /// A replay at the first line, playing at `speed`.
    pub fn start(speed: u32) -> Self {
        Self {
            cursor: 0,
            playing: true,
            speed,
        }
    }

    /// How long to wait before the next line of `rows` shows; `None` at the last line.
    pub fn wait(&self, rows: &[TimelineRow]) -> Option<std::time::Duration> {
        let (now, next) = (rows.get(self.cursor)?, rows.get(self.cursor + 1)?);
        let gap = next.offset_ms.saturating_sub(now.offset_ms) / u64::from(self.speed.max(1));
        Some(std::time::Duration::from_millis(gap.min(MAX_WAIT_MS)))
    }

    /// Shows the next line of `rows`; at the last one it stops playing. Returns whether another
    /// line follows.
    pub fn step(&mut self, rows: &[TimelineRow]) -> bool {
        if self.cursor + 1 < rows.len() {
            self.cursor += 1;
        }
        let moved_on = self.cursor + 1 < rows.len();
        if !moved_on {
            self.playing = false;
        }
        moved_on
    }
}

/// The speed after `speed` (behaviour 22): 1×, 2×, 4×, 10×, then 1× again.
pub fn next_speed(speed: u32) -> u32 {
    let i = SPEEDS.iter().position(|s| *s == speed).unwrap_or(0);
    SPEEDS[(i + 1) % SPEEDS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::session_history::{Line, ToolCall};
    use serde_json::json;

    fn line(seq: u64, offset_ms: u64, event: Event) -> ReadLine {
        ReadLine {
            offset_ms,
            line: Line {
                seq,
                time: 1_000 + offset_ms,
                event,
            },
        }
    }

    fn call(tool: &str, outcome: Outcome, error: Option<&str>) -> Event {
        Event::ToolCall(ToolCall {
            tool: tool.into(),
            arguments: json!({"path": "src/a.rs", "token": concat!("ghp_", "FAKEFAKEFAKEFAKEFAKEFAKEFAKE0000")}),
            redacted: 0,
            result_bytes: 120,
            duration_ms: 1500,
            outcome,
            error: error.map(str::to_owned),
        })
    }

    fn page() -> SessionPage {
        let cost = |model: &str, i, o, m: Option<u64>| Event::Cost {
            model: model.into(),
            input_tokens: i,
            output_tokens: o,
            cost_micros: m,
            currency: m.map(|_| "USD".to_owned()),
            estimate: false,
            billed: None,
        };
        let gate = |gate: &str, passed| Event::CheckGate {
            gate: gate.into(),
            passed,
            findings: 2,
        };
        SessionPage {
            session: SessionSummary {
                id: "1".into(),
                started: 1_000,
                ended: 4_000,
                client: "claude 2.1".into(),
                tool_calls: 2,
                errors: 1,
                refused: 0,
                unreadable: 1,
                ..SessionSummary::default()
            },
            lines: vec![
                line(0, 0, call("read_file", Outcome::Ok, None)),
                line(1, 200, cost("opus", 1000, 200, Some(12_000))),
                line(2, 300, cost("haiku", 10, 5, None)),
                line(3, 400, gate("lint", true)),
                line(4, 500, gate("tests", false)),
                line(5, 3000, call("run", Outcome::Error, Some("exit 1"))),
            ],
            next: None,
        }
    }

    // SPEC-0344 v3 AK-9: the summary sums cost by line and names the failed gates.
    #[test]
    fn summary_counts_cost_and_gates() {
        let s = summary(&page(), &jiff::tz::TimeZone::UTC);
        let get = |l: &str| s.iter().find(|(k, _)| *k == l).unwrap().1.clone();
        assert_eq!(get("Client"), "claude 2.1");
        assert_eq!(get("Started"), "1970-01-01 00:00 · 3.0 s");
        assert_eq!(get("Calls"), "2 calls · 1 error");
        assert_eq!(get("Check gates"), "1 passed · 1 failed: tests");
        assert_eq!(
            get("Cost"),
            "1010 tokens in · 205 tokens out · 0.0120 USD · partly no price · opus, haiku"
        );
        assert_eq!(get("Unreadable"), "1 line");
        let empty = SessionPage {
            lines: Vec::new(),
            ..page()
        };
        let s = summary(&empty, &jiff::tz::TimeZone::UTC);
        assert!(s.contains(&("Check gates", "No check gates recorded".into())));
        assert!(s.contains(&("Cost", "No cost recorded".into())));
        let unpriced = SessionPage {
            lines: vec![page().lines[2].clone()],
            ..page()
        };
        let s = summary(&unpriced, &jiff::tz::TimeZone::UTC);
        assert!(s.contains(&(
            "Cost",
            "10 tokens in · 5 tokens out · no price · haiku".into()
        )));
        assert_eq!(price_text(Some(1_500), None), "0.0015");
        assert_eq!(row_text(&page().session), "2 calls · 1 error · 0 ms");
    }

    // SPEC-0344 v5 AK-12: a hosted agent's estimate says so in its line and is summed apart.
    #[test]
    fn an_estimate_is_summed_apart_and_says_so() {
        let estimate = Event::Cost {
            model: "claude-sonnet-5-5".into(),
            input_tokens: 40,
            output_tokens: 10,
            cost_micros: Some(4_500),
            currency: Some("USD".into()),
            estimate: true,
            billed: Some(false),
        };
        let mut p = page();
        p.lines.push(line(6, 3100, estimate));
        let s = summary(&p, &jiff::tz::TimeZone::UTC);
        let cost = &s.iter().find(|(k, _)| *k == "Cost").unwrap().1;
        assert!(
            cost.contains("0.0120 USD + 0.0045 USD (estimate, not billed)"),
            "{cost}"
        );
        let rows = timeline(&p.lines);
        assert_eq!(
            rows.last().unwrap().detail,
            "40 tokens in · 10 tokens out · 0.0045 USD (estimate, not billed)"
        );
    }

    // SPEC-0344 v6 AK-13: a turn without a reported use says its cost is unknown, in the timeline
    // and the summary, apart from prices and estimates; no number is shown for it.
    #[test]
    fn an_unknown_cost_is_said_and_never_a_number() {
        let turn = Event::Turn {
            turn: 1,
            prompt_chars: 12,
            duration_ms: 800,
            stop_reason: "end_turn".into(),
            cost_unknown: true,
        };
        let rows = timeline(&[line(0, 0, turn.clone())]);
        assert_eq!(rows[0].detail, "12 prompt characters · cost unknown");
        let mut only = page();
        only.lines = vec![line(0, 0, turn)];
        only.session.cost_unknown = 1;
        let s = summary(&only, &jiff::tz::TimeZone::UTC);
        assert!(s.contains(&("Cost", "Cost unknown: 1 turn reported no use".into())));
        let mut mixed = page();
        mixed.session.cost_unknown = 2;
        let s = summary(&mixed, &jiff::tz::TimeZone::UTC);
        let cost = &s.iter().find(|(k, _)| *k == "Cost").unwrap().1;
        assert_eq!(
            cost,
            "1010 tokens in · 205 tokens out · 0.0120 USD · partly no price · unknown for 2 turns · opus, haiku"
        );
    }

    // SPEC-0344 v3 AK-9: each line says what happened; secrets are masked, errors marked.
    #[test]
    fn timeline_rows_say_what_happened() {
        let rows = timeline(&page().lines);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].title, "+0 ms · read_file · ok · 1.5 s · 120 bytes");
        assert!(rows[0].detail.contains("src/a.rs"));
        assert!(!rows[0].detail.contains("ghp_"), "{}", rows[0].detail);
        assert_eq!(rows[4].title, "+500 ms · check gate · tests · failed");
        assert!(rows[4].failed && !rows[3].failed);
        assert_eq!(rows[5].detail, "exit 1");
        assert!(rows[5].failed);
        assert_eq!(rows[5].offset_ms, 3000);
        assert_eq!(
            rows[1].detail,
            "1000 tokens in · 200 tokens out · 0.0120 USD"
        );
        assert_eq!(rows[2].detail, "10 tokens in · 5 tokens out · no price");
        let more = timeline(&[
            line(
                0,
                0,
                Event::Context {
                    target: "symbol src/a.rs:12:4 main".into(),
                    pieces: 3,
                    chars: 900,
                },
            ),
            line(
                1,
                5,
                Event::ChangeSet {
                    id: "cs-1".into(),
                    files: vec!["src/a.rs".into(), "src/b.rs".into()],
                    state: "proposed".into(),
                },
            ),
        ]);
        assert_eq!(more[0].title, "+0 ms · context · symbol src/a.rs:12:4 main");
        assert_eq!(more[0].detail, "3 pieces · 900 characters");
        assert_eq!(more[1].title, "+5 ms · change set · cs-1 · proposed");
        assert_eq!(more[1].detail, "src/a.rs, src/b.rs");
        assert_eq!(duration(184_000), "3 min 4 s");
        let long = "x".repeat(300);
        assert_eq!(cut(&long, ARGUMENTS_SHOWN).chars().count(), 201);
    }

    // SPEC-0344 v3 AK-10: the replay waits the recorded gaps divided by the speed, at most 5 s.
    #[test]
    fn replay_follows_the_recorded_pace() {
        let rows = timeline(&page().lines);
        let mut r = Replay::start(1);
        assert_eq!(r.wait(&rows), Some(std::time::Duration::from_millis(200)));
        r.speed = 2;
        assert_eq!(r.wait(&rows), Some(std::time::Duration::from_millis(100)));
        r.cursor = 4;
        assert_eq!(r.wait(&rows), Some(std::time::Duration::from_millis(1250)));
        r.speed = 1;
        r.cursor = 4;
        assert!(!r.step(&rows));
        assert_eq!((r.cursor, r.playing), (5, false));
        assert_eq!(r.wait(&rows), None);
        assert!(!r.step(&rows) && r.cursor == 5);
        let long = [
            rows[0].clone(),
            TimelineRow {
                offset_ms: 60_000,
                ..rows[1].clone()
            },
        ];
        let r = Replay::start(1);
        assert_eq!(
            r.wait(&long),
            Some(std::time::Duration::from_millis(MAX_WAIT_MS))
        );
        assert_eq!(next_speed(1), 2);
        assert_eq!(next_speed(10), 1);
    }
}
