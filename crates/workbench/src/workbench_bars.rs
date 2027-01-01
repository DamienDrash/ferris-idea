//! What the side bars and the header show in the room they have: names, keys and words
//! (`SPEC-0061` v28 behaviours 75 to 77). The drawing is in `workbench_toolbar_render.rs`.

use ferris_idea_i18n::t;
use ferris_idea_ui::tool_windows::{Side, ToolWindow};
use gpui::{App, Context, KeyDownEvent, TextRun, Window, div, prelude::*, px};

use super::{WorkbenchView, c, status_height, toolbar_height};
use crate::button_names::{BarButton, LINE, Label, TEXT_SIZE, colours, fit_bar};
use crate::palette::Palette;
use crate::status_note_model::StatusAnswer;
use crate::toolbar_fit::{Group, fit_with};

/// Height of the line between the two halves of a side.
pub(super) const HALVES_LINE: f32 = 9.;
/// Size of the text in the header.
const WORD_SIZE: f32 = 13.;
/// Space beside and between the icon and the word of a header button.
const WORD_SPACE: [f32; 2] = [6., 5.];

/// A side bar as it fits: the buttons of its groups, each with its lines while names are on.
#[derive(Default)]
pub(super) struct SideBar {
    pub(super) top: Vec<(ToolWindow, Option<Label>)>,
    pub(super) split: Vec<(ToolWindow, Option<Label>)>,
    pub(super) foot: Vec<(ToolWindow, Option<Label>)>,
    /// Whether it has the "…" button.
    pub(super) more: bool,
}

/// The words the header has room for, and whether the Save button is there.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HeaderWords {
    pub(super) overview: Option<String>,
    pub(super) save_button: bool,
    pub(super) save: Option<String>,
    pub(super) run: Option<String>,
    pub(super) debug: Option<String>,
    pub(super) stop: Option<String>,
    /// The room of the longest word of the button for Code, Split and Preview.
    pub(super) view: Option<f32>,
}

/// What gives way in the header.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Fixed,
    Overview,
    SaveButton,
    Save,
    Run,
    Debug,
    Stop,
    View,
}

/// The width of a text of `size` in the window's font.
pub(crate) fn measure(window: &Window, size: f32) -> impl Fn(&str) -> f32 + use<> {
    let system = window.text_system().clone();
    let font = window.text_style().font();
    move |text| {
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = system.shape_line(text.to_owned().into(), px(size), &[run], None);
        f32::from(line.width())
    }
}

/// The lines of `label` under an icon.
pub(super) fn label_lines(label: &Label, selected: bool, shown: bool) -> gpui::Div {
    let [name, key] = colours(Palette::current(), selected, shown);
    let line = |text: &String| div().whitespace_nowrap().child(text.clone());
    div()
        .flex()
        .flex_col()
        .items_center()
        .text_size(px(TEXT_SIZE))
        .line_height(px(LINE))
        .text_color(c(name))
        .children(label.name.iter().map(line))
        .children(label.key.iter().map(|k| line(k).text_color(c(key))))
}

/// `button` of the header with its `word` after what it holds.
pub(super) fn with_word<E: gpui::Styled + ParentElement>(
    button: E,
    word: Option<String>,
    enabled: bool,
) -> E {
    let Some(word) = word else {
        return button;
    };
    let p = Palette::current();
    let colour = if enabled { p.ui_text } else { p.ui_dim };
    button
        .w_auto()
        .flex_none()
        .px(px(WORD_SPACE[0]))
        .gap(px(WORD_SPACE[1]))
        .whitespace_nowrap()
        .child(div().text_color(c(colour)).child(word))
}

impl WorkbenchView {
    /// Whether buttons show names and words.
    pub(super) fn names_on(cx: &App) -> bool {
        crate::appearance::ide_settings(cx).appearance.button_names
    }

    /// Switches names and words off or on and saves that.
    pub(super) fn toggle_button_names(&mut self, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.button_names = !s.appearance.button_names;
        if let Err(e) = crate::appearance::set_ide_settings(s, cx) {
            self.set_answer(
                StatusAnswer::failure(t!("small-settings-not-saved", why = e.to_string())),
                cx,
            );
        }
        cx.refresh_windows();
    }

