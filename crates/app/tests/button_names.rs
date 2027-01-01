//! `SPEC-0061` v28 AK-49: names and keys under the icons of the side bars, words in the header, drawn
//! with the system's font without a window on the screen, in every language, at 100 % and at a zoom
//! of 150 %. A program of its own: language, theme and zoom are every window's.
//!
//! `FERRIS_IDEA_PICTURES=<folder>` also writes pictures of the window there.
//! It has no test harness: the system's font needs the main thread. [`main`] answers the listing and
//! the filters of `cargo test` and `cargo nextest` itself.

const NAME: &str = "names_are_whole_in_every_language_and_at_150_percent";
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
    shown::names_are_whole_in_every_language_and_at_150_percent();
    println!("test {NAME} ... ok");
}

#[cfg(target_os = "macos")]
mod shown {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use ferris_idea_ui::theme::ThemeId;
    use ferris_idea_ui::tool_windows::{Side, ToolWindow};
    use ferris_idea_workbench::appearance::{
        CurrentIdeSettings, IdeSettingsFile, set_ide_settings,
    };
    use ferris_idea_workbench::button_names::{Label, TEXT_SIZE, window_name};
    use ferris_idea_workbench::semantics::{self, Rect, Role};
    use ferris_idea_workbench::{WorkbenchView, palette};
    use gpui::{AnyWindowHandle, Entity, HeadlessAppContext, TextRun, font, px, size};

    const BAR: f32 = 52.;

    struct Shown {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        bench: Entity<WorkbenchView>,
        /// Names with a line that ends inside a word, without a hyphen.
        torn: Vec<String>,
    }

    impl Shown {
        fn new(root: &Path, settings: &Path, w: f32, h: f32) -> Self {
            let text = gpui_platform::current_platform(true).text_system();
            let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
                gpui_platform::current_headless_renderer()
            });
            cx.allow_parking();
            cx.update(|cx| {
                ferris_idea_workbench::fonts::register(cx);
                cx.set_global(IdeSettingsFile(settings.to_path_buf()));
                let ide = ferris_idea_core::IdeSettings::default();
                // As the application does: a process that never chose a language stays English.
                ferris_idea_workbench::language::apply_at_start(&ide);
                cx.set_global(CurrentIdeSettings(ide));
            });
            let root = root.to_path_buf();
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
                torn: Vec::new(),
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

        fn set(&mut self, language: &str, zoom: u16, names: bool) {
            self.cx.update(|cx| {
                let mut s = ferris_idea_workbench::appearance::ide_settings(cx);
                s.appearance.language = language.into();
                s.appearance.ide_zoom = zoom;
                s.appearance.button_names = names;
                set_ide_settings(s, cx).unwrap();
            });
            assert_eq!(
                ferris_idea_workbench::language::current_language(),
                language
            );
            let project = match language {
                "de" => "Projekt",
                "bg" => "Проект",
                "zh-CN" => "项目",
                _ => "Project",
            };
            if language != "en-XA" {
                assert_eq!(window_name(ToolWindow::Project), project);
            }
            self.draw();
        }

        fn act(&mut self, id: &str) {
            let bench = self.bench.clone();
            self.cx
                .update_window(self.window, |_, window, cx| {
                    bench.update(cx, |b, cx| b.menu_action(id, window, cx));
                })
                .unwrap();
            self.draw();
        }

        /// The described buttons: test id, bounds.
        fn buttons(&mut self, prefix: &str) -> Vec<(String, Rect)> {
            self.cx
                .update_window(self.window, |_, window, _| {
                    let tree = semantics::tree(semantics::window_id(window)).expect("a tree");
                    let said = tree
                        .iter()
                        .filter(|n| matches!(n.role(), Role::Button | Role::Switch));
                    said.filter_map(|n| {
                        let id = n.test_id()?;
                        id.starts_with(prefix).then(|| (id.to_owned(), n.bounds()))
                    })
                    .collect()
                })
                .unwrap()
        }

        fn picture(&mut self, name: &str) {
            let Some(dir) = std::env::var_os("FERRIS_IDEA_PICTURES") else {
                return;
            };
            self.draw();
            let image = self.cx.capture_screenshot(self.window).unwrap();
            image.save(PathBuf::from(dir).join(name)).unwrap();
        }

