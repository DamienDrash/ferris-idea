//! `board_export` (`SPEC-0352` v6 behaviour 89, `SPEC-0351` v4 behaviour 27): a board of this
//! workspace's tickets or the project cockpit as CSV or Markdown text. It reads without a right
//! and writes nothing; ticket text stays untrusted data.

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use ferris_idea_core::tickets::export::{self as ex, Export, Format};
use ferris_idea_core::tickets::{UNTRUSTED, board, cfd, plan_boards as pb, todo};

use super::boards::PlanBoardArgs;
use super::invalid;
use crate::effects::{Dry, ToolEffect, tool};
use crate::{IdeServer, json_result};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("board_export", &[], Dry::None, &[], &[]),
];

/// The group of each of this module's tools (`SPEC-0006` behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] =
    &[("board_export", crate::groups::Group::Ide)];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] =
    &[("board_export", &[crate::untrusted::Source::Records])];

/// The boards `board_export` knows.
const BOARDS: [&str; 12] = [
    "list",
    "kanban",
    "scrum",
    "gantt",
    "eisenhower",
    "flow",
    "cockpit",
    "todo",
    "scrumban",
    "lean",
    "roadmap",
    "portfolio",
];

/// Arguments of `board_export`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardExportArgs {
    pub board: String,
    pub format: String,
    pub today: Option<String>,
    pub iteration: Option<String>,
    pub days: Option<u32>,
    #[serde(default)]
    pub kind: Vec<String>,
    pub assignee: Option<String>,
    pub label: Option<String>,
    pub query: Option<String>,
    pub show_closed: Option<bool>,
}

/// The text of a tool's JSON answer.
fn answer_of(r: &CallToolResult) -> Value {
    r.content
        .first()
        .and_then(|c| c.as_text())
        .and_then(|t| serde_json::from_str(&t.text).ok())
        .unwrap_or(Value::Null)
}

