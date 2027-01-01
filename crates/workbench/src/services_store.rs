//! The documents of a store in a result tab (`SPEC-0310` behaviour 13): their pages, the tree of
//! nested values and the JSON view. The table is the grid every result has.

use ferris_idea_i18n::t;
use std::collections::BTreeSet;
use std::path::PathBuf;

use ferris_idea_database::grid::ResultView;
use ferris_idea_nosql::TreeRow;
use ferris_idea_nosql::bson::Document;

use super::*;

/// The documents a result tab shows and how to read more of them.
#[derive(Debug, Clone, Default)]
pub struct StorePage {
    /// Identifies the tab across background work; the window gives it.
    pub id: u64,
    /// The store's id.
    pub store: String,
    /// The console file whose session reads another page.
    pub console: PathBuf,
    /// The command that gave the documents.
    pub command: String,
    /// The database it ran in.
    pub database: String,
    /// The page's documents.
    pub documents: Vec<Document>,
    /// The page, from 0.
    pub page: usize,
    /// Whether another page follows.
    pub more: bool,
    /// Whether the command can be sent again for a page.
    pub pages: bool,
    /// The collection when the documents are whole.
    pub collection: Option<String>,
    /// Whether a page is being read.
    pub reading: bool,
    /// The tree view's state.
    pub tree: StoreTree,
    /// Set when it was opened from the tree of the Database window (behaviour 15).
    pub view: Option<StoreView>,
}

/// What a tab shows that was opened from the tree (`SPEC-0310` behaviour 15).
#[derive(Debug, Clone)]
pub struct StoreView {
    /// The store as it was then: another server is never read for this tab.
    pub profile: ferris_idea_nosql::StoreProfile,
    /// The Redis key; `None` for a collection.
    pub key: Option<Vec<u8>>,
    /// The value as it was read, for an edit of exactly this state.
    pub value: Option<ferris_idea_nosql::KeyValue>,
}

/// Which rows of the tree are open, and where the cursor is; positions in the whole tree.
#[derive(Debug, Clone, Default)]
pub struct StoreTree {
    open: BTreeSet<usize>,
    at: usize,
}

/// A visible row of the tree: its position, whether it has rows below it, and the row.
type Shown = (usize, bool, TreeRow);

impl StorePage {
    pub(super) fn value(&self) -> Option<&ferris_idea_nosql::KeyValue> {
        self.view.as_ref()?.value.as_ref()
    }

    pub(super) fn is_key(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.key.is_some())
    }

    /// The text view of the page.
    pub(super) fn text(&self) -> String {
        match self.value() {
            Some(v) => ferris_idea_nosql::value_text(v),
            None if self.is_key() => String::new(),
            None => ferris_idea_nosql::to_json(&self.documents),
        }
    }

    pub(super) fn label(&self) -> String {
        if self.is_key() {
            return match self.value() {
                _ if self.reading => t!("dbx-reading"),
                Some(v) => ferris_idea_nosql::value_label(v),
                None => t!("dbx-not-read"),
            };
        }
        let n = self.documents.len();
        let page = self.page + 1;
        match (n, self.more, self.page) {
            _ if self.reading => t!("dbx-reading-page", page = page.to_string()),
            (_, false, 0) => t!("dbx-documents", n = n),
            (_, true, _) => t!(
                "dbx-page-more",
                page = page.to_string(),
                count = n.to_string()
            ),
            _ => t!(
                "dbx-page-last",
                page = page.to_string(),
                count = n.to_string()
            ),
        }
    }

    /// The rows of the tree below open rows only.
    fn rows(&self) -> Vec<Shown> {
        let all = ferris_idea_nosql::tree_rows(&self.documents);
        let mut out = Vec::new();
        // Rows deeper than this belong to a closed one.
        let mut limit = 0;
        let depths: Vec<usize> = all.iter().map(|r| r.depth).collect();
        for (i, row) in all.into_iter().enumerate() {
            if row.depth > limit {
                continue;
            }
            let below = depths.get(i + 1).is_some_and(|d| *d > row.depth);
            limit = row.depth + usize::from(below && self.tree.open.contains(&i));
            out.push((i, below, row));
        }
        out
    }
}

