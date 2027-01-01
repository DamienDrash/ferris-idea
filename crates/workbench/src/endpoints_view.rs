//! The Endpoints tool window (`SPEC-0103`): the HTTP endpoints declared in the project's code; Enter
//! opens the declaration, a preview below the list shows the request of the selected row (v7
//! behaviour 10), and "Generate Request" writes that same request into
//! `.ferris-idea/generated-requests.http`.

use ferris_idea_i18n::t;
use std::path::{Path, PathBuf};

use ferris_idea_languages::endpoint_request::{GeneratedRequest, RequestSources};
use ferris_idea_languages::endpoints::{Endpoint, EndpointKind, project_endpoints};
use gpui::{Context, EventEmitter, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use crate::palette::Palette;
use crate::tips::Tipped;
use crate::workbench_view::c;

/// The height of a row of the list.
const ROW_HEIGHT: f32 = 22.;
/// The height of the request preview below the list (its title and eight lines).
const PREVIEW_HEIGHT: f32 = 170.;

/// The file generated requests are added to, workspace-relative.
pub const GENERATED_REQUESTS: &str = ".ferris-idea/generated-requests.http";

/// What the window asks the workbench to do.
pub enum EndpointsEvent {
    /// Hide the window.
    Hide,
    /// Open this file at this 0-based line.
    Open(PathBuf, usize),
}

/// The window.
pub struct EndpointsView {
    root: PathBuf,
    list: Vec<Endpoint>,
    /// The request of each row, read with the scan (`None` for a client row).
    requests: Vec<Option<GeneratedRequest>>,
    selected: usize,
    loading: bool,
    focus: FocusHandle,
    /// The list's scroll position: ↑ and ↓ keep the selected row in view, also when the preview
    /// below leaves the list only a few rows (v7 behaviour 10).
    scroll: gpui::ScrollHandle,
}

impl EventEmitter<EndpointsEvent> for EndpointsView {}

pub use ferris_idea_languages::endpoints::request_text;

impl EndpointsView {
    /// A window for the workspace at `root`; scans it in the background.
    pub fn new(root: &Path, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            root: root.to_path_buf(),
            list: Vec::new(),
            requests: Vec::new(),
            selected: 0,
            loading: false,
            focus: cx.focus_handle(),
            scroll: gpui::ScrollHandle::new(),
        };
        view.reload(cx);
        view
    }

    /// Focus handle.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Scans the project again (behaviour 1).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        cx.notify();
        let root = self.root.clone();
        // Only the project's own sources (SPEC-0103 v2 behaviour 5).
        let task = cx.background_executor().spawn(async move {
            let list = project_endpoints(&root);
            // The requests with the scan, so the preview follows the selection at once.
            let mut sources = RequestSources::new(&root);
            let requests = list.iter().map(|e| sources.request(e)).collect::<Vec<_>>();
            (list, requests)
        });
        cx.spawn(async move |this, cx| {
            let (list, requests) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.list = list;
                this.requests = requests;
                this.loading = false;
                this.selected = this.selected.min(this.list.len().saturating_sub(1));
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether a scan is running.
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// The rows as `METHODS path handler` (for tests): several methods joined with `|`, none for
    /// a mapping without a method, a client row marked ` (client)` (`SPEC-0103` v4 behaviour 7).
    pub fn texts(&self) -> Vec<String> {
        self.list.iter().map(Endpoint::row_text).collect()
    }

    /// Selects the endpoint whose text starts with `prefix` (for tests).
    pub fn select_text(&mut self, prefix: &str) -> bool {
        match self.texts().iter().position(|t| t.starts_with(prefix)) {
            Some(i) => {
                self.selected = i;
                true
            }
            None => false,
        }
    }

    /// The request of the selected row as the preview shows it and Generate Request writes it
    /// (`SPEC-0103` v7 behaviour 10); `None` for a client row or an empty list.
    pub fn preview_text(&self) -> Option<String> {
        self.requests
            .get(self.selected)
            .and_then(Option::as_ref)
            .map(GeneratedRequest::text)
    }

    /// Opens the selected endpoint's declaration (Enter, double click; behaviour 2).
    pub fn open_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(e) = self.list.get(self.selected) {
            cx.emit(EndpointsEvent::Open(self.root.join(&e.file), e.line));
        }
    }

    /// Adds a request for the selected endpoint to the generated requests file and opens it there
    /// (behaviour 3). A client row has none: another service serves its path (v4 behaviour 7).
    pub fn generate_request(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(e) = self.list.get(self.selected) else {
            return Err(t!("e3-endpoint-none-selected"));
        };
        // The request the preview shows, else read now (a row scanned before the requests).
        let shown = self.requests.get(self.selected).cloned().flatten();
        let Some(request) = shown
            .map(|r| r.text())
            .or_else(|| request_text(&self.root, e))
        else {
            return Err(t!("e3-endpoint-client-interface"));
        };
        let file = self.root.join(GENERATED_REQUESTS);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut text = std::fs::read_to_string(&file).unwrap_or_default();
        if !text.is_empty() && !text.ends_with("\n\n") {
            text.push('\n');
        }
        let line = text.lines().count();
        text.push_str(&request);
        std::fs::write(&file, &text).map_err(|e| e.to_string())?;
        cx.emit(EndpointsEvent::Open(file, line + 1));
        Ok(())
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let n = self.list.len();
        // The first and the last endpoint (`SPEC-0275` v19 behaviour 47).
        if let Some(to) = crate::list_nav::edge(&event.keystroke, n) {
            self.selected = to;
            self.scroll.scroll_to_item(to);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match event.keystroke.key.as_str() {
            "down" if n > 0 => self.selected = (self.selected + 1).min(n - 1),
            "up" => self.selected = self.selected.saturating_sub(1),
            "enter" => self.open_selected(cx),
            "escape" => cx.emit(EndpointsEvent::Hide),
            _ => return,
        }
        // The rows are the list's children, so the selected one is scrolled into view.
        self.scroll.scroll_to_item(self.selected);
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for EndpointsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let selected = self.selected;
        let rows = self.list.clone();
        let preview = self.preview_text();
        let rows_empty = self.list.is_empty();
        let client_selected = self
            .list
            .get(selected)
            .is_some_and(|e| e.kind == EndpointKind::Client);
        div()
            .id("endpoints-panel")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    // The shared tool window header (SPEC-0061 v6 behaviour 33).
                    .map(crate::metrics::panel_header)
                    .child(crate::metrics::panel_title(t!("e3-endpoints-title")))
                    .child(div().text_color(c(p.ui_muted)).child(if self.loading {
                        t!("e3-endpoints-scanning")
                    } else {
                        t!("e3-endpoints-count", n = rows.len())
                    }))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("endpoints-request")
                            .px_2()
                            .py(px(2.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(c(p.separator))
                            .hover(|s| s.bg(c(p.tree_hover)))
                            .child(t!("e3-endpoints-generate"))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                let _ = this.generate_request(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("endpoints-reload")
                            .tip(crate::tips::declared!(
                                OTHER_TOOL_WINDOWS,
                                "endpoints-reload"
                            ))
                            .p(px(2.))
                            .rounded(px(4.))
                            .hover(|s| s.bg(c(p.tree_hover)))
                            .child(crate::icon_images::icon("general/refresh"))
                            .on_click(
                                cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.reload(cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("endpoints-list")
                    .flex_1()
                    // At least three rows beside the preview.
                    .min_h(px(3. * ROW_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .border_t_1()
                    .border_color(c(p.separator))
                    .px_1()
                    .when(rows.is_empty() && !self.loading, |d| {
                        d.child(
                            div()
                                .px_3()
                                .py_2()
                                .text_color(c(p.ui_muted))
                                .child(t!("e3-endpoints-none")),
                        )
                    })
                    .children(rows.into_iter().enumerate().map(|(i, e)| {
                        let on = i == selected;
                        let file = format!(
                            "{}:{}",
                            e.file
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                            e.line + 1
                        );
                        div()
                            .id(("endpoint", i))
                            .h(px(ROW_HEIGHT))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .rounded(px(4.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .when(on, |d| d.bg(c(p.tree_selection)))
                            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            // Every method of the mapping in one row, nothing for a mapping
                            // without a method (SPEC-0103 v4 behaviour 7).
                            .child(
                                div()
                                    .min_w(px(64.))
                                    .flex_none()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(e.method_label()),
                            )
                            .child(div().flex_none().child(e.path.clone()))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(c(p.ui_muted))
                                    .child(e.handler.clone()),
                            )
                            .when(e.kind == EndpointKind::Client, |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .px_1()
                                        .rounded(px(3.))
                                        .border_1()
                                        .border_color(c(p.separator))
                                        .text_color(c(p.ui_muted))
                                        .child(t!("e3-endpoints-client")),
                                )
                            })
                            .child(div().flex_1())
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(c(p.ui_dim))
                                    .child(format!("{} · {file}", e.framework)),
                            )
                            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                this.selected = i;
                                if ev.click_count() > 1 {
                                    this.open_selected(cx);
                                }
                                cx.notify();
                            }))
                    })),
            )
            // The request of the selected row below the list (v7 behaviour 10, OBS-0037 EP8).
            .when(!rows_empty, |d| {
                d.child(
                    div()
                        .id("endpoints-preview")
                        // A fixed height, as the reference's pane below the list: the list keeps
                        // its rows when the selection moves to a request with or without a body,
                        // and a longer request scrolls inside. In a low window the preview yields
                        // first, down to its title and two lines.
                        .h(px(PREVIEW_HEIGHT))
                        .flex_shrink_1()
                        .min_h(px(58.))
                        .flex()
                        .flex_col()
                        .border_t_1()
                        .border_color(c(p.separator))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .h(px(26.))
                                .child(
                                    div()
                                        .text_color(c(p.ui_muted))
                                        .child(t!("e3-endpoints-http")),
                                )
                                .child(div().flex_1())
                                .when(preview.is_some(), |d| {
                                    d.child(
                                        div()
                                            .id("endpoints-preview-open")
                                            .px_2()
                                            .rounded(px(4.))
                                            .text_color(c(p.link))
                                            .hover(|s| s.bg(c(p.tree_hover)))
                                            .child(t!("e3-endpoints-open"))
                                            .on_click(cx.listener(
                                                |this, _: &gpui::ClickEvent, _, cx| {
                                                    let _ = this.generate_request(cx);
                                                },
                                            )),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .id("endpoints-preview-text")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .px_3()
                                .pb_2()
                                .bg(gpui::rgb(p.background))
                                .text_color(gpui::rgb(p.text))
                                .font_family(crate::fonts::editor_family())
                                .text_size(px(12.))
                                .children(match &preview {
                                    Some(text) => text
                                        .lines()
                                        .map(|l| div().min_h(px(16.)).child(l.to_owned()))
                                        .collect::<Vec<_>>(),
                                    None => vec![div().text_color(c(p.ui_muted)).child(
                                        if client_selected {
                                            t!("e3-endpoint-client-interface")
                                        } else {
                                            t!("e3-endpoints-select")
                                        },
                                    )],
                                }),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_for_an_endpoint() {
        let mut e = Endpoint {
            framework: "FastAPI",
            kind: EndpointKind::Server,
            methods: Vec::new(),
            path: "/users/{uid}".into(),
            handler: "read_user".into(),
            file: PathBuf::from("users.py"),
            line: 3,
        };
        assert_eq!(
            request_text(Path::new("/nonexistent"), &e).as_deref(),
            Some("### read_user\nGET http://localhost:8000/users/{{uid}}\n")
        );
        // Several methods: the first; a client row: none (SPEC-0103 v4 behaviour 7).
        e.methods = vec!["POST".into(), "PUT".into()];
        assert_eq!(
            request_text(Path::new("/nonexistent"), &e).as_deref(),
            Some("### read_user\nPOST http://localhost:8000/users/{{uid}}\n")
        );
        e.kind = EndpointKind::Client;
        assert_eq!(request_text(Path::new("/nonexistent"), &e), None);
    }
}
