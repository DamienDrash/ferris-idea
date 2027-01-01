//! Safe mode in the workbench: whether it holds something back, the refusal of a press and the
//! banner (`SPEC-0278` behaviours 5e and 7).

use ferris_idea_core::trust;
use ferris_idea_i18n::protected;

use super::bars::measure;
use super::*;
use crate::held_back::{Held, LINES, banner_words, shield};

/// How the keyboard reaches Trust Project… from the safe-mode banner (`SPEC-0278` behaviour 7a):
/// Find Action's key in the keymap in use; nothing without one.
fn trust_keys() -> Option<String> {
    let key = crate::keymaps::label("GotoAction");
    // The title as Find Action lists it.
    let (title, _) = ferris_idea_ui::menus::menu_title("TrustProject")?;
    (!key.is_empty()).then(|| protected!("trust-by-key", key = key, title = title).to_string())
}

impl WorkbenchView {
    /// Whether the project, here or on its host, is in safe mode.
    pub(super) fn in_safe_mode(&self) -> bool {
        self.remote_untrusted() || self.held_here()
    }

    /// The same for a project whose files and programs are on this machine.
    fn held_here(&self) -> bool {
        self.safe_mode && !self.files_elsewhere()
    }

    /// Whether a press is refused: the trust is read again, it may have changed outside the window.
    pub(super) fn refuses(&mut self, cx: &mut Context<Self>) -> bool {
        self.refresh_trust(cx);
        self.in_safe_mode()
    }

    /// The same for what starts on this machine; a host refuses by itself.
    pub(super) fn refuses_here(&mut self, cx: &mut Context<Self>) -> bool {
        self.refuses(cx) && self.held_here()
    }

    /// Refuses a press on what safe mode holds back: nothing starts, is saved or asked. The window
    /// says it in its words, with "Trust Project…" (behaviour 5).
    pub(super) fn refuse_held(&mut self, held: Held, cx: &mut Context<Self>) {
        self.next_action();
        let root = match self.remote_project() {
            Some((_, folder)) => PathBuf::from(folder),
            None => self.root.clone(),
        };
        self.status = Some(match held {
            Held::Start => trust::refusal(&root),
            Held::Git => trust::git_refusal(&root),
        });
        cx.notify();
    }

    /// Tells the Commit window when the project gets or loses its trust. Asked in every frame.
    pub(super) fn commit_follows_trust(&self, cx: &mut Context<Self>) {
        let held = self.in_safe_mode();
        if let Some(view) = self.commit.clone()
            && view.read(cx).held() != held
        {
            cx.defer(move |cx| view.update(cx, |v, cx| v.set_held(held, cx)));
        }
    }

    /// The banner above the editors of a project in safe mode, here or on a host (behaviour 7).
    pub(super) fn safe_mode_banner(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        if !self.in_safe_mode() {
            return None;
        }
        let whole = if self.remote_untrusted() {
            self.remote_trust_text()
        } else {
            protected!("trust-banner").to_string()
        };
        let p = Palette::current();
        let rem = f32::from(window.rem_size());
        let (text, small) = (0.875 * rem, 0.75 * rem);
        let gap = 0.5 * rem;
        let button = protected!("answer-trust").to_string();
        let keys = trust_keys();
        let wide = measure(window, text);
        // Both edges, the shield, the button with its edges, and the gaps between.
        let taken = 1.5 * rem + 16. + wide(&button) + 30. + 2. * gap;
        let note = |k: &String| measure(window, small)(k) + gap;
        let short = protected!("trust-banner-short").to_string();
        let (said, noted) = banner_words(
            &whole,
            &short,
            keys.as_ref().map_or(0., note),
            self.banner_width.get() - taken,
            wide,
        );
        let said = said.to_owned();
        let width = self.banner_width.clone();
        let measured = gpui::canvas(
            move |b, window, _| {
                let now = f32::from(b.size.width);
                if (width.replace(now) - now).abs() > 0.5 {
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        );
        Some(
            div()
                .id("safe-mode-banner")
                .relative()
                .px_3()
                .py_1()
                .flex()
                .items_center()
                .gap_2()
                .bg(c(p.popup))
                .border_b_1()
                .border_color(c(p.separator))
                .child(measured.absolute().top_0().left_0().size_full())
                .semantics(
                    Semantics::new(Role::Status)
                        .name(whole)
                        .test_id("safe-mode-banner"),
                )
                .child(shield(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .line_clamp(LINES)
                        .text_color(c(p.ui_text))
                        .child(said),
                )
                .children(keys.filter(|_| noted).map(|keys| {
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(keys)
                }))
                .child(
                    crate::metrics::button("trust-project", button.clone(), false)
                        .map(crate::welcome_view::stop)
                        .semantics(
                            Semantics::new(Role::Button)
                                .name(button)
                                .test_id("trust-project")
                                .action(AxAction::Click)
                                .effects(&[Effect::Trust])
                                .reserved(Reserved::Trust),
                        )
                        .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                            this.trust_action(window, cx);
                        })),
                ),
        )
    }
}
