//! Which text field or editor has the focus (`SPEC-0124` v20 behaviour 2a), and the menu a right
//! click opens in a field (behaviour 2b).

use ferris_idea_i18n::t;
use gpui::{
    App, Context, Entity, FocusHandle, Global, Pixels, Point, Subscription, WeakEntity,
    WeakFocusHandle, Window, div, prelude::*, px,
};

use crate::editor_view::EditorView;
use crate::semantics::{Annotated, AxAction, Role, Semantics};
use crate::workbench_view::c;

/// The items of the Edit menu that act on text: only on the text that has the focus.
const TEXT_ITEMS: [&str; 26] = [
    "$Undo",
    "$Redo",
    "$Cut",
    "$Copy",
    "$Paste",
    "EditorPasteSimple",
    "PasteMultiple",
    "$Delete",
    "$SelectAll",
    "EditorToggleColumnMode",
    "EditorAddCaretPerSelectedLine",
    "SelectNextOccurrence",
    "UnselectPreviousOccurrence",
    "SelectAllOccurrences",
    "EditorSelectWord",
    "EditorUnSelectWord",
    "EditorToggleCase",
    "EditorJoinLines",
    "EditorDuplicate",
    "EditorSortLines",
    "EditorReverseLines",
    "EditorTranspose",
    "EditorDeleteLine",
    "EditorIndentSelection",
    "EditorUnindentSelection",
    "ConvertIndentsToSpaces",
];

/// Whether menu item `id` acts on text.
pub(crate) fn is_text_item(id: &str) -> bool {
    TEXT_ITEMS.contains(&id) || id == "ConvertIndentsToTabs"
}

/// Every editor and field that lives, with its focus.
#[derive(Default)]
struct Texts(Vec<(WeakFocusHandle, WeakEntity<EditorView>)>);

impl Global for Texts {}

/// Remembers `view`, whose focus is `focus`; those that are gone are forgotten.
pub(crate) fn register(focus: &FocusHandle, view: WeakEntity<EditorView>, cx: &mut App) {
    let texts = &mut cx.default_global::<Texts>().0;
    texts.retain(|(focus, _)| focus.upgrade().is_some());
    texts.push((focus.downgrade(), view));
}

/// The editor or field that has the focus in `window`.
pub(crate) fn focused(window: &Window, cx: &App) -> Option<Entity<EditorView>> {
    let focus = window.focused(cx)?.downgrade();
    let (_, view) = cx.try_global::<Texts>()?.0.iter().find(|t| t.0 == focus)?;
    view.upgrade()
}

/// The open menu of a field.
pub(crate) struct FieldMenu {
    at: Point<Pixels>,
    /// The chosen row, by the arrow keys.
    cursor: Option<usize>,
    /// Takes the keys before the dialog around the field does.
    _keys: Subscription,
}

const ITEMS: [(&str, &str); 7] = [
    // not-shown: English name for the test ids; `item_label` words it
    ("Undo", "$Undo"),
    // not-shown: English name for the test ids; `item_label` words it
    ("Redo", "$Redo"),
    // not-shown: English name for the test ids; `item_label` words it
    ("Cut", "$Cut"),
    // not-shown: English name for the test ids; `item_label` words it
    ("Copy", "$Copy"),
    // not-shown: English name for the test ids; `item_label` words it
    ("Paste", "$Paste"),
    // not-shown: English name for the test ids; `item_label` words it
    ("Delete", "$Delete"),
    // not-shown: English name for the test ids; `item_label` words it
    ("Select All", "$SelectAll"),
];