impl ServicesView {
    /// Gives the documents of a new tab their number.
    pub(super) fn numbered(&mut self, page: Option<StorePage>) -> Option<StorePage> {
        page.map(|p| {
            self.next_table_id += 1;
            StorePage {
                id: self.next_table_id,
                ..p
            }
        })
    }

    /// The documents of tab `id`.
    pub fn store_page(&self, id: u64) -> Option<&StorePage> {
        self.infos
            .iter()
            .filter_map(|t| t.store.as_ref())
            .find(|s| s.id == id)
    }

    /// The documents of the shown tab.
    pub fn shown_store_page(&self) -> Option<&StorePage> {
        self.infos.get(self.shown_index()?)?.store.as_ref()
    }

    /// The page and the last one known, for the pager.
    pub(super) fn store_pages(&self, i: usize) -> (usize, usize) {
        let store = self.infos.get(i).and_then(|t| t.store.as_ref());
        store.map_or((0, 0), |s| (s.page, s.page + usize::from(s.more)))
    }

    pub(super) fn view_label(&self, i: usize, view: ResultView) -> String {
        match view {
            ResultView::Text
                if self
                    .infos
                    .get(i)
                    .and_then(|t| t.store.as_ref())
                    .is_some_and(|s| !s.is_key()) =>
            {
                "JSON".into()
            }
            ResultView::Table => ferris_idea_i18n::t!("services-view-table"),
            ResultView::Tree => ferris_idea_i18n::t!("services-view-tree"),
            ResultView::Text => ferris_idea_i18n::t!("services-view-text"),
        }
    }

    /// The views result `i` has: the value of a key is no tree.
    pub(super) fn views(&self, i: usize) -> Vec<ResultView> {
        let mut all = vec![ResultView::Table, ResultView::Tree, ResultView::Text];
        let store = self.infos.get(i).and_then(|t| t.store.as_ref());
        if store.is_some_and(StorePage::is_key) {
            all.retain(|v| *v != ResultView::Tree);
        }
        all
    }

    /// Shows the tab of `page`, which was opened from the tree: a new one, or the one that shows
    /// the same already. Its content is read next; the number is the tab's.
    pub fn open_store_view(
        &mut self,
        title: String,
        page: StorePage,
        cx: &mut Context<Self>,
    ) -> u64 {
        let same = |s: &StorePage| {
            let key = |p: &StorePage| p.view.as_ref().map(|v| (v.profile.clone(), v.key.clone()));
            s.view.is_some()
                && (key(s), &s.command, &s.database) == (key(&page), &page.command, &page.database)
        };
        let known = self
            .infos
            .iter()
            .position(|t| t.store.as_ref().is_some_and(same));
        if let Some(i) = known {
            self.select_tab(i + 1, cx);
            return self.infos[i].store.as_ref().map_or(0, |s| s.id);
        }
        self.next_table_id += 1;
        let id = self.next_table_id;
        self.results.push(ResultSet {
            columns: Vec::new(),
            rows: Vec::new(),
            time: Duration::ZERO,
            sql: page.command.clone(),
        });
        self.grids.push(GridState::default());
        self.visible.push(Vec::new());
        self.edits.push(None);
        self.infos.push(TabInfo {
            title,
            store: Some(StorePage { id, ..page }),
            ..TabInfo::default()
        });
        self.tab = usize::MAX;
        self.select_tab(self.results.len(), cx);
        id
    }

    /// The sessions the open tabs read with.
    pub fn store_sessions(&self) -> Vec<PathBuf> {
        let pages = self.infos.iter().filter_map(|t| t.store.as_ref());
        pages.map(|s| s.console.clone()).collect()
    }

    /// Marks tab `id` as being read; false when it is already, or gone.
    pub fn store_reading(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let mut pages = self.infos.iter_mut().filter_map(|t| t.store.as_mut());
        let Some(s) = pages.find(|s| s.id == id && !s.reading) else {
            return false;
        };
        s.reading = true;
        cx.notify();
        true
    }

