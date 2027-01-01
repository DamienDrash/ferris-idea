//! `SPEC-0392` AK-13 and behaviour 25: the overview drawn with the system's fonts without a window on
//! the screen, dark and light, at both sizes, and with the long made-up texts at a zoom of 150 %:
//! what is needed to decide is never cut. The agents are fakes (a shell script, no model).
//!
//! `FERRIS_IDEA_PICTURES=<folder>` also writes pictures of the window there. No test harness: the
//! system's font needs the main thread (as in `button_names`).

const NAME: &str = "what_a_decision_needs_is_never_cut";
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
    shown::what_a_decision_needs_is_never_cut();
    println!("test {NAME} ... ok");
}

#[cfg(target_os = "macos")]
mod shown {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use ferris_idea_core::agent_host::{self, AgentDef, AgentHost, AgentState};
    use ferris_idea_ui::theme::ThemeId;
    use ferris_idea_uidriver::tree::UiNode;
    use ferris_idea_workbench::appearance::{
        CurrentIdeSettings, IdeSettingsFile, ide_settings, set_ide_settings,
    };
    use ferris_idea_workbench::{WorkbenchView, palette, semantics};
    use gpui::{AnyWindowHandle, AppContext, Entity, HeadlessAppContext, px, size};

    const FAKE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../workbench/tests/fixtures/fake-acp-overview.sh"
    );

    /// An agent in a project without a window that asked to run a command.
    struct Asking {
        host: Arc<AgentHost>,
        id: String,
        root: PathBuf,
    }

    impl Asking {
        fn new(root: &Path, command: &str) -> Self {
            std::fs::create_dir_all(root).unwrap();
            std::fs::write(root.join("command.json"), command).unwrap();
            let def = AgentDef {
                id: "fake".into(),
                name: Some("Claude Code".into()),
                command: "/bin/sh".into(),
                args: vec![FAKE.into()],
                env: vec![],
                sandbox: Default::default(),
                env_from_vault: Default::default(),
                worktree: false,
                adapter: Default::default(),
            };
            let host = agent_host::shared(root);
            let plan = agent_host::plan(&def, root, |n| std::env::var_os(n)).unwrap();
            let id = host.start(&def, plan, 4).unwrap();
            let me = Self {
                host,
                id,
                root: root.to_owned(),
            };
            me.wait(|s| s.state == AgentState::WaitingForInput);
            me.host.prompt(&me.id, "go").unwrap();
            me.wait(|s| !s.pending_approvals.is_empty());
            me
        }

        fn wait(&self, done: impl Fn(&agent_host::AgentSnapshot) -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            while !done(&self.host.snapshot(&self.id).unwrap()) {
                assert!(Instant::now() < end, "timed out");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        fn number(&self) -> u64 {
            self.host.snapshot(&self.id).unwrap().pending_approvals[0].request
        }

        fn row(&self) -> String {
            let root = self.root.display();
            format!("overview-wait-{root}-{}-{}", self.id, self.number())
        }
    }

    impl Drop for Asking {
        fn drop(&mut self) {
            let _ = self.host.stop(&self.id);
        }
    }

    struct Shown {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        bench: Entity<WorkbenchView>,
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
                ide.ai.enabled = true;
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
            let bench = me.bench.clone();
            me.cx
                .update_window(me.window, |_, window, cx| {
                    bench.update(cx, |b, cx| b.menu_action("FerrisIDEA.Overview", window, cx));
                })
                .unwrap();
            me
        }

        /// Draws it until zoom, language and what was read are there, and the rows are armed.
        fn draw(&mut self) {
            for _ in 0..6 {
                self.cx.run_until_parked();
                self.cx
                    .update_window(self.window, |_, window, cx| window.draw(cx).clear(cx))
                    .unwrap();
                self.cx.advance_clock(Duration::from_millis(300));
            }
        }

        fn node(&mut self, id: &str) -> Option<UiNode> {
            self.cx
                .update_window(self.window, |_, window, _| {
                    let tree = semantics::tree(semantics::window_id(window))?;
                    tree.iter().find(|n| n.test_id() == Some(id)).cloned()
                })
                .unwrap()
        }

        fn set(&mut self, theme: ThemeId, language: &str, zoom: u16, rows: &[String]) {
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
            let end = Instant::now() + Duration::from_secs(20);
            loop {
                self.draw();
                if rows.iter().all(|r| self.node(r).is_some()) {
                    return;
                }
                assert!(Instant::now() < end, "timed out: {rows:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        /// Every part a decision needs is as wide as the list lets it be seen, inside its row, and the
        /// row has room in the list: Allow Once works only on a row that is seen whole.
        fn check(&mut self, row: &str, what: &str) {
            let list = self.node("overview-list").unwrap().node.bounds().unwrap();
            let all = self.node(row).unwrap().node.bounds().unwrap();
            assert!(all.height() <= list.height(), "{what}: {all:?} in {list:?}");
            for part in [
                "text",
                "folder",
                "warning-0",
                "refuse",
                "allow",
                "open",
                "note",
            ] {
                let id = format!("{row}-{part}");
                let n = self.node(&id).unwrap_or_else(|| panic!("{what}: {id}"));
                let b = n.node.bounds().unwrap();
                let inside = b.x0 >= all.x0 - 0.5
                    && b.x1 <= all.x1 + 0.5
                    && b.y0 >= all.y0 - 0.5
                    && b.y1 <= all.y1 + 0.5
                    && b.x1 <= list.x1 + 0.5;
                assert!(inside, "{what}: {id} {b:?} in {all:?}, {list:?}");
            }
        }

        fn picture(&mut self, name: &str) {
            let Some(dir) = std::env::var_os("FERRIS_IDEA_PICTURES") else {
                return;
            };
            let image = self.cx.capture_screenshot(self.window).unwrap();
            image.save(PathBuf::from(dir).join(name)).unwrap();
        }
    }

    pub fn what_a_decision_needs_is_never_cut() {
        semantics::set_consumer(semantics::Consumer::SelfTest, true);
        let base = std::env::temp_dir().join(format!("ferris-overview-{:05}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("bookshop")).unwrap();
        let base = base.canonicalize().unwrap();
        let own = base.join("bookshop");
        std::fs::write(own.join("notes.txt"), "hello\n").unwrap();
        let asking = [
            Asking::new(
                &base.join("warehouse"),
                r#""rm -r target/debug/deps && cargo test --workspace --no-fail-fast --all-features --locked""#,
            ),
            Asking::new(&base.join("letters"), r#"["rm","-r","out"]"#),
        ];
        let rows: Vec<String> = asking.iter().map(Asking::row).collect();
        for (w, h) in [(1100., 760.), (1440., 900.)] {
            let mut shown = Shown::new(&own, &base.join("settings.toml"), (w, h));
            for (theme, name) in [
                (ThemeId::FerrisIdeaDark, "dark"),
                (ThemeId::FerrisIdeaLight, "light"),
            ] {
                for (language, zoom) in [("en", 100), ("de", 100), ("en-XA", 100), ("en-XA", 150)] {
                    let what = format!("{name}-{language}-{zoom}-{w}x{h}");
                    shown.set(theme, language, zoom, &rows);
                    shown.picture(&format!("{what}.png"));
                    for row in &rows {
                        shown.check(row, &what);
                    }
                }
            }
        }
        drop(asking);
        let _ = std::fs::remove_dir_all(base);
    }
}
