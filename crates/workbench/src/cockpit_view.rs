//! The Cockpit tool window (`SPEC-0351` v2 behaviours 21 and 22): Refresh and Customize, the
//! chosen tiles in a grid in the saved order, each a panel with its title in the muted colour,
//! its main value, a sparkline of its weekly series in the accent colour and its hints in the
//! warning colour (the sentence stands on the tile, so colour is never the only sign), or "Not
//! enough data" with the reason; the selected tile's values, definition and sources as plain
//! text. What the tiles are is [`crate::cockpit_model`]; the workbench computes them in the
//! background (`workbench_cockpit.rs`).

use ferris_idea_i18n::t;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ferris_idea_core::tickets::export::Format;

use ferris_idea_core::cockpit_settings::{Budget, BudgetPeriod, CockpitSettings, THRESHOLD_VALUES};
use ferris_idea_ui::tooltip::Control;
use gpui::{Context, Entity, EventEmitter, FocusHandle, Window, div, prelude::*, px};
use serde_json::Value;

use crate::cockpit_model::{
    Bound, CockpitModel, PERIODS, TILES, TileView, detail, heading_words, main_value, sparkline,
    tile_title,
};
use crate::editor_view::EditorView;
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::tips::Tipped;
use crate::workbench_view::c;

mod portfolio;
mod register;
pub use portfolio::Portfolio;
pub use register::{
    AgentRegister, NO_DATA, register_headings, row_cells, row_detail, source_lines,
};

// not-shown-from: agents read these; the window shows tooltips.ftl (SPEC-0369), compared in tips.rs.
static REFRESH: Control =
    Control::new("cockpit-refresh", "Refresh") // not-shown: tip-cockpit-refresh
        .detail("Computes the cockpit again; fetches connected pull requests"); // not-shown: tip-cockpit-refresh
static EXPORT: Control = Control::new("cockpit-export", "Export") // not-shown: tip-cockpit-export
    .detail("Copies or saves the cockpit as CSV or Markdown"); // not-shown: tip-cockpit-export
static PORTFOLIO: Control = Control::new("cockpit-portfolio-toggle", "Portfolio") // not-shown: tip-cockpit-portfolio-toggle
    .detail("Shows the main values of every project of your portfolio instead of the tiles"); // not-shown: tip-cockpit-portfolio-toggle
static REGISTER: Control =
    Control::new("cockpit-register-toggle", "Agents") // not-shown: tip-cockpit-register-toggle
        .detail("Shows what was measured of each agent in this project instead of the tiles"); // not-shown: tip-cockpit-register-toggle
static CUSTOMIZE: Control =
    Control::new("cockpit-customize", "Customize") // not-shown: tip-cockpit-customize
        .detail("Chooses the tiles, their order, the period and the thresholds"); // not-shown: tip-cockpit-customize

// not-shown-to-here

/// Every control above, for the test of the tooltips' texts.
#[cfg(test)]
pub(crate) fn controls() -> [&'static Control; 5] {
    [&REFRESH, &EXPORT, &PORTFOLIO, &REGISTER, &CUSTOMIZE]
}

/// What the window asks the workbench to do.
#[derive(Debug, Clone, PartialEq)]
pub enum CockpitEvent {
    /// Compute again; `true` when the person pressed Refresh.
    Refresh(bool),
    /// Save the choice of Customize, then compute again.
    Save(CockpitSettings),
    /// Compute the portfolio's rows (SPEC-0351 v6 behaviour 39).
    Portfolio,
    /// Add the open project to the portfolio and save it.
    AddThisProject,
    /// Remove this project folder from the portfolio and save it.
    RemoveProject(PathBuf),
    /// Compute the agent register (SPEC-0374 v2 behaviour 10).
    Register,
}

