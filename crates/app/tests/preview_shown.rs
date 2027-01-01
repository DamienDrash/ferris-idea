//! `SPEC-0394` AK-23: the preview beside the code drawn with the system's fonts without a window on the
//! screen, dark and light, at both sizes and with a text of twice the size: what is needed is never cut.
//!
//! `FERRIS_IDEA_PICTURES=<folder>` also writes pictures of the window there. No test harness: the
//! system's font needs the main thread (as in `overview_shown`).

const NAME: &str = "the_preview_is_never_cut";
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
    shown::the_preview_is_never_cut();
    println!("test {NAME} ... ok");
}

#[cfg(target_os = "macos")]
mod shown {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use ferris_idea_core::PreviewView;
    use ferris_idea_ui::theme::ThemeId;
    use ferris_idea_uidriver::tree::UiNode;
    use ferris_idea_workbench::appearance::{
        CurrentIdeSettings, IdeSettingsFile, ide_settings, set_ide_settings,
    };
    use ferris_idea_workbench::{WorkbenchView, palette, semantics};
    use gpui::{AnyWindowHandle, AppContext, Entity, HeadlessAppContext, px, size};

    const README: &str = "# Lantern Books\n\nA small shop for used books. ![Logo](img/logo.svg)\n\n## Opening hours\n\n| Day | From | To |\n|:--|--:|--:|\n| Tuesday to Friday | 10:00 | 18:00 |\n| Saturday | 10:00 | 14:00 |\n\n## Before a sale\n\n- [x] Print the signs\n- [ ] Check `data/offers.json`\n- [ ] Look at the shop page on a phone\n\nSee [the notes for helpers](docs/HELPERS.md) or write to [https://lantern.example/contact](https://lantern.example/contact).\n";
    const OFFERS: &str = "{\"sale\": \"Winter\", \"ends\": \"2027-01-31\", \"offers\": [\n  {\"id\": 1, \"title\": \"Momo\", \"price\": 14.0, \"tags\": [\"children\", \"classic\"]}\n  {\"id\": 2, \"title\": \"Krabat\", \"price\": 11.0}\n]}\n";
    const STOCK: &str =
        "title;shelf;price\nMomo;A 3;14\nKrabat;B 1;11;new\n\"The Neverending Story\";;18.50\n";
    const ORDERS: &str = "order,customer,title,author,publisher,language,shelf,price,note\n1001,Ada Lantern,Momo,Michael Ende,Thienemann,German,A 3,14.00,gift wrapping\n1002,Ben Harbour,Krabat,Otfried Preussler,Arena,German,B 1,11.00,\n1003,Cleo Winter,The Neverending Story,Michael Ende,Penguin,English,A 3,18.50,call before\n";
    const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72"><rect width="72" height="72" rx="10" fill="#22304a"/><path d="M26 28h20l5 26H21z" fill="#ffd27a"/><path d="M30 28v-7h12v7" fill="none" stroke="#fff" stroke-width="4"/></svg>"##;

    struct Shown {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        bench: Entity<WorkbenchView>,
    }

    /// SPEC-0394 AK-19: the one button of the top bar and its open menu are whole; a picture has both too.
    fn toolbar(root: &Path, base: &Path) {
        let rows = [
            "show-as",
            "show-as-menu",
            "show-as-code",
            "show-as-split",
            "show-as-preview",
            "show-as-off",
        ];
        for (w, h) in [(1440., 900.), (1100., 760.)] {
            let mut shown = Shown::new(root, &base.join("settings.toml"), (w, h));
            for (file, name) in [("data/offers.json", "json"), ("img/icon.png", "png")] {
                shown.open(&root.join(file), 1);
                for (theme, language, zoom) in [
                    (ThemeId::FerrisIdeaDark, "en", 100),
                    (ThemeId::FerrisIdeaLight, "de", 100),
                    (ThemeId::FerrisIdeaDark, "de", 200),
                ] {
                    let what = format!("toolbar-{name}-{language}-{zoom}-{w}x{h}");
                    shown.set(theme, language, zoom);
                    shown.whole(&["show-as"], &what);
                    shown.toggle_menu();
                    shown.picture(&format!("{what}.png"));
                    shown.whole(&rows, &what);
                    if name == "json" {
                        // The line under each of the three views is one line.
                        let high = rows[2..5].iter().map(|id| shown.node(id).bounds().h);
                        let high: Vec<f32> = high.collect();
                        assert!(high.iter().all(|h| *h == high[2]), "{what}: {high:?}");
                    }
                    shown.toggle_menu();
                }
            }
        }
    }

