//! Terminal agents in the window (`SPEC-0357` v5.9 behaviour 35, `SPEC-0348` behaviours
//! 59–61): the person starts one in its confined terminal, and its session shows that terminal
//! read-only through the terminal emulator of `SPEC-0038`. The terminal takes the width of its
//! view (`SPEC-0348` v9.9 behaviour 61a) and the height of its panel (v10.1 behaviour 61b), and its screen is a terminal tab that MCP
//! `terminal_read` reads with the `terminal-read` right, as any other tab.

use ferris_idea_i18n::t;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ferris_idea_core::agent_host::{self as host, terminal::Size};
use ferris_idea_terminal::{Registration, Terminal, TerminalRegistry};
use gpui::Context;

use super::{AgentsEvent, AgentsView, masked};

/// The size the window starts a confined terminal at (behaviour 35).
pub const SIZE: Size = Size {
    cols: 120,
    rows: 40,
};

/// A confined terminal started here: its emulated screen, how far it was read, its size, the
/// size the view asks for, and its tab for readers (dropping it unregisters the tab).
pub struct Screen {
    term: Arc<Mutex<Terminal>>,
    at: u64,
    size: Size,
    wanted: Size,
    _tab: Registration,
}

/// The confined terminals started here, by hosted id.
#[derive(Default)]
pub struct Screens(HashMap<String, Screen>);

/// The name of the terminal tab of a confined terminal (behaviour 61a).
fn tab_name(id: &str) -> String {
    t!("b2-agents-confined-tab", id = id)
}

fn locked(t: &Mutex<Terminal>) -> std::sync::MutexGuard<'_, Terminal> {
    t.lock().unwrap_or_else(|e| e.into_inner())
}

impl AgentsView {
    /// Whether configured agent `agent` is a terminal agent (`SPEC-0348` v9.4 behaviour 60).
    pub fn is_terminal_agent(&self, agent: &str) -> bool {
        self.config
            .config
            .get(agent)
            .is_some_and(|d| d.adapter.terminal.is_some())
    }

    /// Starts the terminal agent `agent` in its confined terminal of [`SIZE`] (behaviour 35):
    /// no Ferris IDEA tools, no vault values, no shared configuration. Whether it started.
    pub fn start_terminal(&mut self, agent: &str, cx: &mut Context<Self>) -> bool {
        self.reload();
        let started = match (&self.config.problem, self.config.config.get(agent).cloned()) {
            (Some(p), _) => Err(t!("b2-agents-nothing-starts", why = p.to_string())),
            (None, None) => Err(t!("b2-agents-not-configured", agent = agent)),
            (None, Some(def)) => host::plan(&def, &self.root, |n| std::env::var_os(n))
                .and_then(|plan| {
                    self.host
                        .start_terminal(&def, plan, self.config.config.max_agents, SIZE)
                })
                .map_err(|e| {
                    t!(
                        "b2-agents-start-failed",
                        agent = def.id.as_str(),
                        why = e.to_string()
                    )
                }),
        };
        let ok = started.is_ok();
        match started {
            Ok(id) => {
                self.note = None;
                let term = Arc::new(Mutex::new(Terminal::new(
                    SIZE.rows.into(),
                    SIZE.cols.into(),
                )));
                let tab = TerminalRegistry::global().register(&self.root, &tab_name(&id), &term);
                self.confined.0.insert(
                    id.clone(),
                    Screen {
                        term,
                        at: 0,
                        size: SIZE,
                        wanted: SIZE,
                        _tab: tab,
                    },
                );
                self.select(&id, cx);
                cx.emit(AgentsEvent::Started(id));
            }
            Err(e) => self.note = Some(e),
        }
        cx.notify();
        ok
    }

    /// Feeds what the confined terminals showed since the last poll to their screens; what the
    /// emulator would answer to the agent is dropped, since the view is read-only. A size the
    /// view asked for is set first, once per poll however often the view changed. Whether any
    /// screen changed.
    pub(super) fn read_confined(&mut self) -> bool {
        let mut changed = false;
        for (id, s) in &mut self.confined.0 {
            // Once the terminal showed something, the program `script` started runs on it. A
            // terminal that ended keeps its size; a failed attempt is not repeated.
            if s.wanted != s.size && s.at > 0 {
                if self.host.terminal_resize(id, s.wanted).is_ok() {
                    locked(&s.term)
                        .screen
                        .resize(s.wanted.rows.into(), s.wanted.cols.into());
                    changed = true;
                }
                s.size = s.wanted;
            }
            let Ok((bytes, next)) = self.host.terminal_read(id, s.at) else {
                continue;
            };
            if !bytes.is_empty() {
                let mut term = locked(&s.term);
                term.feed(&bytes);
                drop(term.screen.take_responses());
                changed = true;
            }
            s.at = next;
        }
        changed
    }

    /// The view of the confined terminal of `id` has room for `cols` columns (behaviour 61a) and,
    /// once its panel is laid out, `rows` rows (v10.1 behaviour 61b): the terminal takes that
    /// size within the limits of behaviour 61, and keeps its rows while `rows` is unknown.
    pub fn fit_confined(&mut self, id: &str, cols: u16, rows: Option<u16>) {
        use host::terminal::{COLUMNS, ROWS};
        if let Some(s) = self.confined.0.get_mut(id) {
            s.wanted = Size {
                cols: cols.clamp(*COLUMNS.start(), *COLUMNS.end()),
                rows: rows.map_or(s.wanted.rows, |r| r.clamp(*ROWS.start(), *ROWS.end())),
            };
        }
    }

    /// The size of the confined terminal of `id`, as last set.
    pub fn confined_size(&self, id: &str) -> Option<Size> {
        self.confined.0.get(id).map(|s| s.size)
    }

    /// The visible rows of the confined terminal of hosted agent `id`, credentials masked;
    /// `None` when `id` has none (behaviour 35).
    pub fn confined_screen(&self, id: &str) -> Option<String> {
        self.confined
            .0
            .get(id)
            .map(|s| masked(&locked(&s.term).screen.text()))
    }
}
