//! What a paired device starts, in the window (`SPEC-0376` v1.8 behaviour 9b): its runs as tabs of
//! the Run tool window and its terminals as tabs of the Terminal tool window, named with the device,
//! read-only, and ended there by the person. The host tells of them (`run.device`, `term.device`).

use ferris_idea_i18n::t;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ferris_idea_remote::{HostTerminal, TermPhase};
use gpui::{Context, WeakEntity, Window, prelude::*};
use serde_json::Value;

use super::remote_host::{HostPty, host_tab_name};
use super::{ToolWindow, WorkbenchView};
use crate::TerminalView;
use crate::pair_device_model::shown_device;

/// A device's terminal the window shows.
pub(super) struct DeviceTerm {
    /// The host's id of it.
    term: String,
    /// The device's fingerprint; its name decides nothing.
    device: String,
    view: WeakEntity<TerminalView>,
    ended: Arc<AtomicBool>,
}

/// Whether `id` is one the host gives: `r` or `t` and digits.
fn is_id(id: &str, kind: char) -> bool {
    id.strip_prefix(kind)
        .is_some_and(|n| (1..=20).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()))
}

impl WorkbenchView {
    /// A device started a run or terminal, or its terminal ended.
    pub(super) fn device_started(&mut self, p: Value, cx: &mut Context<Self>) {
        let Some(handle) = self.remote_project.as_ref().and_then(|r| r.room.window) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    let device = p["device"].as_str().unwrap_or_default();
                    let who = shown_device(p["by"].as_str().unwrap_or_default());
                    if let Some(run) = p["run"].as_str().filter(|id| is_id(id, 'r')) {
                        let name = shown_device(p["name"].as_str().unwrap_or_default());
                        this.show_device_run(run, &name, &who, device, window, cx);
                    } else if let Some(term) = p["term"].as_str().filter(|id| is_id(id, 't')) {
                        if p["state"] == "ended" {
                            this.device_terminal_ended(term, cx);
                        } else {
                            this.show_device_terminal(term, &who, device, window, cx);
                        }
                    }
                });
            });
        })
        .detach();
    }

    fn show_device_run(
        &mut self,
        run: &str,
        name: &str,
        who: &str,
        device: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.remote_project.as_ref().map(|r| r.live.clone()) else {
            return;
        };
        self.status = Some(t!(
            "e4-device-started",
            who = who.to_string(),
            name = name.to_string()
        ));
        cx.notify();
        let view = self.ensure_run_view(window, cx);
        let (run, title, device) = (run.to_owned(), format!("{name} ({who})"), device.to_owned());
        let shown = title.clone();
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_remote::watch_host_run(&live, &run, &shown) });
        cx.spawn(async move |this, cx| {
            let watched = task.await;
            let _ = this.update(cx, |this, cx| {
                match watched {
                    Ok(run) => {
                        let open = this.show_run;
                        view.update(cx, |v, cx| {
                            v.show_device_run(&title, &device, run.handle, open, cx)
                        });
                        this.show_run |= this.place_free_for(ToolWindow::Run);
                    }
                    Err(e) => {
                        this.status = Some(t!(
                            "e4-device-cannot-show",
                            title = title.to_string(),
                            why = e.message.to_string()
                        ))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn device_terminal_ended(&mut self, term: &str, cx: &mut Context<Self>) {
        if let Some(r) = self.remote_project.as_ref()
            && let Some(t) = r.device_terms.iter().find(|t| t.term == term)
        {
            t.ended.store(true, Ordering::SeqCst);
            cx.notify();
        }
    }

    fn show_device_terminal(
        &mut self,
        term: &str,
        who: &str,
        device: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The person's saved tabs come back first; none of their shells starts before it is shown.
        self.restore_terminals(window, cx);
        let Some(r) = self.remote_project.as_mut() else {
            return;
        };
        let ended = Arc::new(AtomicBool::new(false));
        // Held by the view alone: closing its tab ends the terminal, shown before or not.
        let link = Arc::new(HostTerminal::watch(r.live.clone(), term));
        let (look, end) = (Arc::clone(&link), Arc::clone(&ended));
        let opener: crate::terminal_view::LinkOpener = Box::new(move |rows, cols| {
            link.resize(cols, rows);
            Arc::new(HostPty(link))
        });
        let note = Arc::new(move || match look.phase() {
            _ if end.load(Ordering::SeqCst) => Some("ended".to_owned()),
            TermPhase::Ended => Some("ended".to_owned()),
            TermPhase::Reconnecting => Some(t!("e4-device-reconnecting")),
            _ => None,
        });
        let root = r.stand_in.clone();
        let view = cx.new(|cx| TerminalView::watched(root, opener, note, cx));
        r.device_terms.retain(|t| t.view.upgrade().is_some());
        let over: Vec<_> = r
            .device_terms
            .iter()
            .filter(|t| t.ended.load(Ordering::SeqCst))
            .filter_map(|t| Some((t.device == device, t.view.upgrade()?)))
            .collect();
        r.device_terms.push(DeviceTerm {
            term: term.to_owned(),
            device: device.to_owned(),
            view: view.downgrade(),
            ended,
        });

        let front = (self.show_terminal && !self.terminals.is_empty()).then_some(self.terminal_tab);
        let front_goes_on = front.filter(|i| {
            let panes = self.terminals.get(*i).map(|t| &t.panes);
            !panes.is_some_and(|p| p.iter().any(|p| over.iter().any(|(_, v)| v == &p.view)))
        });
        let taken = over
            .iter()
            .filter(|(same, _)| *same)
            .find_map(|(_, v)| self.locate_terminal(v));
        match taken {
            Some((tab, _)) => {
                let focused = self.terminals[tab]
                    .panes
                    .iter()
                    .any(|p| p.view.read(cx).focus().is_focused(window));
                let pane = self.terminal_pane(view, window, cx);
                if focused {
                    window.focus(&pane.view.read(cx).focus(), cx);
                }
                self.terminals[tab].panes = vec![pane];
                self.terminals[tab].active = 0;
                self.terminal_tab = tab;
                self.sync_terminal_labels(cx);
            }
            None => {
                let name = host_tab_name(
                    &t!("e4-device-terminal", who = who.to_string()),
                    &self.terminal_tabs(),
                );
                self.add_terminal_tab(Some(view), Some(name), window, cx);
            }
        }
        if let Some(front) = front_goes_on {
            self.terminal_tab = front;
        }
        // Never in front of a window the person has open there.
        self.show_terminal |= self.place_free_for(ToolWindow::Terminal);
        self.status = Some(t!("e4-device-terminal-opened", who = who.to_string()));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::is_id;

    #[test]
    fn only_ids_of_the_host_are_taken() {
        assert!(is_id("r1", 'r') && is_id("t20", 't'));
        for odd in ["", "r", "t1", "r1x", "r-1", "r123456789012345678901"] {
            assert!(!is_id(odd, 'r'), "{odd}");
        }
    }
}
