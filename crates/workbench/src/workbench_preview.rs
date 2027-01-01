//! The preview beside the code in the window (`SPEC-0394` behaviours 3 to 7): which view each kind of
//! file has, the panes of the editor groups, the line between code and preview, and the keyboard.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ferris_idea_core::{PreviewSettings, PreviewView};
use ferris_idea_i18n::t;
use ferris_idea_preview::kind::PreviewKind;
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Entity, FocusHandle, Pixels, StyleRefinement,
    Window, div, prelude::*, px,
};

use super::{WorkbenchView, c};
use crate::editor_layout::{GroupId, RATIOS};
use crate::palette::Palette;
use crate::preview_pane::{PictureRule, PreviewEvent, PreviewPane};
use crate::semantics::{Annotated, Role, Semantics};

/// A group narrower than this shows the preview below the code (behaviour 3).
const BESIDE: f32 = 800.;
/// The line between code and preview.
const DIVIDER: f32 = 6.;

/// The actions of the three views.
pub(super) const VIEWS: [(&str, PreviewView); 3] = [
    ("FerrisIDEA.ViewCode", PreviewView::Code),
    ("FerrisIDEA.ViewSplit", PreviewView::Split),
    ("FerrisIDEA.ViewPreview", PreviewView::Preview),
];

/// The view chosen for files of `kind`; `None` for a picture, which has no code to choose.
fn chosen(s: &mut PreviewSettings, kind: PreviewKind) -> Option<&mut PreviewView> {
    match kind {
        PreviewKind::Markdown => Some(&mut s.markdown),
        PreviewKind::Json { .. } => Some(&mut s.json),
        PreviewKind::Csv { .. } => Some(&mut s.csv),
        PreviewKind::Svg => Some(&mut s.svg),
        PreviewKind::Picture => None,
    }
}

/// The panes of the window.
pub(super) struct Previews {
    panes: HashMap<(GroupId, PathBuf), (Entity<PreviewPane>, gpui::Subscription)>,
    /// The code's share of a divided view.
    ratio: f32,
    /// Where each group's code and preview were drawn last.
    places: Rc<RefCell<HashMap<GroupId, Bounds<Pixels>>>>,
    /// The menu of the button in the top bar is open, and its highlighted row.
    pub(super) menu: Option<usize>,
}

impl Default for Previews {
    fn default() -> Self {
        Self {
            panes: HashMap::new(),
            ratio: 0.5,
            places: Rc::default(),
            menu: None,
        }
    }
}

/// Drags the line between code and preview of a group.
#[derive(Clone)]
struct Divide(GroupId);

impl Render for Divide {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl WorkbenchView {
    /// How the file at `path` is shown; `None` for one without a preview.
    pub fn preview_view(&self, path: &Path, cx: &App) -> Option<PreviewView> {
        let mut now = cx
            .try_global::<crate::appearance::CurrentIdeSettings>()
            .map(|s| s.0.preview)
            .unwrap_or_default();
        let kind = PreviewKind::of(path)?;
        if !kind.has_code() {
            // One that is open as text, as its name does not say what it is, stays that.
            let as_text = self.any_view(path).is_some();
            return (!as_text).then_some(PreviewView::Preview);
        }
        if !super::show_as::previews_on(cx) {
            return None;
        }
        chosen(&mut now, kind).copied()
    }

    /// The pane of the file in front of group `gid`, when its view shows one.
    fn pane_of(&self, gid: GroupId, cx: &App) -> Option<(&Entity<PreviewPane>, PreviewView)> {
        let path = self.group_tabs(gid)?.active_path()?;
        let view = self.preview_view(path, cx)?;
        let (pane, _) = self.previews.panes.get(&(gid, path.clone()))?;
        (view != PreviewView::Code).then_some((pane, view))
    }

    /// The pane of the file in front.
    pub fn preview_pane(&self, cx: &App) -> Option<&Entity<PreviewPane>> {
        self.pane_of(self.focused_group, cx).map(|(pane, _)| pane)
    }

    /// The keyboard focus of a preview that stands alone, where the code would have it.
    pub(super) fn preview_alone(&self, cx: &App) -> Option<FocusHandle> {
        let (pane, view) = self.pane_of(self.focused_group, cx)?;
        (view == PreviewView::Preview).then(|| pane.read(cx).focus())
    }

    /// The keyboard focus of a preview beside the code: an area of its own.
    pub(super) fn preview_beside(&self, cx: &App) -> Option<FocusHandle> {
        let (pane, view) = self.pane_of(self.focused_group, cx)?;
        (view == PreviewView::Split && !self.editors_covered()).then(|| pane.read(cx).focus())
    }

    /// Whether another view lies over the editors.
    pub(super) fn editors_covered(&self) -> bool {
        self.diff.is_some()
            || self.history.is_some()
            || self.deleted.is_some()
            || self.merge.is_some()
            || self.er.is_some()
            || self.inbox.is_some()
            || self.overview_shown()
    }

