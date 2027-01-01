//! `SPEC-0369` behaviour 14: on Settings › Appearance, and beside Inline completion, the note of an
//! option leaves the label its words and is itself whole, drawn with the system's font in a window
//! of 1100 x 760, in every language, at 100 % and at a zoom of 150 %. A program of its own:
//! language and zoom are every window's.
//!
//! It has no test harness: the system's font needs the main thread. [`main`] answers the listing and
//! the filters of `cargo test` and `cargo nextest` itself.

const NAME: &str = "notes_beside_options_are_whole_in_every_language_and_at_150_percent";
const LANGUAGE: &str = "FERRIS_IDEA_LANG";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let here = cfg!(target_os = "macos") && !has("--ignored");
    if has("--list") {
        if here {
            println!("{NAME}: test");
        }
        return;
    }
    let mut filters = args.iter().filter(|a| !a.starts_with('-')).peekable();
    if !here || (filters.peek().is_some() && !filters.any(|f| NAME.contains(f.as_str()))) {
        return;
    }
    // Cargo sets the language of what it runs to English, which beats the setting: once more without.
    if std::env::var_os(LANGUAGE).is_some() {
        let me = std::env::current_exe().unwrap();
        let again = std::process::Command::new(me)
            .args(&args)
            .env_remove(LANGUAGE)
            .status();
        std::process::exit(again.unwrap().code().unwrap_or(1));
    }
    #[cfg(target_os = "macos")]
    shown::notes_are_whole();
    println!("test {NAME} ... ok");
}

#[cfg(target_os = "macos")]
mod shown {
    use std::sync::Arc;

    use ferris_idea_ui::theme::ThemeId;
    use ferris_idea_workbench::WorkbenchView;
    use ferris_idea_workbench::appearance::{
        CurrentIdeSettings, IdeSettingsFile, ide_settings, set_ide_settings,
    };
    use ferris_idea_workbench::semantics::{self, Rect};
    use ferris_idea_workbench::settings_model::Page;
    use gpui::{AnyWindowHandle, Entity, HeadlessAppContext, px, size};

    struct Shown {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        bench: Entity<WorkbenchView>,
    }

    impl Shown {
        fn new(base: &std::path::Path, w: f32, h: f32) -> Self {
            let text = gpui_platform::current_platform(true).text_system();
            let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
                gpui_platform::current_headless_renderer()
            });
            cx.allow_parking();
            cx.update(|cx| {
                ferris_idea_workbench::fonts::register(cx);
                cx.set_global(IdeSettingsFile(base.join("settings.toml")));
                let ide = ferris_idea_core::IdeSettings::default();
                // As the application does: a process that never chose a language stays English.
                ferris_idea_workbench::language::apply_at_start(&ide);
                cx.set_global(CurrentIdeSettings(ide));
            });
            let root = base.join("project");
            let mut made = None;
            let window = cx
                .open_window(size(px(w), px(h)), |_, cx| {
                    use gpui::AppContext;
                    let bench = cx.new(|cx| WorkbenchView::new(&root, cx));
                    made = Some(bench.clone());
                    bench
                })
                .unwrap();
            Self {
                cx,
                window: window.into(),
                bench: made.unwrap(),
            }
        }

        /// Draws it until zoom, language and what was loaded are there.
        fn draw(&mut self) {
            for _ in 0..4 {
                self.cx.run_until_parked();
                self.cx
                    .update_window(self.window, |_, window, cx| window.draw(cx).clear(cx))
                    .unwrap();
            }
        }

        fn set(&mut self, language: &str, zoom: u16) {
            self.cx.update(|cx| {
                let mut s = ide_settings(cx);
                s.appearance.language = language.into();
                s.appearance.ide_zoom = zoom;
                set_ide_settings(s, cx).unwrap();
            });
            assert_eq!(
                ferris_idea_workbench::language::current_language(),
                language
            );
            self.draw();
        }

        fn open(&mut self, page: Page) {
            let bench = self.bench.clone();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    bench.update(cx, |b, cx| b.open_settings(page, window, cx));
                })
                .unwrap();
            self.draw();
        }

        fn at(&mut self, id: &str) -> Rect {
            self.cx
                .update_window(self.window, |_, window, _| {
                    let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
                    let found = tree.iter().find(|n| n.test_id() == Some(id));
                    found.unwrap_or_else(|| panic!("no {id}")).bounds()
                })
                .unwrap()
        }
    }

    /// The label and what stands beside it: (row, label, note).
    fn rows(page: Page) -> Vec<(String, String, String)> {
        let row = |id: String, label: &str, note: &str| {
            let (label, note) = (format!("{id}{label}"), format!("{id}{note}"));
            (id, label, note)
        };
        if page == Page::Ai {
            return vec![row("settings-ai-2".into(), "-label", "-note")];
        }
        // Sync with OS, compact mode, startup animation, names on buttons, previews.
        let mut all: Vec<_> = (1..=5)
            .map(|k| {
                let i = ThemeId::ALL.len() + k;
                row(format!("settings-theme-{i}"), "-label", "-note")
            })
            .collect();
        all.push(row("settings-language".into(), "-label", "-note"));
        all.push(row("settings-language".into(), "-label", "-value"));
        // The editor's color scheme: its row has no node of its own, the page's area stands for it.
        for part in ["note", "value"] {
            all.push((
                "settings-page-area".into(),
                "settings-scheme-label".into(),
                format!("settings-scheme-{part}"),
            ));
        }
        all
    }

    pub fn notes_are_whole() {
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        let base = std::env::temp_dir().join(format!("ferris-notes-fit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("project")).unwrap();
        let base = base.canonicalize().unwrap();
        let mut small = Shown::new(&base, 1100., 760.);
        let mut wide = Shown::new(&base, 2400., 1600.);
        let mut wrong = Vec::new();
        for language in ["en", "de", "bg", "zh-CN"] {
            for zoom in [100, 150] {
                for page in [Page::Appearance, Page::Ai] {
                    // The labels as they stand where there is room for everything.
                    wide.set(language, zoom);
                    wide.open(page);
                    let free: Vec<Rect> = rows(page).iter().map(|(_, l, _)| wide.at(l)).collect();
                    small.set(language, zoom);
                    small.open(page);
                    let area = small.at("settings-page-area");
                    for ((row, label, note), free) in rows(page).into_iter().zip(free) {
                        let what = format!("{language} {zoom} % {note}");
                        let (r, l, n) = (small.at(&row), small.at(&label), small.at(&note));
                        if (l.w - free.w).abs() > 0.5 || (l.h - free.h).abs() > 0.5 {
                            wrong.push(format!("{what}: label {l:?}, with room {free:?}"));
                        }
                        let right = (r.x + r.w).min(area.x + area.w);
                        if n.x < r.x || n.x + n.w > right + 0.5 {
                            wrong.push(format!("{what}: note cut, {n:?} in {r:?}, {area:?}"));
                        }
                        if row != "settings-page-area"
                            && (n.y + n.h > r.y + r.h + 0.5 || n.y < r.y - 0.5)
                        {
                            wrong.push(format!("{what}: note leaves its row, {n:?} in {r:?}"));
                        }
                        let over = n.intersect(&l).is_some_and(|o| o.w > 0.5 && o.h > 0.5);
                        if over {
                            wrong.push(format!("{what}: note {n:?} over label {l:?}"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        let _ = std::fs::remove_dir_all(base);
    }
}