        /// Every bar as drawn: each button shows its name and key uncut inside the bar, over nothing
        /// else, and what is missing is in the list.
        fn check(&mut self, what: &str) -> usize {
            let bench = self.bench.clone();
            let mut hidden = 0;
            let width = self.measure();
            let (height, foot) = self
                .cx
                .update_window(self.window, |_, window, cx| {
                    let painted = bench.read(cx).painted_frame();
                    let foot = painted.iter().find(|(n, _)| *n == "status").unwrap().1.y;
                    (f32::from(window.viewport_size().height), foot)
                })
                .unwrap();
            assert!(foot < height);
            for side in [Side::Left, Side::Right] {
                let (labels, all, listed) = self
                    .cx
                    .update_window(self.window, |_, window, cx| {
                        let b = bench.read(cx);
                        let labels = b.side_bar_labels(side, window, cx);
                        (labels, b.stripe_windows(side), b.more_tool_windows_listed())
                    })
                    .unwrap();
                let drawn = self.buttons("stripe-");
                for w in all {
                    let id = format!("stripe-{}", w.id());
                    let at = drawn.iter().find(|(i, _)| *i == id).map(|(_, r)| *r);
                    let label = labels.iter().find(|(l, _)| *l == w).map(|(_, l)| l);
                    let (Some(at), Some(label)) = (at, label) else {
                        assert!(at.is_none() && label.is_none(), "{what}: {id} half there");
                        assert!(listed.contains(&w), "{what}: {id} is nowhere");
                        hidden += 1;
                        continue;
                    };
                    // All of the name, in its order.
                    let joined: String = label.name.concat().replace('-', "");
                    let whole = window_name(w).replace([' ', '-'], "");
                    assert_eq!(joined.replace(' ', ""), whole, "{what}");
                    let key = ferris_idea_workbench::keymaps::label(w.action());
                    assert_eq!(label.key.concat(), key, "{what}: {id}");
                    for line in label.name.iter().chain(&label.key) {
                        let wide = width(line);
                        assert!(wide <= at.w, "{what}: {line:?} is {wide} in {at:?}");
                    }
                    let lines = (label.name.len() + label.key.len()) as f32;
                    assert!(at.h >= 16. + lines * 13., "{what}: {id} {at:?}");
                    assert!(
                        at.y >= 32. && at.y + at.h <= foot + 0.5,
                        "{what}: {id} {at:?}"
                    );
                }
                for (i, (id, a)) in drawn.iter().enumerate() {
                    assert!(a.w <= BAR, "{what}: {id} {a:?}");
                    for (other, b) in &drawn[i + 1..] {
                        let over = a.intersect(b).is_some_and(|r| r.w > 0.1 && r.h > 0.1);
                        assert!(!over, "{what}: {id} {a:?} over {other} {b:?}");
                    }
                }
            }
            for w in ToolWindow::ALL {
                let label = Label::of(w, BAR, &width);
                self.no_word_is_torn(w, &label.name, what);
            }
            hidden
        }

        /// Every line but the last of a name ends at a space or with a hyphen; Chinese breaks between
        /// any two characters. The made-up long names of en-XA have no hyphenation points.
        fn no_word_is_torn(&mut self, w: ToolWindow, lines: &[String], what: &str) {
            if what.starts_with("en-XA") {
                return;
            }
            let whole = window_name(w);
            let mut rest = whole.as_str();
            for line in &lines[..lines.len() - 1] {
                let part = rest.strip_prefix(line.as_str());
                let hyphen = part.is_none();
                let part = part.or_else(|| rest.strip_prefix(line.trim_end_matches('-')));
                let part = part.unwrap_or_else(|| panic!("{what}: {line:?} in {whole:?}"));
                let chinese = !line.ends_with(|c: char| c < '\u{2e80}');
                if !(hyphen || chinese || line.ends_with('-') || part.starts_with(' ')) {
                    self.torn.push(format!("{what}: {lines:?}"));
                }
                rest = part.trim_start();
            }
        }

