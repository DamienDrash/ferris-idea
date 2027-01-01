//! The Tickets tool window in the workbench (`SPEC-0352` v2 behaviours 30–37): showing and
//! hiding it and reading the workspace's ticket store in the background while it is shown.
//!
//! The store is [`ferris_idea_core::tickets`]; what the window shows is
//! [`crate::tickets_model`]; the view is [`crate::tickets_view`].

use ferris_idea_i18n::t;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_core::tickets::across::{self, Across};
use ferris_idea_core::tickets::board::{
    BoardSettings, boards_file, load_board_settings, save_board_settings,
};
use ferris_idea_core::tickets::{Item, Loaded, StoreKind, costs, workspace_store};
use gpui::{AppContext, Context, Entity, Window};

use super::WorkbenchView;
use crate::tickets_edit::{Edit, person, write};
use crate::tickets_model::ItemExtras;
use crate::tickets_view::{TicketsEvent, TicketsToolView};

/// How often a shown window reads the store again (behaviour 31).
const TICK: Duration = Duration::from_secs(5);

/// The state of the Tickets tool window in the workbench.
#[derive(Default)]
pub(super) struct TicketsState {
    /// The window's view, made when it is first shown.
    pub(super) tool: Option<Entity<TicketsToolView>>,
    /// Whether the window is shown.
    pub(super) shown: bool,
    _events: Option<gpui::Subscription>,
    /// A read of the store runs.
    reading: bool,
    /// The board settings were read once; later the window keeps its own (`SPEC-0352` v3).
    board_read: bool,
    /// A save of the board settings runs; the newest settings wait for it.
    board_saving: bool,
    board_waiting: Option<BoardSettings>,
    /// The settings folder whose store choice applies, instead of the user's (checks).
    settings: Option<PathBuf>,
}

/// Reads the store of `root` as the choice beside the grant file in `settings` says
/// (behaviour 15); off the UI thread.
fn read_store(settings: &Path, root: &Path, selected: Option<&str>) -> Read {
    let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
    let (store, mut problem) = workspace_store(&grant_file, root);
    // The person's board settings (`SPEC-0352` v3 behaviour 52).
    let (board, board_problem) = load_board_settings(&boards_file(&grant_file), root);
    problem = problem.or(board_problem);
    let loaded = store.load();
    // The selected item's files, costs and test runs (v8 behaviours 120, 124).
    let extras = selected
        .and_then(|id| loaded.tickets.iter().find(|t| t.item.id == id))
        .map(|t| {
            let sessions = ferris_idea_core::session_history::history_dir(&grant_file);
            let runs = ferris_idea_core::history_dir(settings);
            let c = costs::item_costs(&t.item, Some(&sessions), Some(&runs), root);
            ItemExtras {
                id: t.item.id.clone(),
                folder: store.attachments_dir(t),
                attachments: store.attachments(t).0,
                cost_lines: costs::lines(&c),
                references: references(&grant_file, root, &t.item),
            }
        });
    let baselines = ferris_idea_core::tickets::baseline::list(store.root()).0;
    (loaded, store.kind(), problem, board, extras, baselines)
}

