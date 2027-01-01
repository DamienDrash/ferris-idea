//! The portfolio in the Cockpit window (`SPEC-0351` v6 behaviours 39, 42): a table of the main
//! values per project of the person's list, a row's hints in the warning colour, Add This Project
//! and Remove on the selected row, and the selected row's empty values with their reasons. The
//! workbench computes the rows one after another in the background (`workbench_cockpit.rs`).

use ferris_idea_i18n::t;
use std::path::PathBuf;

use ferris_idea_core::cockpit_settings::PORTFOLIO_VALUES;
use ferris_idea_core::tickets::export::{Export, portfolio_tables};
use gpui::{Context, div, prelude::*, px};
use serde_json::{Value, json};

use super::{CockpitEvent, CockpitToolView};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The columns' headings, in the order of [`PORTFOLIO_VALUES`].
fn headings() -> [String; 12] {
    [
        t!("b2-cockpit-h-green"),
        t!("b2-cockpit-h-coverage"),
        t!("b2-cockpit-h-affected"),
        t!("b2-cockpit-h-deploys"),
        t!("b2-cockpit-h-throughput"),
        t!("b2-cockpit-h-wip"),
        t!("b2-cockpit-h-blocked"),
        t!("b2-cockpit-h-sessions"),
        t!("b2-cockpit-h-budget"),
        t!("b2-cockpit-h-slow"),
        t!("b2-cockpit-h-prs"),
        t!("b2-cockpit-h-other-blocked"),
    ]
}

/// The portfolio as the window shows it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Portfolio {
    /// The listed project folders, in the list's order.
    pub projects: Vec<PathBuf>,
    /// The computed rows; `None` while a row is computed.
    pub rows: Vec<Option<Value>>,
    /// The selected row.
    pub selected: Option<usize>,
    /// Counts the computations, so a row of an earlier one is dropped.
    generation: u64,
}

impl Portfolio {
    /// The table as Export writes it: folder names only (behaviour 39).
    pub fn export(&self) -> Option<Export> {
        if self.rows.iter().any(Option::is_none) {
            return None;
        }
        let answer = json!({"values": PORTFOLIO_VALUES, "rows": self.rows});
        Some(Export {
            title: "Portfolio".into(), // not-shown: the file's words
            context: Vec::new(),
            tables: portfolio_tables(&answer),
        })
    }
}

/// A value as a cell: whole numbers plain, others with two places, none empty.
fn cell(v: &Value) -> String {
    match v.as_f64() {
        Some(n) if n.fract() == 0.0 => format!("{n:.0}"),
        Some(n) => format!("{n:.2}"),
        None => String::new(),
    }
}