/// The Cockpit tool window.
pub struct CockpitToolView {
    model: CockpitModel,
    focus: FocusHandle,
    /// The number fields of Customize's threshold rows, by value name (v4 behaviour 25).
    fields: BTreeMap<String, Entity<EditorView>>,
    /// Why Apply Thresholds saved nothing.
    problem: Option<String>,
    /// Export ▾ is open (v4 behaviour 27).
    exporting: bool,
    /// What the last export did.
    info: Option<String>,
    /// The Budget row's amount and currency fields (v5 behaviour 32).
    budget_fields: Option<(Entity<EditorView>, Entity<EditorView>)>,
    /// The Budget row's period.
    budget_period: BudgetPeriod,
    /// Why Apply on the Budget row saved nothing.
    budget_problem: Option<String>,
    /// The portfolio, shown instead of the tiles (v6 behaviour 39).
    portfolio: Option<Portfolio>,
    /// The agent register, shown instead of the tiles (`SPEC-0374` v2 behaviour 10).
    register: Option<AgentRegister>,
}

impl EventEmitter<CockpitEvent> for CockpitToolView {}

impl CockpitToolView {
    /// The window before its first computation, with the saved choice.
    pub fn new(settings: CockpitSettings, cx: &mut Context<Self>) -> Self {
        let mut model = CockpitModel::default();
        model.set_settings(settings);
        Self {
            model,
            focus: cx.focus_handle(),
            fields: BTreeMap::new(),
            problem: None,
            exporting: false,
            info: None,
            budget_fields: None,
            budget_period: BudgetPeriod::Month,
            budget_problem: None,
            portfolio: None,
            register: None,
        }
    }

    /// Focus handle of the window.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// What the window shows.
    pub fn model(&self) -> &CockpitModel {
        &self.model
    }

    /// Sets what a computation answered.
    pub fn set_answer(&mut self, answer: &Value, cx: &mut Context<Self>) {
        self.model.set_answer(answer);
        cx.notify();
    }

