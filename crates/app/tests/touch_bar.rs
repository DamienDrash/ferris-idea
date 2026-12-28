//! `SPEC-0319` v17 behaviour 45b, AK-29: a window that macOS watches for the Touch Bar closes without
//! ending the app. On a Mac with a Touch Bar, AppKit observes every responder of the window in front
//! and takes its observers away after the window closed. An observer is found by the class the
//! responder had when it came, so the content view must keep its class. The windows are never shown.
//! It has no test harness: windows need the main thread. [`main`] answers the listing and the filters
//! of `cargo test` and `cargo nextest` itself. A failure ends the program with a panic.

#[cfg(target_os = "macos")]
const NAME: &str = "a_window_watched_for_the_touch_bar_closes";

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let here = !has("--ignored");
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
    watched::a_window_watched_for_the_touch_bar_closes();
}

#[cfg(target_os = "macos")]
mod watched {
    use std::time::Duration;

    use gpui::{
        ActivationPolicy, AppContext, Application, Context, IntoElement, Render, Window,
        WindowOptions, div,
    };
    use objc2::{MainThreadMarker, Message, rc::Retained};
    use objc2_app_kit::{NSApplication, NSView};

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// The content view of the only window of this program.
    fn content_view() -> Retained<NSView> {
        let main = MainThreadMarker::new().expect("the main thread");
        let views: Vec<_> = NSApplication::sharedApplication(main)
            .windows()
            .iter()
            .filter_map(|w| w.contentView())
            .filter(|v| v.subviews().iter().any(|s| class(&s) == "GPUIView"))
            .collect();
        assert_eq!(views.len(), 1, "one window of the application");
        views[0].retain()
    }

    fn class(view: &NSView) -> String {
        view.class().name().to_string_lossy().into_owned()
    }

    pub fn a_window_watched_for_the_touch_bar_closes() {
        let platform = gpui_platform::current_platform(false);
        platform.set_activation_policy(ActivationPolicy::Accessory);
        Application::with_platform(platform).run(move |cx| {
            cx.spawn(async move |cx| {
                let handle = cx
                    .update(|cx| {
                        let options = WindowOptions {
                            show: false,
                            focus: false,
                            ..Default::default()
                        };
                        cx.open_window_sync(options, |_, cx| cx.new(|_| Empty))
                    })
                    .expect("a window");
                let content = content_view();
                let open = class(&content);
                handle.update(cx, |_, w, _| w.remove_window()).unwrap();
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                assert_eq!(class(&content), open, "the class changed on closing");
                // Its own class from the start, not one put on it afterwards.
                assert_eq!(open, "GPUIContentView");
                println!("test {} ... ok", super::NAME);
                // Quitting the app ends the process too, but also after a failure.
                std::process::exit(0);
            })
            .detach();
        });
        panic!("the app ended before the window closed");
    }
}