impl EditorView {
    /// A right click in a field: the caret goes there unless the click is on the selection, and
    /// the menu opens.
    pub(crate) fn open_field_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus(), cx);
        self.caret_to_click(at, cx);
        let view = cx.entity().downgrade();
        let focus = self.focus();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if !focus.is_focused(window) || crate::client_choice::held() {
                return;
            }
            let key = event.keystroke.key.clone();
            let used = view
                .update(cx, |v, cx| v.field_menu_key(&key, cx))
                .unwrap_or_default();
            if used {
                cx.stop_propagation();
            }
        });
        self.field_menu = Some(FieldMenu {
            at,
            cursor: None,
            _keys: keys,
        });
        cx.notify();
    }

    /// Whether item `id` of the field's menu can do something now.
    fn field_item_on(&self, id: &str, cx: &App) -> bool {
        let selected = self.has_selection();
        match id {
            "$Cut" => selected && !self.is_masked() && !self.is_read_only(),
            "$Copy" => selected && !self.is_masked(),
            "$Paste" => {
                !self.is_read_only()
                    && cx
                        .read_from_clipboard()
                        .and_then(|c| c.text())
                        .is_some_and(|t| !t.is_empty())
            }
            "$Undo" | "$Redo" | "$Delete" => !self.is_read_only(),
            _ => true,
        }
    }

    fn field_menu_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(cursor) = self.field_menu.as_ref().map(|m| m.cursor) else {
            return false;
        };
        let on: Vec<usize> = (0..ITEMS.len())
            .filter(|i| self.field_item_on(ITEMS[*i].1, cx))
            .collect();
        let next = match key {
            "down" => on
                .iter()
                .find(|i| cursor.is_none_or(|c| **i > c))
                .or(on.first()),
            "up" => on
                .iter()
                .rfind(|i| cursor.is_none_or(|c| **i < c))
                .or(on.last()),
            "enter" | "space" => {
                match cursor {
                    Some(i) => self.run_field_item(ITEMS[i].1, cx),
                    None => self.close_field_menu(cx),
                }
                return true;
            }
            _ => {
                self.close_field_menu(cx);
                return true;
            }
        };
        let next = next.copied();
        if let Some(menu) = &mut self.field_menu {
            menu.cursor = next;
        }
        cx.notify();
        true
    }

    fn close_field_menu(&mut self, cx: &mut Context<Self>) {
        self.field_menu = None;
        cx.notify();
    }

    fn run_field_item(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.close_field_menu(cx);
        self.run_action(id, cx);
    }

    /// The field's menu, over everything else in the window.
    pub(crate) fn field_menu_overlay(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let menu = self.field_menu.as_ref()?;
        let p = crate::palette::Palette::current();
        let rows = ITEMS.into_iter().enumerate().map(|(i, (label, id))| {
            let on = self.field_item_on(id, cx);
            let shortcut = crate::context_menu::shortcut_label(
                id,
                &crate::keymaps::current(),
                cfg!(target_os = "macos"),
            );
            crate::metrics::menu_item(("field-menu", i), on && menu.cursor == Some(i))
                .relative()
                .semantics(
                    Semantics::new(Role::MenuItem)
                        .name(item_label(id))
                        .enabled(on)
                        .test_id(format!("field-menu-{label}"))
                        .action(AxAction::Click),
                )
                .gap_4()
                .when(!on, |d| d.text_color(c(p.ui_dim)))
                .child(div().flex_1().child(item_label(id)))
                .child(div().text_color(c(p.ui_dim)).child(shortcut))
                .when(on, |d| {
                    d.on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.run_field_item(id, cx);
                    }))
                })
        });
        let frame = crate::metrics::menu_frame()
            .id("field-menu")
            .occlude()
            .bg(c(p.island))
            .text_color(c(p.ui_text))
            .text_size(px(13.))
            .min_w(px(180.))
            .flex()
            .flex_col()
            // A press on the menu keeps the focus in the field; one beside it only closes it.
            .on_any_mouse_down(|_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                this.close_field_menu(cx);
            }))
            .children(rows);
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(menu.at)
                    .snap_to_window_with_margin(px(4.))
                    .child(frame),
            )
            .with_priority(4)
            .into_any_element(),
        )
    }
}

/// What the menu of a field calls item `id`.
fn item_label(id: &str) -> String {
    match id {
        "$Undo" => t!("rest-field-undo"),
        "$Redo" => t!("rest-field-redo"),
        "$Cut" => t!("rest-field-cut"),
        "$Copy" => t!("rest-field-copy"),
        "$Paste" => t!("rest-field-paste"),
        "$Delete" => t!("rest-field-delete"),
        _ => t!("rest-field-select-all"),
    }
}