/// A project's name: its folder's.
fn name(p: &std::path::Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

impl CockpitToolView {
    /// The portfolio, while it is shown instead of the tiles.
    pub fn portfolio(&self) -> Option<&Portfolio> {
        self.portfolio.as_ref()
    }

    /// Shows the portfolio instead of the tiles, or the tiles again (behaviour 39).
    pub fn show_portfolio(&mut self, on: bool, cx: &mut Context<Self>) {
        self.portfolio = on.then(Portfolio::default);
        if on {
            self.register = None;
            cx.emit(CockpitEvent::Portfolio);
        }
        cx.notify();
    }

    /// The listed projects, before their rows are computed; answers the computation's number.
    pub fn set_portfolio_projects(
        &mut self,
        projects: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) -> u64 {
        let Some(pf) = self.portfolio.as_mut() else {
            return 0;
        };
        pf.generation += 1;
        pf.rows = vec![None; projects.len()];
        pf.selected = pf.selected.filter(|&i| i < projects.len());
        pf.projects = projects;
        cx.notify();
        pf.generation
    }

    /// The row of the project at `index` of computation `generation`, as it comes (behaviour 42).
    pub fn set_portfolio_row(
        &mut self,
        generation: u64,
        index: usize,
        row: Value,
        cx: &mut Context<Self>,
    ) {
        let Some(pf) = self
            .portfolio
            .as_mut()
            .filter(|pf| pf.generation == generation)
        else {
            return;
        };
        if let Some(slot) = pf.rows.get_mut(index) {
            *slot = Some(row);
            cx.notify();
        }
    }

    /// Selects the row at `index`.
    pub fn select_portfolio_row(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(pf) = self.portfolio.as_mut() {
            pf.selected = Some(index);
            cx.notify();
        }
    }

    /// Add This Project: the open project joins the list, saved at once.
    pub fn add_this_project(&mut self, cx: &mut Context<Self>) {
        cx.emit(CockpitEvent::AddThisProject);
    }

    /// Remove: the selected row's project leaves the list, saved at once.
    pub fn remove_selected_project(&mut self, cx: &mut Context<Self>) {
        let chosen = self
            .portfolio
            .as_ref()
            .and_then(|pf| pf.projects.get(pf.selected?).cloned());
        if let Some(project) = chosen {
            cx.emit(CockpitEvent::RemoveProject(project));
        }
    }

    /// Says what saving the list met.
    pub fn set_portfolio_info(&mut self, text: String, cx: &mut Context<Self>) {
        self.info = Some(text);
        cx.notify();
    }

    /// The table and the selected row's detail.
    pub(super) fn portfolio_table(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let pf = self.portfolio.clone().unwrap_or_default();
        let width = px(96.);
        let heading = div()
            .flex()
            .flex_none()
            .text_color(c(p.ui_dim))
            .child(
                div()
                    .w(px(160.))
                    .flex_none()
                    .child(t!("b2-cockpit-project")),
            )
            .children(
                headings()
                    .into_iter()
                    .map(move |h| div().w(width).flex_none().child(h)),
            )
            .child(div().w(width).flex_none().child(t!("b2-cockpit-hints")));
        let warn = c(p.status_text(Status::Warning));
        let rows: Vec<_> =
            pf.projects
                .iter()
                .enumerate()
                .map(|(i, project)| {
                    let row = pf.rows.get(i).cloned().flatten();
                    let on = pf.selected == Some(i);
                    let mut line = div()
                        .id(gpui::SharedString::from(format!(
                            "cockpit-portfolio-row-{i}"
                        )))
                        .flex()
                        .flex_none()
                        .rounded(px(4.))
                        .when(on, |d| d.bg(c(p.tree_selection)))
                        .hover(|s| s.bg(c(p.toolbar_hover)))
                        .child(div().w(px(160.)).flex_none().child(name(project)));
                    let label = match &row {
                        None => {
                            line = line.child(
                                div()
                                    .text_color(c(p.ui_dim))
                                    .child(t!("b2-cockpit-computing-cell")),
                            );
                            t!("b2-cockpit-row-computing", name = name(project))
                        }
                        Some(r) if r["missing"].is_string() => {
                            let why = r["missing"].as_str().unwrap_or_default().to_owned();
                            line = line.child(div().text_color(c(p.ui_dim)).child(why.clone()));
                            format!("{}: {why}", name(project))
                        }
                        Some(r) => {
                            let hints = r["hints"].as_u64().unwrap_or(0);
                            line = line
                                .children(PORTFOLIO_VALUES.iter().map(|k| {
                                    div().w(width).flex_none().child(cell(&r["values"][*k]))
                                }))
                                .child(
                                    div()
                                        .w(width)
                                        .flex_none()
                                        .when(hints > 0, |d| d.text_color(warn))
                                        .child(hints.to_string()),
                                );
                            t!("b2-cockpit-row-hints", name = name(project), hints = hints)
                        }
                    };
                    line.semantics(
                        Semantics::new(Role::ListItem)
                            .name(label)
                            .test_id(format!("cockpit-portfolio-row-{i}"))
                            .selected(on)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(
                        move |this, _: &gpui::ClickEvent, window, cx| {
                            window.focus(&this.focus, cx);
                            this.select_portfolio_row(i, cx);
                        },
                    ))
                })
                .collect();
        let add = self.button(
            "cockpit-portfolio-add".into(),
            t!("b2-cockpit-add-project"),
            false,
            cx,
            |this, cx| this.add_this_project(cx),
        );
        let remove = self.button(
            "cockpit-portfolio-remove".into(),
            t!("b2-cockpit-remove"),
            false,
            cx,
            |this, cx| this.remove_selected_project(cx),
        );
        // The selected row's empty values with their reasons (behaviour 39).
        let reasons: Vec<String> = pf
            .selected
            .and_then(|i| pf.rows.get(i).cloned().flatten())
            .and_then(|r| r["reasons"].as_object().cloned())
            .into_iter()
            .flatten()
            .map(|(k, why)| format!("{k}: {}", why.as_str().unwrap_or_default()))
            .collect();
        div()
            .id("cockpit-portfolio")
            .flex_1()
            .min_h_0()
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_scroll()
            .child(div().flex().gap_1().child(add).child(remove))
            .when(pf.projects.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(t!("b2-cockpit-no-projects")),
                )
            })
            .child(heading)
            .children(rows)
            .when(!reasons.is_empty(), |d| {
                d.child(
                    div()
                        .id("cockpit-portfolio-detail")
                        .pt_2()
                        .flex()
                        .flex_col()
                        .text_color(c(p.ui_dim))
                        .child(t!("b2-cockpit-empty-values"))
                        .children(reasons.into_iter().map(|l| div().child(l))),
                )
            })
            .semantics(
                Semantics::new(Role::List)
                    .name(t!("b2-cockpit-portfolio"))
                    .test_id("cockpit-portfolio"),
            )
    }
}