    /// Selects the tile at `index`.
    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.model.select(index);
        cx.notify();
    }

    /// Opens or closes Customize; opening fills the threshold rows from the saved choice.
    pub fn set_customizing(&mut self, on: bool, cx: &mut Context<Self>) {
        self.model.set_customizing(on);
        self.problem = None;
        self.fields.clear();
        if on {
            let rows: Vec<(String, String)> = THRESHOLD_VALUES
                .iter()
                .map(|n| {
                    let text = self
                        .model
                        .drafts()
                        .get(*n)
                        .map(|d| d.text.clone())
                        .unwrap_or_default();
                    ((*n).to_owned(), text)
                })
                .collect();
            for (name, text) in rows {
                let f = cx.new(EditorView::field);
                f.update(cx, |f, cx| f.set_text(&text, cx));
                self.fields.insert(name, f);
            }
            // The Budget row shows the saved budget (v5 behaviour 32).
            let saved = self.model.settings().budget.clone();
            let amount = cx.new(EditorView::field);
            let currency = cx.new(EditorView::field);
            if let Some(b) = &saved {
                let text = format!("{:.2}", b.amount);
                amount.update(cx, |f, cx| f.set_text(&text, cx));
                currency.update(cx, |f, cx| f.set_text(&b.currency, cx));
                self.budget_period = b.period;
            }
            self.budget_fields = Some((amount, currency));
        } else {
            self.budget_fields = None;
        }
        self.budget_problem = None;
        cx.notify();
    }

    /// Types the Budget row's amount and currency (checks; a person types).
    pub fn set_budget_text(&mut self, amount: &str, currency: &str, cx: &mut Context<Self>) {
        if let Some((a, c)) = self.budget_fields.clone() {
            a.update(cx, |f, cx| f.set_text(amount, cx));
            c.update(cx, |f, cx| f.set_text(currency, cx));
        }
        cx.notify();
    }

    /// Chooses Week or Month on the Budget row.
    pub fn set_budget_period(&mut self, period: BudgetPeriod, cx: &mut Context<Self>) {
        self.budget_period = period;
        cx.notify();
    }

    /// Why Apply on the Budget row saved nothing.
    pub fn budget_problem(&self) -> Option<&str> {
        self.budget_problem.as_deref()
    }

    /// Apply on the Budget row: checks the amount, currency and period as `cockpit_settings` does
    /// and saves the budget, or names what is wrong and saves nothing (v5 behaviour 32).
    pub fn apply_budget(&mut self, cx: &mut Context<Self>) {
        let Some((a, c)) = self.budget_fields.clone() else {
            return;
        };
        let amount = a.read(cx).state.buffer.text();
        let currency = c.read(cx).state.buffer.text();
        let budget = crate::cockpit_model::budget_amount(&amount)
            .and_then(|n| Budget::new(n, currency.trim(), self.budget_period.name()));
        match budget {
            Ok(b) => {
                self.budget_problem = None;
                self.model.set_budget(Some(b));
                cx.emit(CockpitEvent::Save(self.model.settings().clone()));
            }
            Err(e) => self.budget_problem = Some(e),
        }
        cx.notify();
    }

    /// Remove on the Budget row.
    pub fn remove_budget(&mut self, cx: &mut Context<Self>) {
        self.budget_problem = None;
        self.model.set_budget(None);
        if let Some((a, c)) = self.budget_fields.clone() {
            a.update(cx, |f, cx| f.set_text("", cx));
            c.update(cx, |f, cx| f.set_text("", cx));
        }
        cx.emit(CockpitEvent::Save(self.model.settings().clone()));
        cx.notify();
    }

    /// The Budget row: amount, currency, Week or Month, Apply and Remove (v5 behaviour 32).
    fn budget_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let field = |f: Entity<EditorView>, w: f32| {
            div()
                .w(px(w))
                .h(px(22.))
                .px_1()
                .border_1()
                .border_color(c(p.separator))
                .rounded(px(4.))
                .child(f)
        };
        let periods: Vec<_> = [BudgetPeriod::Week, BudgetPeriod::Month]
            .into_iter()
            .map(|b| {
                self.button(
                    format!("cockpit-budget-{}", b.name()),
                    if b == BudgetPeriod::Week {
                        t!("b2-cockpit-week")
                    } else {
                        t!("b2-cockpit-month")
                    },
                    b == self.budget_period,
                    cx,
                    move |this, cx| this.set_budget_period(b, cx),
                )
            })
            .collect();
        let saved = self.model.settings().budget.as_ref().map_or_else(
            || t!("b2-cockpit-no-budget"),
            |b| {
                let amount = format!("{:.2}", b.amount);
                if b.period == BudgetPeriod::Week {
                    t!(
                        "b2-cockpit-per-week-budget",
                        amount = amount,
                        currency = b.currency.as_str()
                    )
                } else {
                    t!(
                        "b2-cockpit-per-month-budget",
                        amount = amount,
                        currency = b.currency.as_str()
                    )
                }
            },
        );
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .text_color(c(p.ui_dim))
                    .child(t!("b2-cockpit-budget-title")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when_some(self.budget_fields.clone(), |d, (a, cur)| {
                        d.child(field(a, 90.)).child(field(cur, 50.))
                    })
                    .children(periods)
                    .child(self.button(
                        "cockpit-budget-apply".into(),
                        t!("b2-cockpit-apply"),
                        false,
                        cx,
                        |this, cx| this.apply_budget(cx),
                    ))
                    .child(self.button(
                        "cockpit-budget-remove".into(),
                        t!("b2-cockpit-remove"),
                        false,
                        cx,
                        |this, cx| this.remove_budget(cx),
                    ))
                    .semantics(
                        Semantics::new(Role::Group)
                            .name(t!("b2-cockpit-budget", saved = saved.as_str()))
                            .test_id("cockpit-budget"),
                    ),
            )
            .when_some(self.budget_problem.clone(), |d, e| {
                d.child(
                    div()
                        .id("cockpit-budget-problem")
                        .text_color(c(p.error_text))
                        .child(e.clone())
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(e)
                                .test_id("cockpit-budget-problem"),
                        ),
                )
            })
    }

    /// Moves a chosen tile one place up or down and saves the order (v4 behaviour 25).
    pub fn move_tile(&mut self, id: &str, up: bool, cx: &mut Context<Self>) {
        self.model.move_tile(id, up);
        cx.emit(CockpitEvent::Save(self.model.settings().clone()));
        cx.notify();
    }

    /// Chooses None, Min or Max for the threshold row `name`.
    pub fn set_threshold_bound(&mut self, name: &str, bound: Bound, cx: &mut Context<Self>) {
        self.model.set_threshold_bound(name, bound);
        cx.notify();
    }

    /// Types `text` into the number of the threshold row `name` (checks; a person types).
    pub fn set_threshold_text(&mut self, name: &str, text: &str, cx: &mut Context<Self>) {
        if let Some(f) = self.fields.get(name).cloned() {
            f.update(cx, |f, cx| f.set_text(text, cx));
        }
        cx.notify();
    }

    /// The cockpit as text in `format`; `None` before a computation (v4 behaviour 27).
    pub fn export_text(&self, format: Format) -> Option<String> {
        Some(self.export()?.text(format))
    }

    /// The tables of Export: the portfolio's when it is shown, else the cockpit's.
    fn export(&self) -> Option<ferris_idea_core::tickets::export::Export> {
        match &self.portfolio {
            Some(pf) => pf.export(),
            None => self.model.export(),
        }
    }

    /// Save as PDF…: asks for the file, then writes the same tables as a PDF (`SPEC-0352` v9
    /// behaviour 129).
    pub fn save_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        let chosen = cx.prompt_for_new_path(&home, Some("cockpit.pdf"));
        self.exporting = false;
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(target))) = chosen.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.save_pdf_to(&target, cx));
        })
        .detach();
        cx.notify();
    }

    /// Writes the export to `target` as a PDF through a rename and says so, or why not.
    pub fn save_pdf_to(&mut self, target: &Path, cx: &mut Context<Self>) {
        self.info = Some(
            match self
                .export()
                .map(|e| ferris_idea_core::tickets::pdf::pdf(&e))
            {
                Some(Ok(file)) => match ferris_idea_core::write_atomic(target, &file.bytes) {
                    Ok(()) => t!(
                        "b2-cockpit-saved-pdf",
                        pages = file.pages,
                        path = target.display().to_string()
                    ),
                    Err(e) => t!(
                        "b2-cockpit-write-failed",
                        path = target.display().to_string(),
                        why = e.to_string()
                    ),
                },
                Some(Err(e)) => t!("b2-cockpit-no-pdf", why = e.to_string()),
                None => t!("b2-cockpit-nothing"),
            },
        );
        cx.notify();
    }

    /// What the last export did.
    pub fn export_info(&self) -> Option<&str> {
        self.info.as_deref()
    }

    /// Copy as CSV or Markdown: the cockpit on the clipboard.
    pub fn copy_export(&mut self, format: Format, cx: &mut Context<Self>) {
        self.info = Some(match self.export_text(format) {
            Some(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                t!("b2-cockpit-copied", format = format_label(format))
            }
            None => t!("b2-cockpit-nothing"),
        });
        self.exporting = false;
        cx.notify();
    }

    /// Save as CSV or Markdown…: asks for the file in the system's save dialog, then writes it.
    pub fn save_export(&mut self, format: Format, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        let name = format!("cockpit.{}", format.extension());
        let chosen = cx.prompt_for_new_path(&home, Some(&name));
        self.exporting = false;
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(target))) = chosen.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.save_export_to(format, &target, cx));
        })
        .detach();
        cx.notify();
    }

    /// Writes the cockpit to `target` through a rename and says so.
    pub fn save_export_to(&mut self, format: Format, target: &Path, cx: &mut Context<Self>) {
        self.info = Some(match self.export_text(format) {
            Some(text) => match ferris_idea_core::write_atomic(target, text) {
                Ok(()) => t!(
                    "b2-cockpit-saved",
                    format = format_label(format),
                    path = target.display().to_string()
                ),
                Err(e) => t!(
                    "b2-cockpit-write-failed",
                    path = target.display().to_string(),
                    why = e.to_string()
                ),
            },
            None => t!("b2-cockpit-nothing"),
        });
        cx.notify();
    }

    /// Why Apply Thresholds saved nothing.
    pub fn threshold_problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Apply Thresholds: checks every row and saves them together, or names the wrong number and
    /// saves nothing (v4 behaviour 25).
    pub fn apply_thresholds(&mut self, cx: &mut Context<Self>) {
        let texts: Vec<(String, String)> = self
            .fields
            .iter()
            .map(|(n, f)| (n.clone(), f.read(cx).state.buffer.text()))
            .collect();
        for (name, text) in texts {
            self.model.set_threshold_text(&name, &text);
        }
        match self.model.apply_thresholds() {
            Ok(()) => {
                self.problem = None;
                cx.emit(CockpitEvent::Save(self.model.settings().clone()));
            }
            Err(e) => self.problem = Some(e),
        }
        cx.notify();
    }

    /// Shows or hides a tile in Customize and saves the choice.
    pub fn toggle_tile(&mut self, id: &str, cx: &mut Context<Self>) {
        self.model.toggle_tile(id);
        cx.emit(CockpitEvent::Save(self.model.settings().clone()));
        cx.notify();
    }

    /// Sets the period in Customize and saves the choice.
    pub fn set_period(&mut self, days: u32, cx: &mut Context<Self>) {
        self.model.set_period(days);
        cx.emit(CockpitEvent::Save(self.model.settings().clone()));
        cx.notify();
    }

    fn button(
        &self,
        id: String,
        title: String,
        on: bool,
        cx: &mut Context<Self>,
        click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        div()
            .id(gpui::SharedString::from(id.clone()))
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(title.clone())
            .semantics(
                Semantics::new(Role::Button)
                    .name(title)
                    .test_id(id)
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                click(this, cx);
            }))
    }

    fn tile(&self, i: usize, t: &TileView, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let on = self.model.selected_index() == Some(i);
        let warn = c(p.status_text(Status::Warning));
        let bars = sparkline(&t.series);
        div()
            .id(("cockpit-tile", i))
            .w(px(210.))
            .h(px(118.))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(c(if on { p.focus } else { p.separator }))
            .bg(c(p.popup))
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(tile_title(&t.id, &t.title)),
            )
            .child(
                match t
                    .main
                    .as_ref()
                    .map(|was| main_value(&t.id, &t.raw["values"]).unwrap_or_else(|| was.clone()))
                {
                    Some(v) => div()
                        .text_color(c(p.ui_text))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(v),
                    None => div().text_color(c(p.ui_dim)).whitespace_normal().child(t!(
                        "b2-cockpit-not-enough-why",
                        why = crate::crate_words::said(t.reason.as_deref().unwrap_or_default())
                    )),
                },
            )
            .when(!bars.is_empty(), |d| {
                d.child(
                    div()
                        .id(("cockpit-sparkline", i))
                        .h(px(22.))
                        .flex()
                        .items_end()
                        .gap(px(2.))
                        .children(bars.into_iter().map(move |b| {
                            let h = b.map_or(2.0, |v| 3.0 + v * 19.0);
                            div().w(px(6.)).h(px(h)).bg(c(if b.is_some() {
                                p.accent
                            } else {
                                p.separator
                            }))
                        })),
                )
            })
            .children(
                t.hints
                    .iter()
                    .map(move |h| div().text_color(warn).whitespace_normal().child(h.clone())),
            )
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(t.label())
                    .test_id(format!("cockpit-tile-{}", t.id))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.select(i, cx);
            }))
    }

    /// The selected tile's values, definition and sources as plain text (behaviour 21).
    fn detail(&self) -> impl IntoElement + use<> {
        let p = Palette::current();
        let Some(t) = self.model.selected_tile() else {
            return div().id("cockpit-detail");
        };
        div()
            .id("cockpit-detail")
            .w(px(320.))
            .flex_none()
            .h_full()
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .gap_1()
            .overflow_y_scroll()
            .border_l_1()
            .border_color(c(p.separator))
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tile_title(&t.id, &t.title)),
            )
            .children(detail(t).into_iter().map(move |(head, lines)| {
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .pt_1()
                            .text_color(c(p.ui_dim))
                            .child(heading_words(head)),
                    )
                    .children(
                        lines
                            .into_iter()
                            .map(|l| div().whitespace_normal().child(l)),
                    )
            }))
            .semantics(
                Semantics::new(Role::Group)
                    .name(tile_title(&t.id, &t.title))
                    .test_id("cockpit-detail"),
            )
    }

    /// The row of Export ▾: Copy and Save as CSV or Markdown (v4 behaviour 27), Save as PDF…
    /// (`SPEC-0352` v9 behaviour 129).
    fn export_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut entries: Vec<_> = [
            (
                "cockpit-export-copy-csv",
                t!("b2-cockpit-copy-csv"),
                Format::Csv,
                false,
            ),
            (
                "cockpit-export-copy-markdown",
                t!("b2-cockpit-copy-markdown"),
                Format::Markdown,
                false,
            ),
            (
                "cockpit-export-save-csv",
                t!("b2-cockpit-save-csv"),
                Format::Csv,
                true,
            ),
            (
                "cockpit-export-save-markdown",
                t!("b2-cockpit-save-markdown"),
                Format::Markdown,
                true,
            ),
        ]
        .into_iter()
        .map(|(id, title, format, save)| {
            let b = self.button(id.into(), title, false, cx, move |this, cx| {
                if !save {
                    this.copy_export(format, cx);
                }
            });
            if save {
                b.on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.save_export(format, window, cx);
                }))
            } else {
                b
            }
        })
        .collect();
        entries.push(
            self.button(
                "cockpit-export-save-pdf".into(),
                t!("b2-cockpit-save-pdf"),
                false,
                cx,
                |_, _| {},
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                this.save_pdf(window, cx);
            })),
        );
        div()
            .flex_none()
            .px_2()
            .pb_1()
            .flex()
            .gap_1()
            .children(entries)
    }

    /// The order of the chosen tiles with ↑ and ↓ (v4 behaviour 25).
    fn order(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let chosen = self.model.chosen();
        let last = chosen.len().saturating_sub(1);
        let items: Vec<_> = chosen
            .iter()
            .enumerate()
            .map(|(at, id)| {
                let title = TILES
                    .iter()
                    .find(|t| t.0 == id)
                    .map_or(id.as_str(), |t| t.1);
                let title = tile_title(id, title);
                let (up, down) = (id.clone(), id.clone());
                div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .px_1()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(c(p.separator))
                    .child(title.clone())
                    .when(at > 0, |d| {
                        d.child(self.button(
                            format!("cockpit-up-{id}"),
                            "↑".into(),
                            false,
                            cx,
                            move |this, cx| this.move_tile(&up, true, cx),
                        ))
                    })
                    .when(at < last, |d| {
                        d.child(self.button(
                            format!("cockpit-down-{id}"),
                            "↓".into(),
                            false,
                            cx,
                            move |this, cx| this.move_tile(&down, false, cx),
                        ))
                    })
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(t!(
                                "b2-cockpit-place",
                                title = title.as_str(),
                                at = at + 1,
                                of = last + 1
                            ))
                            .test_id(format!("cockpit-order-{id}")),
                    )
            })
            .collect();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(div().text_color(c(p.ui_dim)).child(t!("b2-cockpit-order")))
            .children(items)
            .semantics(
                Semantics::new(Role::List)
                    .name(t!("b2-cockpit-order"))
                    .test_id("cockpit-order"),
            )
    }

    /// The threshold rows of the chosen tiles and Apply Thresholds (v4 behaviour 25).
    fn thresholds(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let rows: Vec<_> = self
            .model
            .threshold_rows()
            .into_iter()
            .map(|(name, d)| (name.to_owned(), d.bound))
            .collect();
        let lines: Vec<_> = rows
            .into_iter()
            .map(|(name, bound)| {
                let bounds: Vec<_> = Bound::ALL
                    .iter()
                    .map(|&b| {
                        let n = name.clone();
                        self.button(
                            format!("cockpit-bound-{name}-{}", b.label().to_lowercase()),
                            b.words(),
                            b == bound,
                            cx,
                            move |this, cx| this.set_threshold_bound(&n, b, cx),
                        )
                    })
                    .collect();
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(230.)).flex_none().child(name.clone()))
                    .children(bounds)
                    .when_some(self.fields.get(&name).cloned(), |d, f| {
                        d.child(
                            div()
                                .w(px(90.))
                                .h(px(22.))
                                .px_1()
                                .border_1()
                                .border_color(c(p.separator))
                                .rounded(px(4.))
                                .opacity(if bound == Bound::None { 0.5 } else { 1. })
                                .child(f),
                        )
                    })
                    .semantics(
                        Semantics::new(Role::Group)
                            .name(t!(
                                "b2-cockpit-threshold-on",
                                name = name.as_str(),
                                bound = bound.words()
                            ))
                            .test_id(format!("cockpit-threshold-{name}")),
                    )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .text_color(c(p.ui_dim))
                    .child(t!("b2-cockpit-thresholds")),
            )
            .children(lines)
            .child(div().flex().items_center().gap_1().child(self.button(
                "cockpit-apply-thresholds".into(),
                t!("b2-cockpit-apply-thresholds"),
                false,
                cx,
                |this, cx| this.apply_thresholds(cx),
            )))
            .when_some(self.problem.clone(), |d, e| {
                d.child(
                    div()
                        .id("cockpit-threshold-problem")
                        .text_color(c(p.error_text))
                        .child(e.clone())
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(e)
                                .test_id("cockpit-threshold-problem"),
                        ),
                )
            })
    }

    /// Customize: the tiles to show, their order, the period and the thresholds (behaviour 21,
    /// v4 behaviour 25).
    fn customize(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let chosen = self.model.chosen();
        let period = self.model.period_days();
        let tiles: Vec<_> = TILES
            .iter()
            .map(|(id, title)| {
                let on = chosen.iter().any(|t| t == id);
                let id = *id;
                self.button(
                    format!("cockpit-choose-{id}"),
                    format!("{} {}", if on { "☑" } else { "☐" }, tile_title(id, title)),
                    on,
                    cx,
                    move |this, cx| this.toggle_tile(id, cx),
                )
            })
            .collect();
        let periods: Vec<_> = PERIODS
            .iter()
            .map(|&d| {
                self.button(
                    format!("cockpit-period-{d}"),
                    t!("b2-cockpit-days", n = d),
                    d == period,
                    cx,
                    move |this, cx| this.set_period(d, cx),
                )
            })
            .collect();
        div()
            .id("cockpit-customize-panel")
            .flex_none()
            .max_h(px(340.))
            .overflow_y_scroll()
            .px_2()
            .py_1()
            .flex()
            .flex_col()
            .gap_1()
            .border_b_1()
            .border_color(c(p.separator))
            .child(div().flex().flex_wrap().gap_1().children(tiles))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(div().text_color(c(p.ui_dim)).child(t!("b2-cockpit-period")))
                    .children(periods),
            )
            .child(self.order(cx))
            .child(self.thresholds(cx))
            .child(self.budget_row(cx))
            .semantics(
                Semantics::new(Role::Group)
                    .name(t!("b2-cockpit-customize"))
                    .test_id("cockpit-customize-panel"),
            )
    }
}