/// The item's references to other projects as the person's window shows them: read through the
/// person's portfolio now, each labelled as the guard names it (`SPEC-0373` behaviour 16).
fn references(grant_file: &Path, root: &Path, item: &Item) -> Vec<(String, bool)> {
    let refs = across::references(item);
    if refs.is_empty() {
        return Vec::new();
    }
    let now = now();
    let snapshot = Across::read(grant_file, root, now);
    refs.iter()
        .map(|r| {
            let reading = snapshot.reading(r);
            (across::label(r, &reading, now), !reading.satisfied(now))
        })
        .collect()
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What a read of the store found: the items, the store, a problem, the board settings and the
/// selected item's extras.
type Read = (
    Loaded,
    StoreKind,
    Option<String>,
    BoardSettings,
    Option<ItemExtras>,
    Vec<ferris_idea_core::tickets::baseline::Baseline>,
);

impl WorkbenchView {
    /// The view of the Tickets tool window, once it was shown.
    pub fn tickets_tool(&self) -> Option<Entity<TicketsToolView>> {
        self.tickets.tool.clone()
    }

    /// Reads the ticket store choice from `dir` instead of the user's settings folder.
    pub fn use_ticket_settings(&mut self, dir: PathBuf) {
        self.tickets.settings = Some(dir);
    }

    /// Shows or hides the Tickets window (`FerrisIDEA.Tickets`, behaviour 30).
    pub(super) fn toggle_tickets_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tickets.shown {
            self.tickets.shown = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let tool = match self.tickets.tool.clone() {
            Some(tool) => tool,
            None => {
                let remote = self.files_elsewhere();
                let tool = cx.new(|cx| TicketsToolView::new(remote, cx));
                self.tickets._events = Some(cx.subscribe(
                    &tool,
                    |this, _, event: &TicketsEvent, cx| match event {
                        TicketsEvent::Refresh => this.read_tickets(cx),
                        TicketsEvent::Write(edit) => this.write_ticket((**edit).clone(), cx),
                        TicketsEvent::SaveBoard(board) => this.save_ticket_board(board.clone(), cx),
                    },
                ));
                self.tickets.tool = Some(tool.clone());
                // The window reads the store again while it is shown (behaviour 31).
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(TICK).await;
                        if this.update(cx, |this, cx| this.read_tickets(cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                tool
            }
        };
        self.tickets.shown = true;
        self.read_tickets(cx);
        window.focus(&tool.read(cx).focus(), cx);
        cx.notify();
    }

    /// Writes a person's change in the background, hands the answer to the window and reads the
    /// store again (`SPEC-0352` v3 behaviours 38, 44).
    fn write_ticket(&mut self, edit: Edit, cx: &mut Context<Self>) {
        let settings = self
            .tickets
            .settings
            .clone()
            .or_else(ferris_idea_core::user_config_dir);
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let settings = settings.ok_or_else(|| t!("tickets-no-settings"))?;
            let grant_file = settings.join(ferris_idea_core::GRANT_FILE);
            let (store, _) = workspace_store(&grant_file, &root);
            let now = now();
            // The person's own portfolio resolves references for the guard (SPEC-0373).
            let store =
                store.with_across(std::sync::Arc::new(Across::read(&grant_file, &root, now)));
            write(&store, &edit, &person(), now)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(tool) = this.tickets.tool.clone() {
                    tool.update(cx, |v, cx| v.written(result, cx));
                }
                this.read_tickets(cx);
            });
        })
        .detach();
    }

    /// Keeps the person's board settings beside the grant file (`SPEC-0352` v3 behaviour 52).
    fn save_ticket_board(&mut self, board: BoardSettings, cx: &mut Context<Self>) {
        // One save at a time, so the newest settings are the ones kept.
        if self.tickets.board_saving {
            self.tickets.board_waiting = Some(board);
            return;
        }
        let Some(settings) = self
            .tickets
            .settings
            .clone()
            .or_else(ferris_idea_core::user_config_dir)
        else {
            return;
        };
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let file = boards_file(&settings.join(ferris_idea_core::GRANT_FILE));
            save_board_settings(&file, &root, &board)
        });
        self.tickets.board_saving = true;
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.tickets.board_saving = false;
                if let Err(e) = result
                    && let Some(tool) = this.tickets.tool.clone()
                {
                    tool.update(cx, |v, cx| v.set_note(Some(e), cx));
                }
                if let Some(next) = this.tickets.board_waiting.take() {
                    this.save_ticket_board(next, cx);
                }
            });
        })
        .detach();
    }

    /// Reads the store in the background and hands it to the window; nothing while the window
    /// is hidden, on a remote project or while a read runs (behaviours 31, 36).
    pub(super) fn read_tickets(&mut self, cx: &mut Context<Self>) {
        if !self.tickets.shown || self.tickets.reading || self.files_elsewhere() {
            return;
        }
        let Some(settings) = self
            .tickets
            .settings
            .clone()
            .or_else(ferris_idea_core::user_config_dir)
        else {
            return;
        };
        self.tickets.reading = true;
        let root = self.root.clone();
        let selected = self
            .tickets
            .tool
            .as_ref()
            .and_then(|t| t.read(cx).selected_id());
        let task = cx
            .background_executor()
            .spawn(async move { read_store(&settings, &root, selected.as_deref()) });
        cx.spawn(async move |this, cx| {
            let (loaded, kind, problem, board, extras, baselines) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.tickets.reading = false;
                if let Some(tool) = this.tickets.tool.clone() {
                    tool.update(cx, |v, cx| {
                        if !this.tickets.board_read {
                            v.set_board_settings(board, cx);
                        }
                        v.set_extras(extras);
                        v.set_baselines(baselines);
                        v.set_loaded(loaded, kind, problem, cx)
                    });
                    this.tickets.board_read = true;
                }
            });
        })
        .detach();
    }
}