    /// A drawing beside its text and a picture by itself: their buttons are whole too.
    fn pictures(root: &Path, base: &Path) {
        let parts = [
            "preview-fit",
            "preview-own-size",
            "preview-smaller",
            "preview-larger",
            "preview-truth",
            "preview-counted",
        ];
        for (w, h) in [(1440., 900.), (1100., 760.)] {
            let mut shown = Shown::new(root, &base.join("settings.toml"), (w, h));
            let icon = root.join("img/icon.png");
            let own = "../../docs/design/assets/ferris-idea-app-icon-512.png";
            std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join(own), &icon).unwrap();
            for (file, name) in [(root.join("img/logo.svg"), "svg"), (icon, "png")] {
                shown.set(ThemeId::FerrisIdeaDark, "en", 100);
                shown.open(&file, 1);
                for (theme, language) in [
                    (ThemeId::FerrisIdeaDark, "en"),
                    (ThemeId::FerrisIdeaLight, "de"),
                ] {
                    let what = format!("{name}-{language}-100-{w}x{h}");
                    shown.set(theme, language, 100);
                    shown.picture(&format!("{what}.png"));
                    shown.whole(&parts, &what);
                }
            }
        }
    }

    /// SPEC-0394 AK-25: a table that does not fit beside the code stands below it, with its last column in
    /// view or a bar that leads there.
    fn tables(root: &Path, base: &Path) {
        for (w, h) in [(1440., 900.), (1100., 760.)] {
            let mut shown = Shown::new(root, &base.join("settings.toml"), (w, h));
            for (file, last) in [
                ("stock", "preview-cell-1-3"),
                ("orders", "preview-cell-0-8"),
            ] {
                shown.set(ThemeId::FerrisIdeaLight, "en", 100);
                shown.open(&root.join(format!("data/{file}.csv")), 1);
                for (theme, language, zoom) in [
                    (ThemeId::FerrisIdeaLight, "en", 100),
                    (ThemeId::FerrisIdeaLight, "de", 100),
                    (ThemeId::FerrisIdeaDark, "en", 150),
                    (ThemeId::FerrisIdeaLight, "de", 150),
                ] {
                    let what = format!("table-{file}-{language}-{zoom}-{w}x{h}");
                    shown.set(theme, language, zoom);
                    shown.picture(&format!("{what}.png"));
                    let line = shown.node("preview-divider").bounds();
                    assert!(line.w > line.h, "{what}: {line:?}");
                    if shown.has("preview-sideways") {
                        shown.whole(&["preview-sideways"], &what);
                        assert!((file, zoom) != ("stock", 100), "{what}: it has room");
                    } else {
                        shown.whole(&[last], &what);
                    }
                }
            }
        }
    }

    impl Shown {
        fn new(root: &Path, settings: &Path, (w, h): (f32, f32)) -> Self {
            let text = gpui_platform::current_platform(true).text_system();
            let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
                gpui_platform::current_headless_renderer()
            });
            cx.allow_parking();
            cx.update(|cx| {
                ferris_idea_workbench::fonts::register(cx);
                cx.set_global(IdeSettingsFile(settings.to_path_buf()));
                let mut ide = ferris_idea_core::IdeSettings::default();
                ide.preview.markdown = PreviewView::Split;
                ide.preview.json = PreviewView::Split;
                ide.preview.csv = PreviewView::Split;
                ide.preview.svg = PreviewView::Split;
                // As the application does: a process that never chose a language stays English.
                ferris_idea_workbench::language::apply_at_start(&ide);
                cx.set_global(CurrentIdeSettings(ide));
            });
            let root = root.to_path_buf();
            let mut made = None;
            let window = cx
                .open_window(size(px(w), px(h)), |_, cx| {
                    let bench = cx.new(|cx| WorkbenchView::new(&root, cx));
                    made = Some(bench.clone());
                    bench
                })
                .unwrap();
            let mut me = Self {
                cx,
                window: window.into(),
                bench: made.unwrap(),
            };
            me.draw();
            me
        }

        fn draw(&mut self) {
            for _ in 0..6 {
                self.cx.run_until_parked();
                self.cx
                    .update_window(self.window, |_, window, cx| window.draw(cx).clear(cx))
                    .unwrap();
                self.cx.advance_clock(Duration::from_millis(300));
            }
        }

        fn until(&mut self, what: &str, done: impl Fn(&mut Self) -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            loop {
                self.draw();
                if done(self) {
                    return;
                }
                assert!(Instant::now() < end, "timed out: {what}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        fn open(&mut self, file: &Path, line: usize) {
            let bench = self.bench.clone();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    bench.update(cx, |b, cx| b.open(file, window, cx));
                })
                .unwrap();
            self.until("the preview is read", |me| {
                me.cx.update(|cx| {
                    let pane = bench.read(cx).preview_pane(cx);
                    pane.is_some_and(|p| p.read(cx).up_to_date())
                })
            });
            self.cx.update(|cx| {
                // A picture has none.
                if let Some(editor) = bench.read(cx).active_editor_entity() {
                    editor.update(cx, |e, cx| e.go_to(line, 2, cx));
                }
            });
            self.draw();
        }

        fn find(&mut self, id: &str) -> Option<UiNode> {
            self.cx
                .update_window(self.window, |_, window, _| {
                    let tree = semantics::tree(semantics::window_id(window))?;
                    tree.iter().find(|n| n.test_id() == Some(id)).cloned()
                })
                .unwrap()
        }

        fn has(&mut self, id: &str) -> bool {
            self.find(id).is_some()
        }

        fn node(&mut self, id: &str) -> UiNode {
            self.find(id).unwrap_or_else(|| panic!("{id} is not drawn"))
        }

        fn set(&mut self, theme: ThemeId, language: &str, zoom: u16) {
            self.cx.update(|cx| {
                let mut s = ide_settings(cx);
                s.appearance.language = language.into();
                s.appearance.ide_zoom = zoom;
                set_ide_settings(s, cx).unwrap();
                palette::set_current_theme(theme);
            });
            assert_eq!(
                ferris_idea_workbench::language::current_language(),
                language
            );
            self.draw();
        }

        /// Each of `parts` lies whole inside the window, and so does all of it that is seen.
        fn whole(&mut self, parts: &[&str], what: &str) {
            for id in parts {
                let n = self.node(id);
                let seen = n.visible_bounds.as_ref();
                assert!(
                    seen.is_some_and(|seen| seen.same(&n.bounds())),
                    "{what}: {id} is cut: {:?} of {:?}",
                    n.visible_bounds,
                    n.bounds()
                );
            }
        }

        /// Opens or closes the menu of the button; that a click does so is shown by the window tests.
        fn toggle_menu(&mut self) {
            let bench = self.bench.clone();
            self.cx
                .update(|cx| bench.update(cx, |b, cx| b.toggle_show_as(cx)));
            self.draw();
        }

        fn picture(&mut self, name: &str) {
            let Some(dir) = std::env::var_os("FERRIS_IDEA_PICTURES") else {
                return;
            };
            let image = self.cx.capture_screenshot(self.window).unwrap();
            image.save(PathBuf::from(dir).join(name)).unwrap();
        }
    }

    /// Every button of the row above a JSON and a CSV file is whole, also in German and at twice the size.
    fn data(root: &Path, base: &Path) {
        let json = [
            "preview-fault",
            "preview-as-tree",
            "preview-as-table",
            "preview-go-to-fault",
            "preview-put-comma",
            "preview-truth",
        ];
        let csv = [
            "preview-separator-comma",
            "preview-separator-semicolon",
            "preview-separator-tab",
            "preview-separator-bar",
            "preview-header-row",
            "preview-truth",
        ];
        for (w, h) in [(1440., 900.), (1100., 760.)] {
            let mut shown = Shown::new(root, &base.join("settings.toml"), (w, h));
            for (file, name, parts) in [("offers.json", "json", json), ("stock.csv", "csv", csv)] {
                shown.set(ThemeId::FerrisIdeaDark, "en", 100);
                shown.open(&root.join("data").join(file), 1);
                for (theme, language, zoom) in [
                    (ThemeId::FerrisIdeaDark, "en", 100),
                    (ThemeId::FerrisIdeaLight, "de", 100),
                    (ThemeId::FerrisIdeaDark, "de", 200),
                ] {
                    let what = format!("{name}-{language}-{zoom}-{w}x{h}");
                    shown.set(theme, language, zoom);
                    shown.picture(&format!("{what}.png"));
                    shown.whole(&parts, &what);
                    let pane = shown.node("preview-content").bounds();
                    for id in parts {
                        let part = shown.node(id).bounds();
                        let free = pane.x + pane.w - part.x - part.w;
                        assert!(free >= 4., "{what}: {id} touches the edge: {free}");
                    }
                }
            }
        }
    }

    pub fn the_preview_is_never_cut() {
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        let base = std::env::temp_dir().join(format!("ferris-previewed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("lantern-books");
        for (path, text) in [
            ("README.md", README),
            ("docs/HELPERS.md", "# Notes\n"),
            ("img/logo.svg", LOGO),
            ("data/offers.json", OFFERS),
            ("data/stock.csv", STOCK),
            ("data/orders.csv", ORDERS),
        ] {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let root = root.canonicalize().unwrap();
        for (w, h) in [(1440., 900.), (1100., 760.), (1728., 1117.)] {
            let mut shown = Shown::new(&root, &base.join("settings.toml"), (w, h));
            shown.open(&root.join("README.md"), 9);
            for (theme, name) in [
                (ThemeId::FerrisIdeaDark, "dark"),
                (ThemeId::FerrisIdeaLight, "light"),
            ] {
                for (language, zoom) in [("en", 100), ("de", 100), ("en", 200)] {
                    // One picture of a larger window is enough.
                    if w > 1500. && (name, language, zoom) != ("dark", "en", 100) {
                        continue;
                    }
                    let what = format!("markdown-{name}-{language}-{zoom}-{w}x{h}");
                    shown.set(theme, language, zoom);
                    shown.picture(&format!("{what}.png"));
                    shown.whole(&["preview-content", "preview-truth"], &what);
                    let line = shown.node("preview-divider").bounds();
                    let beside = w > 1400. && zoom == 100;
                    assert_eq!(line.h > line.w, beside, "{what}: {line:?}");
                }
            }
        }
        data(&root, &base);
        tables(&root, &base);
        pictures(&root, &base);
        toolbar(&root, &base);
        let _ = std::fs::remove_dir_all(base);
    }
}