    /// Makes the panes the groups need now and drops those whose tab is gone.
    pub(super) fn sync_previews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut panes = std::mem::take(&mut self.previews.panes);
        panes.retain(|(gid, path), (pane, _)| {
            let open = self
                .group_tabs(*gid)
                .is_some_and(|t| t.paths().contains(path));
            open && self.group_editor(*gid, path).as_ref() == pane.read(cx).editor()
        });
        for gid in self.group_ids() {
            let Some(path) = self.group_tabs(gid).and_then(|t| t.active_path().cloned()) else {
                continue;
            };
            let view = self.preview_view(&path, cx).unwrap_or_default();
            let editor = self.group_editor(gid, &path);
            let picture = PreviewKind::of(&path) == Some(PreviewKind::Picture);
            if view == PreviewView::Code || editor.is_none() && !picture {
                continue;
            }
            // As the tabs of the groups are told apart.
            let group = match gid {
                crate::editor_layout::MAIN => String::new(),
                _ if self.second_group() == Some(gid) => "split-".to_owned(),
                _ => format!("group{gid}-"),
            };
            let key = (gid, path.clone());
            let (pane, _) = panes.entry(key).or_insert_with(|| {
                let inside = path.strip_prefix(&self.root).unwrap_or(&path);
                let name = inside.to_string_lossy().replace('\\', "/");
                let root = self.root.clone();
                let pane = cx.new(|cx| PreviewPane::new(editor, &root, name, cx));
                let events = cx.subscribe_in(&pane, window, move |this, pane, e, window, cx| {
                    this.preview_event(gid, pane, e, window, cx);
                });
                (pane, events)
            });
            let rule = match (self.files_elsewhere(), self.safe_mode()) {
                (true, _) => PictureRule::Elsewhere,
                (_, true) => PictureRule::Ask,
                _ => PictureRule::Shown,
            };
            pane.update(cx, |p, cx| {
                p.name_parts(group, cx);
                p.set_beside(view == PreviewView::Split, cx);
                p.set_picture_rule(rule, cx);
            });
        }
        self.previews.panes = panes;
    }