        /// The width of a text in the font of the bars.
        fn measure(&mut self) -> impl Fn(&str) -> f32 + use<> {
            let system = self
                .cx
                .update_window(self.window, |_, window, _| window.text_system().clone())
                .unwrap();
            move |text| {
                let run = TextRun {
                    len: text.len(),
                    font: font(".SystemUIFont"),
                    color: gpui::black(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = system.shape_line(text.to_owned().into(), px(TEXT_SIZE), &[run], None);
                f32::from(line.width())
            }
        }
    }

    fn project() -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("ferris-button-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("bookshop");
        std::fs::create_dir_all(root.join("src/shop")).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(root.join("pom.xml"), "<project/>\n").unwrap();
        std::fs::write(
        root.join("src/shop/Discount.java"),
        "package shop;\n\npublic final class Discount {\n    public static int apply(int cents, int books) {\n        return books > 3 ? cents * 90 / 100 : cents;\n    }\n}\n",
    )
    .unwrap();
        let base = base.canonicalize().unwrap();
        (base.join("bookshop"), base.join("settings.toml"))
    }

    pub fn names_are_whole_in_every_language_and_at_150_percent() {
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        let (root, settings) = project();
        let mut small = Shown::new(&root, &settings, 1100., 760.);
        for (language, zoom) in [
            ("en", 100),
            ("de", 100),
            ("bg", 100),
            ("zh-CN", 100),
            ("en-XA", 100),
        ] {
            small.set(language, zoom, true);
            let hidden = small.check(&format!("{language} at {zoom} %, 1100 x 760"));
            eprintln!("{language} 1100x760: {hidden} under More");
            // The decision's count: 10 of 11 places at the left, all 4 at the right.
            assert!(hidden <= 1 || language == "en-XA", "{language}: {hidden}");
        }
        assert!(small.torn.is_empty(), "{:#?}", small.torn);
        drop(small);
        let mut large = Shown::new(&root, &settings, 1440., 900.);
        for (language, zoom) in [
            ("en", 100),
            ("en", 150),
            ("de", 150),
            ("bg", 150),
            ("zh-CN", 150),
        ] {
            large.set(language, zoom, true);
            let hidden = large.check(&format!("{language} at {zoom} %, 1440 x 900"));
            eprintln!("{language} {zoom} 1440x900: {hidden} under More");
            // The words are inside the header, beside each other.
            let mut row = large.buttons("save-button");
            row.extend(large.buttons("run-button"));
            row.extend(large.buttons("debug-button"));
            assert_eq!(row.len(), 3);
            for pair in row.windows(2) {
                assert!(pair[0].1.x + pair[0].1.w <= pair[1].1.x, "{row:?}");
            }
            assert!(
                row.iter().all(|(_, r)| r.w > 34.),
                "{language} {zoom}: {row:?}"
            );
        }
        assert!(large.torn.is_empty(), "{:#?}", large.torn);
        let bench = large.bench.clone();
        let file = root.join("src/shop/Discount.java");
        large
            .cx
            .update_window(large.window, |_, window, cx| {
                bench.update(cx, |b, cx| b.open(&file, window, cx));
            })
            .unwrap();
        large.act(ToolWindow::Problems.action());
        for (theme, name) in [
            (ThemeId::FerrisIdeaDark, "dark"),
            (ThemeId::FerrisIdeaLight, "light"),
        ] {
            palette::set_current_theme(theme);
            for (language, zoom, names) in [
                ("en", 100, true),
                ("de", 100, true),
                ("de", 150, true),
                ("en", 100, false),
            ] {
                large.set(language, zoom, names);
                palette::set_current_theme(theme);
                let state = if names { "after" } else { "before" };
                large.picture(&format!("{state}-{name}-{language}-{zoom}.png"));
            }
        }
        // A classic theme, and compact mode: the bars are as wide and as readable.
        palette::set_current_theme(ThemeId::Dark);
        large.set("de", 100, true);
        large.check("the classic dark theme");
        large.picture("after-classic-dark-de-100.png");
        large.cx.update(|cx| {
            let mut s = ferris_idea_workbench::appearance::ide_settings(cx);
            s.appearance.compact_mode = true;
            set_ide_settings(s, cx).unwrap();
        });
        large.draw();
        large.check("the classic dark theme, compact");
        large.picture("after-compact-classic-dark-de-100.png");
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