    /// The lines of the "…" button.
    pub(super) fn more_label(window: &Window, cx: &App) -> Option<Label> {
        Self::names_on(cx).then(|| {
            let width = super::stripe_width(cx);
            let more = ferris_idea_i18n::t!("names-more");
            Label::new(&more, "", width, measure(window, TEXT_SIZE))
        })
    }

    /// The bar at `stripe` with what fits its height; the rest is under "…".
    pub(super) fn side_bar(&self, stripe: Side, window: &Window, cx: &App) -> SideBar {
        let s = &Palette::current().metrics.stripe;
        let names = Self::names_on(cx);
        let width = super::stripe_width(cx);
        let measure = measure(window, TEXT_SIZE);
        let height = |label: &Option<Label>| {
            let named = label.as_ref().map(|l| l.height(s.icon));
            named.unwrap_or(s.button[1])
        };
        // Windows off the sidebar have a button while they are shown (SPEC-0061 v10
        // behaviour 52).
        let groups = self
            .tool_layout
            .stripe_with(stripe, &self.shown_tool_windows());
        let [mut top, mut split, mut foot] = [groups.top, groups.split, groups.foot].map(|group| {
            let there = group.into_iter().filter(|w| self.tool_window_exists(*w));
            there
                .map(|w| (w, names.then(|| Label::of(w, width, &measure))))
                .collect::<Vec<_>>()
        });
        let button = |place: usize, (w, label): &(ToolWindow, Option<Label>)| BarButton {
            window: *w,
            height: height(label),
            place,
            shown: self.tool_window_shown(*w),
        };
        // The foot is stacked from the window's foot upward: its last is its first.
        let buttons: Vec<BarButton> = (top.iter().enumerate())
            .chain(split.iter().enumerate())
            .chain(foot.iter().rev().enumerate())
            .map(|(place, b)| button(place, b))
            .collect();
        let more = height(&Self::more_label(window, cx));
        let always = stripe != Side::Right;
        let line = if split.is_empty() { 0. } else { HALVES_LINE };
        let fixed = line + if always { more } else { 0. };
        let room = f32::from(window.viewport_size().height) - toolbar_height() - status_height();
        let hidden = fit_bar(&buttons, room, fixed, if always { 0. } else { more });
        for group in [&mut top, &mut split, &mut foot] {
            group.retain(|(w, _)| !hidden.contains(w));
        }
        SideBar {
            top,
            split,
            foot,
            more: always || !hidden.is_empty(),
        }
    }

    /// The names and keys the bar at `stripe` shows, line by line (tests).
    pub fn side_bar_labels(
        &self,
        stripe: Side,
        window: &Window,
        cx: &App,
    ) -> Vec<(ToolWindow, Label)> {
        let bar = self.side_bar(stripe, window, cx);
        let all = bar.top.into_iter().chain(bar.split).chain(bar.foot);
        all.filter_map(|(w, label)| Some((w, label?))).collect()
    }