    /// Shows the value of a key that was read, or says why not.
    pub fn store_value_read(
        &mut self,
        id: u64,
        value: Result<ferris_idea_nosql::KeyValue, String>,
        cx: &mut Context<Self>,
    ) {
        let found = |t: &TabInfo| t.store.as_ref().is_some_and(|s| s.id == id);
        let Some(i) = self.infos.iter().position(found) else {
            return;
        };
        let Some(s) = self.infos[i].store.as_mut() else {
            return;
        };
        s.reading = false;
        match value {
            Ok(value) => {
                let (columns, rows) = ferris_idea_nosql::value_grid(&value);
                if self.results[i].columns != columns {
                    self.grids[i] = GridState::default();
                    self.infos[i].widths.clear();
                    // A string is read as text first, the other types as a table.
                    self.infos[i].view = match value.kind.as_str() {
                        "string" => ResultView::Text,
                        _ => ResultView::Table,
                    };
                }
                if let Some(view) = self.infos[i].store.as_mut().and_then(|s| s.view.as_mut()) {
                    view.value = Some(value);
                }
                self.results[i].columns = columns;
                self.results[i].rows = rows;
                self.selection = None;
                self.note = self.note_after_read.take();
                self.drop_change_of(id);
                self.refresh(i);
            }
            Err(e) => self.store_read_failed(e),
        }
        cx.notify();
    }

    /// Says why nothing was read: in Output and beside the tab's line.
    fn store_read_failed(&mut self, why: String) {
        let why = crate::crate_words::said(&why);
        self.output.push((why.clone(), true));
        self.note_after_read = None;
        self.note = Some(why);
    }

    /// Asks for the page `delta` pages on. The number of pages is not known, so "last" goes one on.
    pub(super) fn turn_store_page(&mut self, i: usize, delta: i64, cx: &mut Context<Self>) {
        let Some(s) = self.infos.get_mut(i).and_then(|t| t.store.as_mut()) else {
            return;
        };
        let page = match delta {
            i64::MIN => 0,
            d if d > 0 => s.page + usize::from(s.more),
            _ => s.page.saturating_sub(1),
        };
        if page == s.page || s.reading || !s.pages {
            return;
        }
        s.reading = true;
        cx.emit(ServicesEvent::StorePage { id: s.id, page });
        cx.notify();
    }

    /// Shows a page that was read (documents, number, whether more follow), or says why not.
    pub fn store_page_read(
        &mut self,
        id: u64,
        page: Result<(Vec<Document>, usize, bool), String>,
        cx: &mut Context<Self>,
    ) {
        let found = |t: &TabInfo| t.store.as_ref().is_some_and(|s| s.id == id);
        let Some(i) = self.infos.iter().position(found) else {
            return;
        };
        let Some(s) = self.infos[i].store.as_mut() else {
            return;
        };
        s.reading = false;
        match page {
            Ok((documents, page, more)) => {
                let (columns, rows) = ferris_idea_nosql::grid(&documents);
                (s.documents, s.page, s.more) = (documents, page, more);
                s.tree = StoreTree::default();
                if self.results[i].columns != columns {
                    // Sorting, filters and widths name columns by position.
                    self.grids[i] = GridState::default();
                    self.infos[i].widths.clear();
                }
                self.results[i].columns = columns;
                self.results[i].rows = rows;
                self.selection = None;
                self.note = self.note_after_read.take();
                self.drop_change_of(id);
                self.refresh(i);
            }
            Err(e) => self.store_read_failed(e),
        }
        cx.notify();
    }