    fn preview_event(
        &mut self,
        gid: GroupId,
        pane: &Entity<PreviewPane>,
        event: &PreviewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PreviewEvent::Leave => {
                // Alone it has no code to go to: the view is changed with its own keys.
                let editor = pane.read(cx).editor().map(|e| e.read(cx).focus());
                if let (Some(_), Some(editor)) = (self.preview_beside(cx), editor) {
                    window.focus(&editor, cx);
                }
            }
            PreviewEvent::ShowCode => {
                self.focused_group = gid;
                if self.preview_alone(cx).is_some() {
                    self.set_preview_view(PreviewView::Split, window, cx);
                }
                if let Some(editor) = pane.read(cx).editor().map(|e| e.read(cx).focus()) {
                    window.focus(&editor, cx);
                }
            }
            PreviewEvent::Divide(by) => {
                let to = by.map_or(0.5, |by| self.previews.ratio + by);
                self.previews.ratio = to.clamp(RATIOS.0, RATIOS.1);
            }
            PreviewEvent::Open { path, heading } => {
                self.focused_group = gid;
                let file = self.root.join(path);
                self.open(&file, window, cx);
                if let (Some(heading), Some(editor)) = (heading, self.editor_for(&file, cx)) {
                    let text = editor.read(cx).state.buffer.text();
                    if let Some(line) =
                        ferris_idea_preview::markdown::line_of_heading(&text, heading)
                    {
                        editor.update(cx, |e, cx| e.go_to_line(line as usize - 1, cx));
                    }
                }
            }
        }
        cx.notify();
    }

    /// Opens the picture at `path` in a tab: it has no text and so no editor.
    pub(super) fn open_picture(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.place_tab(path, cx);
        self.recent.touch(path);
        self.recent.save(&self.root);
        self.focused_group = crate::editor_layout::MAIN;
        self.close_diff_for_file_tab();
        self.sync_previews(window, cx);
        self.focus_active(window, cx);
        self.progress_over();
        cx.notify();
    }

    /// The three actions, and switching previews off and on; false for another id.
    pub(super) fn run_preview_action(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.run_previews_switch(id, window, cx) {
            return true;
        }
        let on = super::show_as::previews_on(cx);
        let Some((_, view)) = VIEWS.iter().find(|(action, _)| on && *action == id) else {
            return false;
        };
        self.set_preview_view(*view, window, cx);
        true
    }

    /// Shows the file in front, and every file of its kind, as `view` (behaviours 4 and 6).
    pub fn set_preview_view(
        &mut self,
        view: PreviewView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut settings = crate::appearance::ide_settings(cx);
        let path = self.active_path().filter(|_| !self.editors_covered());
        let kind = path.and_then(|p| PreviewKind::of(&p));
        let Some(now) = kind.and_then(|kind| chosen(&mut settings.preview, kind)) else {
            self.status = match kind {
                // It is shown as the preview already.
                Some(_) if view == PreviewView::Preview => return,
                Some(_) => Some(t!("preview-only-picture")),
                None => Some(t!("preview-no-choice")),
            };
            cx.notify();
            return;
        };
        // The keyboard stays in the editor's area: in the code while that is shown.
        let here = matches!(
            self.focused_area(window, cx),
            Some(crate::Area::Editor | crate::Area::Preview)
        );
        if *now != view {
            *now = view;
            if let Err(e) = crate::appearance::set_ide_settings(settings, cx) {
                self.status = Some(t!("preview-not-kept", why = e.to_string()));
            }
            self.sync_previews(window, cx);
        }
        if here {
            self.focus_active(window, cx);
        }
        cx.refresh_windows();
    }

    /// The code of group `gid` (`body`) with its preview beside, below or in its place.
    pub(super) fn with_preview(
        &self,
        gid: GroupId,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((pane, view)) = self.pane_of(gid, cx) else {
            return body;
        };
        let p = Palette::current();
        // Drawn again only when something in it changes, never for a key in the code. What a screen
        // reader or the driver hears is said while drawing.
        let shown: AnyElement = if crate::semantics::active() {
            pane.clone().into_any_element()
        } else {
            let all = StyleRefinement::default().size_full();
            AnyView::from(pane.clone()).cached(all).into_any_element()
        };
        let frame = div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .flex()
            .relative();
        if view == PreviewView::Preview {
            return frame.child(shown).into_any_element();
        }
        let places = self.previews.places.clone();
        let last = places.borrow().get(&gid).copied();
        let width = |b: Bounds<Pixels>| f32::from(b.size.width);
        // Below it also where a table does not fit beside it with equal halves (behaviour 3).
        let below = move |pane: &PreviewPane, b: Bounds<Pixels>| {
            let wide = pane.needs_more_than((width(b) - DIVIDER) / 2.);
            wide || width(b) < BESIDE
        };
        let down = last.is_some_and(|b| below(pane.read(cx), b));
        let asked = pane.clone();
        let id = cx.entity_id();
        let measure = gpui::canvas(
            move |bounds, _, cx| {
                places.borrow_mut().insert(gid, bounds);
                if below(asked.read(cx), bounds) != down {
                    cx.defer(move |cx| cx.notify(id));
                }
            },
            |_, _, _, _| {},
        );
        let ratio = self.previews.ratio;
        let part = |share: f32| {
            div()
                .flex_basis(gpui::relative(share))
                .flex_grow_1()
                .flex_shrink_1()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .relative()
        };
        let divider = div()
            .id(("preview-divider", gid))
            .flex_none()
            .relative()
            .bg(c(p.separator))
            .map(|d| match down {
                true => d.h(px(DIVIDER)).w_full().cursor_row_resize(),
                false => d.w(px(DIVIDER)).h_full().cursor_col_resize(),
            })
            .semantics(
                Semantics::new(Role::Splitter)
                    .name(t!("preview-divider"))
                    .value(format!("{} %", (ratio * 100.).round()))
                    .test_id(pane.read(cx).id(pane.read(cx).id("preview-divider"))),
            )
            .on_drag(Divide(gid), |d, _, _, cx| cx.new(|_| d.clone()))
            .on_click(cx.listener(|this, e: &gpui::ClickEvent, _, cx| {
                if e.click_count() > 1 {
                    this.previews.ratio = 0.5;
                    cx.notify();
                }
            }));
        frame
            .when(down, |d| d.flex_col())
            .child(measure.absolute().size_full())
            .on_drag_move::<Divide>(cx.listener(
                move |this, e: &gpui::DragMoveEvent<Divide>, _, cx| {
                    if e.drag(cx).0 != gid {
                        return;
                    }
                    let (at, all) = (e.event.position - e.bounds.origin, e.bounds.size);
                    let to = if down {
                        f32::from(at.y) / f32::from(all.height).max(1.)
                    } else {
                        f32::from(at.x) / f32::from(all.width).max(1.)
                    };
                    this.previews.ratio = to.clamp(RATIOS.0, RATIOS.1);
                    cx.notify();
                },
            ))
            .child(part(ratio).child(body).children(self.caret_bar(pane, cx)))
            .child(divider)
            .child(part(1. - ratio).child(shown))
            .into_any_element()
    }

    /// The same mark at the caret's line of the code as at its part of the preview (behaviour 7).
    fn caret_bar(&self, pane: &Entity<PreviewPane>, cx: &App) -> Option<impl IntoElement + use<>> {
        let editor = pane.read(cx).editor()?.clone();
        let colour = c(Palette::current().accent);
        // Painted after the code, so that it stands where the line was painted in this frame.
        let bar = gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let e = editor.read(cx);
                let Some(below) = e.point_below(e.caret()) else {
                    return;
                };
                let high = px(crate::fonts::line_height());
                let at = gpui::point(bounds.origin.x, below.y - high);
                let bar = Bounds::new(at, gpui::size(px(3.), high));
                window.paint_quad(gpui::fill(bar.intersect(&bounds), colour));
            },
        )
        .absolute()
        .size_full();
        Some(bar)
    }
}