    /// The words that fit the header; they give way before the Save button, and nothing else does.
    pub(super) fn header_words(&self, window: &Window, cx: &App) -> HeaderWords {
        if !Self::names_on(cx) {
            return HeaderWords::default();
        }
        let m = &Palette::current().metrics.toolbar;
        let text = measure(window, WORD_SIZE);
        let widget = |label: &str, icon: f32| {
            let [_, left, _, right] = m.dropdown_insets;
            // The icon, two gaps of 6 and the chevron, 3 of it over the gap.
            (left + icon + 6. + text(label) + 6. + 13. + right).min(m.dropdown_max_width)
        };
        let running = self.run_view.as_ref().is_some_and(|v| v.read(cx).running());
        let project = self.root.file_name().unwrap_or_default().to_string_lossy();
        let config = self.run_selected.clone();
        let config = config.unwrap_or_else(|| ferris_idea_i18n::t!("run-list-current-file"));
        let menu = self.window_menu.as_ref().map_or(0., |_| m.button + 16.);
        let branch = self
            .branch_widget()
            .map_or(0., |(b, _)| widget(&b, 16.) + 8.);
        let shared = self
            .remote_project
            .as_ref()
            .map_or(0., |_| text(&ferris_idea_i18n::t!("frame-share")) + 26.);
        let people = self.room_view().map_or(0, |v| v.avatars().shown.len()) as f32 * 26.;
        // Room for the macOS window buttons, and a free part to move the window by.
        let overview = m.button + 8. + self.overview_count_width(&text);
        let previews = super::show_as::previews_on(cx);
        let [button, beside] = super::show_as::button_width();
        let view = super::show_as::longest_word(&text);
        let show_as = if previews { button + 8. } else { 0. };
        let named = widget(&project, 20.) + branch + shared + people + show_as;
        let fixed = 83. + 32. + menu + overview + named;
        let icons = if running { 6. } else { 5. };
        let right = widget(&config, 0.) + icons * (m.button + 4.) + 8. + 8.;
        let word = |id: &str| 2. * WORD_SPACE[0] + WORD_SPACE[1] + m.icon - m.button + text(id);
        let [overview, save, run, debug, stop] = [
            ferris_idea_i18n::t!("overview-title"),
            ferris_idea_i18n::t!("names-save"),
            ferris_idea_i18n::t!("names-run"),
            ferris_idea_i18n::t!("names-debug"),
            ferris_idea_i18n::t!("names-stop"),
        ];
        let part = |key, width, gives_way| Group {
            key,
            width,
            gives_way,
        };
        let mut parts = vec![
            part(Part::Fixed, fixed + right, 0),
            // The newest word gives way first: it takes no room from the older ones.
            part(Part::View, if previews { view + beside } else { 0. }, 7),
            part(Part::Overview, word(&overview), 6),
            part(Part::SaveButton, m.button + 8., 1),
            part(Part::Save, word(&save), 5),
            part(Part::Run, word(&run), 2),
            part(Part::Debug, word(&debug), 3),
        ];
        if running {
            parts.push(part(Part::Stop, word(&stop), 4));
        }
        let width = f32::from(window.viewport_size().width);
        let room = width - crate::window_buttons::width(window, cx);
        let (shown, _) = fit_with(&parts, room, 0.);
        let has = |p| shown.contains(&p);
        HeaderWords {
            overview: has(Part::Overview).then_some(overview),
            save_button: has(Part::SaveButton),
            save: has(Part::Save).then_some(save),
            run: has(Part::Run).then_some(run),
            debug: has(Part::Debug).then_some(debug),
            stop: has(Part::Stop).then_some(stop),
            view: has(Part::View).then_some(view),
        }
    }

    /// A key while the "…" list is open: the arrows, Home and End move the highlighted row, Return
    /// and Space choose it, Escape closes the list and nothing else. Every other key closes it and
    /// goes on to what has the focus (SPEC-0061 v11, v28 behaviour 75).
    pub(super) fn more_menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.more_key_held = false;
        let Some((side, at)) = self.more_menu else {
            return;
        };
        let k = &event.keystroke;
        let listed = self.more_tool_windows_listed();
        let last = listed.len().saturating_sub(1);
        let to = match k.key.as_str() {
            _ if k.modifiers.modified() => None,
            "down" => Some(at.map_or(0, |i| if i >= last { 0 } else { i + 1 })),
            "up" => Some(at.map_or(last, |i| if i == 0 { last } else { i - 1 })),
            "home" => Some(0),
            "end" => Some(last),
            _ => None,
        };
        cx.notify();
        if let Some(to) = to {
            self.more_menu = Some((side, Some(to)));
            self.more_scroll.scroll_to_item(to);
            return cx.stop_propagation();
        }
        self.more_menu = None;
        match k.key.as_str() {
            "escape" => cx.stop_propagation(),
            "enter" | "space" => {
                cx.stop_propagation();
                // The toolkit presses the focused button, here "…", when the key goes up.
                self.more_key_held = true;
                if let Some(w) = at.and_then(|i| listed.get(i)) {
                    self.choose_more_tool_window(*w, window, cx);
                }
            }
            _ => {}
        }
    }
}