    /// Opens or closes row `row` of the shown tree and puts the cursor there.
    fn toggle_store_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(i) = self.shown_index() else {
            return;
        };
        if let Some(s) = self.infos[i].store.as_mut() {
            s.tree.at = row;
            if !s.tree.open.remove(&row) {
                s.tree.open.insert(row);
            }
            cx.notify();
        }
    }

    /// The visible rows of the shown tree: depth, name and value (tests).
    pub fn store_tree_rows(&self) -> Vec<(usize, String, String)> {
        self.shown_store_page().map_or(Vec::new(), |s| {
            let rows = s.rows().into_iter();
            rows.map(|(_, _, r)| (r.depth, r.label, r.value)).collect()
        })
    }

    /// The keys of a tab with documents (behaviour 13); false leaves the key to the grid.
    pub(super) fn on_store_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(i) = self.shown_index() else {
            return false;
        };
        let view = self.infos[i].view;
        let Some(s) = self.infos[i].store.as_mut() else {
            return false;
        };
        let m = &event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        if m.alt && m.shift && key == "v" {
            let views = self.views(i);
            let at = views.iter().position(|v| *v == view).unwrap_or(0);
            self.set_result_view(views[(at + 1) % views.len()], cx);
            return true;
        }
        if m.modified() {
            return false;
        }
        match key {
            "pagedown" => self.turn_store_page(i, 1, cx),
            "pageup" => self.turn_store_page(i, -1, cx),
            "up" | "down" | "left" | "right" if view == ResultView::Tree => {
                let rows = s.rows();
                let n = rows.iter().position(|r| r.0 == s.tree.at).unwrap_or(0);
                let Some((at, below, row)) = rows.get(n) else {
                    return true;
                };
                let open = s.tree.open.contains(at);
                match key {
                    "down" => s.tree.at = rows[(n + 1).min(rows.len() - 1)].0,
                    "up" => s.tree.at = rows[n.saturating_sub(1)].0,
                    "right" if *below && !open => {
                        s.tree.open.insert(*at);
                    }
                    "right" if *below => s.tree.at = rows[(n + 1).min(rows.len() - 1)].0,
                    "left" if open => {
                        s.tree.open.remove(at);
                    }
                    // To the row this one belongs to.
                    "left" => {
                        if let Some(up) = rows[..n].iter().rfind(|r| r.2.depth < row.depth) {
                            s.tree.at = up.0;
                        }
                    }
                    _ => {}
                }
                cx.notify();
            }
            _ => return false,
        }
        true
    }

    /// The tree of the documents in result `i`.
    pub(super) fn store_tree(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = crate::palette::Palette::current();
        let store = self.infos.get(i).and_then(|t| t.store.as_ref());
        let at = store.map_or(0, |s| s.tree.at);
        let rows = store.map(|s| (s.rows(), s.tree.open.clone()));
        let (rows, open) = rows.unwrap_or_default();
        div()
            .id("services-store-tree")
            .p_1()
            .flex()
            .flex_col()
            .children(rows.into_iter().map(|(n, below, row)| {
                let mark = match (below, open.contains(&n)) {
                    (false, _) => " ",
                    (true, true) => "▾",
                    (true, false) => "▸",
                };
                div()
                    .id(("services-store-row", n))
                    .relative()
                    .semantics(
                        Semantics::new(Role::TreeItem)
                            .name(format!("{}: {}", row.label, row.value))
                            .test_id(format!("store-tree-{n}"))
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .h(px(ROW_HEIGHT))
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl(px(8. + 16. * row.depth as f32))
                    .whitespace_nowrap()
                    .when(n == at, |d| d.bg(c(p.tree_selection)))
                    .when(n != at, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(div().w(px(12.)).child(mark))
                    .child(row.label)
                    .child(row.value)
                    .child(div().text_color(c(p.ui_dim)).child(row.kind))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.toggle_store_row(n, cx)
                    }))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_nosql::bson::doc;

    fn page() -> StorePage {
        StorePage {
            documents: vec![doc! {"_id": 1, "a": {"b": [7]}}, doc! {"_id": 2}],
            ..StorePage::default()
        }
    }

    fn labels(p: &StorePage) -> Vec<String> {
        p.rows().into_iter().map(|r| r.2.label).collect()
    }

    #[test]
    fn the_tree_shows_rows_below_open_ones_only() {
        let mut p = page();
        assert_eq!(labels(&p), ["1", "2"]);
        // An open row inside a closed one stays hidden.
        p.tree.open.insert(2);
        assert_eq!(labels(&p), ["1", "2"]);
        p.tree.open.insert(0);
        assert_eq!(labels(&p), ["1", "_id", "a", "b", "2"]);
        p.tree.open.insert(3);
        assert_eq!(labels(&p), ["1", "_id", "a", "b", "[0]", "2"]);
    }

    #[test]
    fn the_label_says_whether_more_follow() {
        let mut p = page();
        assert_eq!(p.label(), "2 documents");
        p.more = true;
        assert_eq!(p.label(), "Page 1 · 2 documents, more follow");
        (p.more, p.page) = (false, 2);
        assert_eq!(p.label(), "Page 3, the last · 2 documents");
    }
}