impl Render for CockpitToolView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let tiles: Vec<TileView> = self.model.tiles().to_vec();
        let customizing = self.model.customizing();
        let refresh = self
            .button(
                REFRESH.name.into(),
                crate::tips::title(&REFRESH),
                false,
                cx,
                |_, cx| cx.emit(CockpitEvent::Refresh(true)),
            )
            .tip(&REFRESH);
        let customize = self
            .button(
                CUSTOMIZE.name.into(),
                crate::tips::title(&CUSTOMIZE),
                customizing,
                cx,
                move |this, cx| this.set_customizing(!customizing, cx),
            )
            .tip(&CUSTOMIZE);
        let exporting = self.exporting;
        let export = self
            .button(
                EXPORT.name.into(),
                crate::tips::title(&EXPORT),
                exporting,
                cx,
                move |this, cx| {
                    this.exporting = !exporting;
                    cx.notify();
                },
            )
            .tip(&EXPORT);
        let listing = self.register.is_some();
        let register = self
            .button(
                REGISTER.name.into(),
                crate::tips::title(&REGISTER),
                listing,
                cx,
                move |this, cx| this.show_register(!listing, cx),
            )
            .tip(&REGISTER);
        let showing = self.portfolio.is_some();
        let portfolio = self
            .button(
                PORTFOLIO.name.into(),
                crate::tips::title(&PORTFOLIO),
                showing,
                cx,
                move |this, cx| this.show_portfolio(!showing, cx),
            )
            .tip(&PORTFOLIO);
        let message = if !self.model.computed() {
            Some(t!("b2-cockpit-computing"))
        } else {
            self.model.error().map(crate::crate_words::said)
        };
        let grid: Vec<_> = tiles
            .iter()
            .enumerate()
            .map(|(i, t)| self.tile(i, t, cx))
            .collect();
        div()
            .id("cockpit-tool-window")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(c(p.island))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(refresh)
                    .child(customize)
                    .child(portfolio)
                    .child(register)
                    .child(export),
            )
            .when(self.exporting, |d| d.child(self.export_row(cx)))
            .when_some(self.info.clone(), |d, line| {
                d.child(
                    div()
                        .id("cockpit-export-info")
                        .flex_none()
                        .px_3()
                        .text_color(c(p.ui_dim))
                        .child(line),
                )
            })
            .when(customizing, |d| d.child(self.customize(cx)))
            .when(showing, |d| d.child(self.portfolio_table(cx)))
            .when(listing, |d| d.child(self.register_table(cx)))
            .when(!showing && !listing, |d| {
                d.when_some(message, |d, text| {
                    d.child(
                        div()
                            .id("cockpit-message")
                            .flex_none()
                            .px_3()
                            .py_1()
                            .text_color(c(p.ui_dim))
                            .child(text),
                    )
                })
            })
            .when(!showing && !listing, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .child(
                            div()
                                .id("cockpit-grid")
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .p_2()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .overflow_y_scroll()
                                .children(grid)
                                .semantics(
                                    Semantics::new(Role::List)
                                        .name(t!("b2-cockpit-tiles"))
                                        .test_id("cockpit-grid"),
                                ),
                        )
                        .child(self.detail()),
                )
            })
    }
}

fn format_label(format: Format) -> &'static str {
    match format {
        Format::Csv => "CSV",
        Format::Markdown => "Markdown", // not-shown: the name of a format
    }
}