#[tool_router(router = board_export_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "A board of this workspace's tickets or the project cockpit as text (SPEC-0352 v6): `board` list, kanban, scrum, gantt, eisenhower, flow, todo, scrumban, lean, roadmap, cockpit or portfolio (this workspace's row only); `format` csv, markdown (text escaped) or pdf. Filters, `today`, `iteration`, `days` as the board tools. Answers `text`, `rows`; writes nothing. Needs no right. csv: RFC 4180, formulas guarded with '. pdf: SPEC-0352 v9: A4 text pages without scripts, links or forms, answered as `pdf_base64` with `pages` and `bytes`, at most 500 pages."
    )]
    async fn board_export(
        &self,
        Parameters(args): Parameters<BoardExportArgs>,
    ) -> Result<CallToolResult, McpError> {
        // PDF is a file, not text (SPEC-0352 v9 behaviour 132).
        let pdf = args.format == "pdf";
        let format = if pdf {
            Format::Markdown
        } else {
            Format::from_name(&args.format).ok_or_else(|| {
                invalid(format!(
                    "`{}` is no format; csv, markdown or pdf",
                    args.format
                ))
            })?
        };
        if !BOARDS.contains(&args.board.as_str()) {
            return Err(invalid(format!(
                "`{}` is no board; one of {}",
                args.board,
                BOARDS.join(", ")
            )));
        }
        let mut export = Export::default();
        if args.board == "portfolio" {
            // Only this workspace's row (SPEC-0351 v6 behaviours 40, 41).
            let call = crate::cockpit::portfolio::PortfolioArgs::default();
            let answer = answer_of(&self.portfolio(Parameters(call)).await?);
            export.title = "Portfolio".into();
            export.tables = ex::portfolio_tables(&answer);
        } else if args.board == "cockpit" {
            let call = crate::cockpit::ProjectCockpitArgs {
                as_of: None,
                period_days: None,
                tiles: Vec::new(),
                deploy_tags: None,
                series: Some(true),
                refresh: None,
            };
            let answer = answer_of(&self.project_cockpit(Parameters(call)).await?);
            export.title = "Project cockpit".into();
            export
                .context
                .push(("period".into(), format!("{} days", answer["period_days"])));
            export.tables = ex::cockpit_tables(&answer);
        } else {
            let plan = PlanBoardArgs {
                today: args.today.clone(),
                iteration: args.iteration.clone(),
                kind: args.kind.clone(),
                assignee: args.assignee.clone(),
                label: args.label.clone(),
                query: args.query.clone(),
                show_closed: args.show_closed,
                ..PlanBoardArgs::default()
            };
            let (store, loaded, _, today, settings) = self.plan_board_input(&plan)?;
            let show_closed = args.show_closed.unwrap_or(false);
            let all = self.shown(&loaded, &plan)?;
            let shown: Vec<_> = all
                .iter()
                .copied()
                .filter(|t| show_closed || t.item.state.is_open())
                .collect();
            export.title = format!("Tickets — {}", args.board);
            export.context = vec![
                ("store".into(), store.kind().name().to_owned()),
                ("day".into(), today.to_string()),
            ];
            if let Some(q) = args.query.as_deref().filter(|q| !q.trim().is_empty()) {
                export.context.push(("filter".into(), q.to_owned()));
            }
            export.tables = match args.board.as_str() {
                "list" => ex::list_tables(&shown),
                "kanban" => ex::kanban_tables(&board::board(
                    &loaded.tickets,
                    &shown,
                    show_closed,
                    &settings,
                )),
                "scrum" => ex::scrum_tables(
                    &pb::scrum(&loaded, &all, args.iteration.as_deref(), today, show_closed)
                        .map_err(invalid)?,
                ),
                "gantt" => {
                    let ids: std::collections::BTreeSet<&str> =
                        all.iter().map(|t| t.item.id.as_str()).collect();
                    ex::gantt_tables(&pb::schedule(&loaded, today), |t| {
                        ids.contains(t.item.id.as_str())
                    })
                }
                "roadmap" => ex::roadmap_tables(&ferris_idea_core::tickets::roadmap::roadmap(
                    &loaded,
                    &all,
                    today,
                    show_closed,
                )),
                "lean" => {
                    let (lo, hi) = ferris_idea_core::tickets::lean::DAYS_BOUNDS;
                    let days = args.days.unwrap_or(settings.lean_days);
                    if !(lo..=hi).contains(&days) {
                        return Err(invalid(format!("`days` is {lo} to {hi}, not {days}")));
                    }
                    ex::lean_tables(&ferris_idea_core::tickets::lean::lean(&all, today, days))
                }
                "scrumban" => ex::scrumban_tables(
                    &ferris_idea_core::tickets::scrumban::scrumban(
                        &loaded,
                        &shown,
                        args.iteration.as_deref(),
                        false,
                        show_closed,
                        &settings,
                        today,
                    )
                    .map_err(invalid)?,
                ),
                "eisenhower" => ex::matrix_tables(&pb::matrix(&shown, today, settings.urgent_days)),
                "todo" => ex::todo_tables(
                    &todo::todo(&all, today, show_closed),
                    &pb::schedule(&loaded, today),
                ),
                _ => {
                    let (lo, hi) = cfd::DAYS_BOUNDS;
                    let days = args.days.unwrap_or(settings.flow_days);
                    if !(lo..=hi).contains(&days) {
                        return Err(invalid(format!("`days` is {lo} to {hi}, not {days}")));
                    }
                    ex::flow_tables(&cfd::cfd(&all, today, days, show_closed))
                }
            };
        }
        if pdf {
            let file = ferris_idea_core::tickets::pdf::pdf(&export).map_err(invalid)?;
            return json_result(json!({
                "board": args.board,
                "format": "pdf",
                "rows": export.rows(),
                "pages": file.pages,
                "bytes": file.bytes.len(),
                "unshown_characters": file.unshown,
                "pdf_base64": ferris_idea_core::tickets::pdf::base64(&file.bytes),
                "untrusted_data": UNTRUSTED,
            }));
        }
        json_result(json!({
            "board": args.board,
            "format": format.name(),
            "rows": export.rows(),
            "text": export.text(format),
            "untrusted_data": UNTRUSTED,
        }))
    }
}
