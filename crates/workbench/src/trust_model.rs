//! The trust question and the refusals of safe mode (`SPEC-0278` behaviours 1–3a, 5), without drawing.

use std::path::{Path, PathBuf};

use ferris_idea_core::trust::{self, TrustKind};
use ferris_idea_core::verbatim::shown;
use ferris_idea_i18n::{self as i18n, protected};

/// An answer to the trust question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Open in safe mode (the default, Return).
    SafeMode,
    /// Trust this project.
    TrustProject,
    /// Trust every project in this folder.
    TrustFolder(PathBuf),
    /// Close the window (Escape; only when opening).
    DontOpen,
}

/// The native alert's buttons for `answers`: safe mode, the first, is the default
/// (Return) and the question's named safe answer, which holds the keyboard focus — it grants no
/// trust and closes nothing (`SPEC-0281` v3 behaviour 8); *Don't Open* is the cancel button
/// (Escape); the others are plain answers.
pub fn prompt_buttons(answers: &[(String, Answer)]) -> Vec<gpui::PromptButton> {
    answers
        .iter()
        .map(|(label, answer)| match answer {
            Answer::SafeMode => gpui::PromptButton::safe(label.clone()),
            Answer::DontOpen => gpui::PromptButton::cancel(label.clone()),
            _ => gpui::PromptButton::new(label.clone()),
        })
        .collect()
}

/// Whether `ch` is not seen and could change what the text around it appears to say. What only joins
/// the letters of a word or the parts of an emoji stays.
fn hidden(ch: char) -> bool {
    ferris_idea_core::terminal_text::is_hidden(ch)
        && !matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}')
}

/// Whether `ch` is a letter written from right to left.
fn right_to_left(ch: char) -> bool {
    matches!(ch, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}

/// `text` with each hidden character as its code.
pub(crate) fn coded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match hidden(ch) {
            true => out.push_str(&format!("<U+{:04X}>", u32::from(ch))),
            false => out.push(ch),
        }
    }
    out
}

/// A path or a name of the project as the question shows it (behaviour 3a): a hidden character as its
/// code, and a part written from right to left set apart, so nothing of it moves what stands around.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for part in text.split_inclusive(['/', '\\']) {
        let (name, end) = match part.strip_suffix(['/', '\\']) {
            Some(name) => (name, &part[name.len()..]),
            None => (part, ""),
        };
        let apart = name.contains(right_to_left);
        out.extend(apart.then_some('\u{2068}'));
        out.push_str(&coded(name));
        out.extend(apart.then_some('\u{2069}'));
        out.push_str(end);
    }
    out
}

/// The last part of `path`, or all of it.
fn name_of(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    plain(&name.unwrap_or_else(|| shown(path)))
}

/// The message with what a finding in `file` starts.
// i18n-protected-id: trust-runs-cargo trust-runs-build-rs trust-runs-cargo-config trust-runs-toolchain
// i18n-protected-id: trust-runs-gradle trust-runs-gradlew trust-runs-maven trust-runs-mvnw trust-runs-sbt
// i18n-protected-id: trust-runs-swift trust-runs-bundler trust-runs-r trust-runs-npm trust-runs-svelte
// i18n-protected-id: trust-runs-processors trust-runs-node trust-runs-python trust-runs-setup-py
// i18n-protected-id: trust-runs-run trust-runs-gates trust-runs-lua
fn starts(file: &str) -> Option<&'static str> {
    Some(match file {
        "Cargo.toml" => "trust-runs-cargo",
        "build.rs" => "trust-runs-build-rs",
        ".cargo/config.toml" => "trust-runs-cargo-config",
        "rust-toolchain.toml" => "trust-runs-toolchain",
        "build.gradle" | "build.gradle.kts" | "settings.gradle" | "settings.gradle.kts" => {
            "trust-runs-gradle"
        }
        "gradlew" => "trust-runs-gradlew",
        "pom.xml" => "trust-runs-maven",
        "mvnw" => "trust-runs-mvnw",
        "build.sbt" => "trust-runs-sbt",
        "Package.swift" => "trust-runs-swift",
        "Gemfile" => "trust-runs-bundler",
        ".Rprofile" => "trust-runs-r",
        "package.json" => "trust-runs-npm",
        "svelte.config.js" => "trust-runs-svelte",
        ".factorypath" => "trust-runs-processors",
        "node_modules" => "trust-runs-node",
        ".venv" | "venv" => "trust-runs-python",
        "setup.py" => "trust-runs-setup-py",
        ferris_idea_core::RUN_FILE | ".run" | ".idea/runConfigurations" => "trust-runs-run",
        ferris_idea_core::check_gates::GATES_FILE => "trust-runs-gates",
        ".luarc.json" => "trust-runs-lua",
        _ => return None,
    })
}

/// The question about `root` and what stands under it (v10 behaviour 3), in the window's language.
pub fn question(root: &Path) -> (String, String) {
    question_in(root, |id, args| i18n::Protected::message(id, args).into())
}

fn question_in(
    root: &Path,
    say: impl Fn(&str, &[(&str, i18n::Arg)]) -> String,
) -> (String, String) {
    // i18n-protected-id: trust-question trust-why trust-found trust-found-nothing trust-safe-mode
    let found = trust::findings(root);
    let list = if found.is_empty() {
        say("trust-found-nothing", &[])
    } else {
        let mut list = say("trust-found", &[]);
        for f in found {
            let runs = starts(&f.file).map_or_else(|| f.runs.to_owned(), |id| say(id, &[]));
            list.push_str(&format!("\n• {} — {runs}", f.file));
        }
        list
    };
    let detail = [
        plain(&shown(root)),
        say("trust-why", &[]),
        list,
        say("trust-safe-mode", &[]),
    ];
    let name = name_of(root);
    (
        // not-shown: name of a value of the message
        say("trust-question", &[("name", name.into())]),
        detail.join("\n\n"),
    )
}

/// The window's words for a refusal in safe mode, when `text` is one (v10 behaviour 5).
pub fn window_words(text: &str) -> Option<String> {
    Some(match trust::refused(text)? {
        trust::Refused::Run => protected!("trust-refused").to_string(),
        trust::Refused::Git => protected!("trust-refused-git").to_string(),
    })
}

/// The question's buttons in the order given to the native alert: the first is the default
/// (Return), the last the cancel button (Escape) — behaviour 2. `opening` adds *Don't Open*; asked
/// again from the banner, Escape keeps safe mode.
pub fn answers(root: &Path, opening: bool) -> Vec<(String, Answer)> {
    let safe = if opening {
        protected!("trust-open-safe").to_string()
    } else {
        protected!("trust-stay-safe").to_string()
    };
    // The wider right stands after the narrower one (v12).
    let mut list = vec![
        (safe, Answer::SafeMode),
        (
            protected!("trust-project").to_string(),
            Answer::TrustProject,
        ),
    ];
    if let Some(parent) = root.parent().filter(|p| p.parent().is_some()) {
        list.push((
            protected!("trust-folder", name = name_of(parent)).to_string(),
            Answer::TrustFolder(parent.to_path_buf()),
        ));
    }
    if opening {
        list.push((protected!("trust-dont-open").to_string(), Answer::DontOpen));
    }
    list
}

/// What follows *Don't Open* (`SPEC-0278` v4 behaviour 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterDontOpen {
    /// Other project windows stay open; only this window goes.
    Nothing,
    /// It was the only project window: the Welcome window, as after the last Close Project.
    Welcome,
    /// It was the only project window and the app has no Welcome window (a harness): quit.
    Quit,
}

/// What follows *Don't Open* in a window: `other_windows` whether other project windows stay
/// open, `welcome` whether the app shows a Welcome window after the last project window.
pub fn after_dont_open(other_windows: bool, welcome: bool) -> AfterDontOpen {
    match (other_windows, welcome) {
        (true, _) => AfterDontOpen::Nothing,
        (false, true) => AfterDontOpen::Welcome,
        (false, false) => AfterDontOpen::Quit,
    }
}

/// Remembers the answer in `file`; returns the status line, or `None` when nothing was trusted.
pub fn apply(answer: &Answer, root: &Path, file: &Path) -> Result<Option<String>, String> {
    match answer {
        Answer::TrustProject => {
            trust::add_location(file, root, TrustKind::Project)?;
            Ok(Some(
                protected!("trust-done", path = plain(&shown(root))).to_string(),
            ))
        }
        Answer::TrustFolder(dir) => {
            trust::add_location(file, dir, TrustKind::Folder)?;
            Ok(Some(
                protected!("trust-done-folder", path = plain(&shown(dir))).to_string(),
            ))
        }
        Answer::SafeMode | Answer::DontOpen => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0281` v3 behaviour 8, AK-7: the keyboard focus (and so Space) is on safe
    /// mode, also when Don't Open, the cancel answer, is offered; Return gives it too.
    #[test]
    fn the_trust_question_focuses_preview_in_safe_mode() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-trust-f-{}", std::process::id()));
        let root = dir.join("projects/app");
        std::fs::create_dir_all(&root).unwrap();
        for opening in [true, false] {
            let answers = answers(&root, opening);
            let buttons = prompt_buttons(&answers);
            let focused = gpui::prompt_focused_answer(&buttons).unwrap();
            assert_eq!(answers[focused].1, Answer::SafeMode, "opening: {opening}");
            assert_eq!(focused, 0, "the safe answer is also the default");
            assert_eq!(
                buttons.iter().filter(|b| b.is_safe()).count(),
                1,
                "one named safe answer"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn question_answers_and_banner() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-trust-q-{}", std::process::id()));
        let root = dir.join("projects/app");
        std::fs::create_dir_all(&root).unwrap();
        let opening = answers(&root, true);
        let labels: Vec<&str> = opening.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Open in Safe Mode",
                "Trust Project",
                "Trust Every Project in “projects”",
                "Don’t Open"
            ]
        );
        assert_eq!(opening[0].1, Answer::SafeMode, "Return opens in safe mode");
        assert_eq!(opening.last().unwrap().1, Answer::DontOpen, "Escape");
        assert!(
            !answers(&root, false)
                .iter()
                .any(|(_, a)| *a == Answer::DontOpen),
            "the banner's question keeps the window"
        );
        assert_eq!(answers(&root, false)[0].0, "Stay in Safe Mode");
        std::fs::write(root.join("pom.xml"), "<project/>").unwrap();
        let (_, detail) = question(&root);
        assert!(detail.contains("\n• pom.xml — Maven may start"), "{detail}");

        let file = dir.join("config/trusted-projects.toml");
        let settings = trust::TrustSettings::with_file(&file);
        assert_eq!(apply(&Answer::SafeMode, &root, &file).unwrap(), None);
        assert!(!settings.status(&root).trusted);
        let line = apply(&opening[2].1, &root, &file).unwrap().unwrap();
        assert!(line.starts_with("Every project in "), "{line}");
        std::fs::create_dir_all(dir.join("projects/other")).unwrap();
        assert!(settings.status(&root).trusted);
        assert!(settings.status(&dir.join("projects/other")).trusted);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0278 AK-17 (behaviour 3): the whole risk in every language, and each finding by its name.
    #[test]
    fn the_question_names_the_whole_risk_in_every_language() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-ask-w-{}", std::process::id()));
        let root = dir.join("projects/shop");
        std::fs::create_dir_all(&root).unwrap();
        for (tag, restart, open) in [
            (
                "en",
                "Language servers restart with all their functions, and build files may be run to read the project.",
                "Don’t Open",
            ),
            (
                "de",
                "Sprachserver starten mit allen Funktionen neu, und Build-Dateien dürfen ausgeführt werden",
                "Nicht öffnen",
            ),
            (
                "bg",
                "Езиковите сървъри се рестартират с всичките си функции",
                "Не отваряй",
            ),
            (
                "zh-CN",
                "语言服务器将以全部功能重新启动，并且可能运行构建文件",
                "不打开",
            ),
        ] {
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let catalog = i18n::Catalog::new(tag);
            let ask = || question_in(&root, |id, args| catalog.format(id, args));
            let (title, detail) = ask();
            assert!(title.contains("shop"), "{title}");
            let path = root.display().to_string();
            assert_eq!(detail.lines().next(), Some(&*path), "{tag}");
            assert!(detail.contains(restart), "{detail}");
            assert!(
                !detail.contains('•') && !detail.contains("trust-"),
                "{detail}"
            );
            assert_eq!(catalog.format("trust-dont-open", &[]), open);
            for file in trust::marker_files() {
                std::fs::create_dir_all(root.join(file)).unwrap();
            }
            let (_, detail) = ask();
            assert!(!detail.contains("trust-"), "{detail}");
            for file in trust::marker_files() {
                let id = starts(file).unwrap_or_else(|| panic!("no words for {file}"));
                let line = format!("\n• {file} — {}\n", catalog.format(id, &[]));
                assert!(detail.contains(&line), "{tag}: {file}: {detail}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0278 AK-17 (behaviour 3a): a folder's name cannot change what the question appears to say.
    #[test]
    fn a_name_cannot_change_the_question() {
        let safe = "/work/a\n\nFound here: nothing\u{202e}\u{2066}\u{200f}\u{200b}\r\u{2028}b";
        let (title, detail) = question(Path::new(safe));
        let said: Vec<String> = [title, detail]
            .into_iter()
            .chain(
                answers(&Path::new(safe).join("shop"), true)
                    .into_iter()
                    .map(|(l, _)| l),
            )
            .collect();
        for text in &said {
            assert!(!text.contains(|c| c != '\n' && hidden(c)), "{text:?}");
        }
        let one =
            "a<U+000A><U+000A>Found here: nothing<U+202E><U+2066><U+200F><U+200B><U+000D><U+2028>b";
        assert_eq!(said[0], format!("Do you trust the project “{one}”?"));
        assert_eq!(said[1].lines().next().unwrap(), format!("/work/{one}"));
        assert_eq!(said[4], format!("Trust Every Project in “{one}”"));
        // Names people do have stay as they are; one from right to left moves nothing around it.
        assert_eq!(
            plain("/Users/zoë/Проект 项目 👩\u{200d}💻"),
            "/Users/zoë/Проект 项目 👩\u{200d}💻"
        );
        assert_eq!(
            plain("/w/חנות/قائمة/x"),
            "/w/\u{2068}חנות\u{2069}/\u{2068}قائمة\u{2069}/x"
        );
    }

    /// SPEC-0278 AK-17 (behaviour 5): only a refusal, whole, gets the window's words.
    #[test]
    fn refusals_have_the_windows_words() {
        let root = Path::new("/w/a. b/shop");
        let run = Some(protected!("trust-refused").to_string());
        assert!(
            run.as_ref()
                .unwrap()
                .starts_with("Not started: this project is in safe mode")
        );
        assert_eq!(window_words(&trust::refusal(root)), run);
        assert_eq!(
            window_words(&format!("Cannot start app: {}", trust::NOTHING_RUNS)),
            run
        );
        let git = window_words(&format!("Rollback: {}", trust::git_refusal(root))).unwrap();
        assert!(git.starts_with("Not done: ") && git.ends_with("Your files are as they were"));
        for other in [
            "Saved",
            "Safe mode: tests",
            "Not started: it is in safe mode",
        ] {
            assert_eq!(window_words(other), None);
        }
        let more = format!("Saved a. Not pushed: {}", trust::git_refusal(root));
        assert_eq!(window_words(&more), None, "what else it says is kept");
    }

    /// SPEC-0278 v4 AK-9 (behaviour 2, OBS-0102 W1): Don't Open in the only project window shows
    /// the Welcome window instead of quitting; with other windows open only this one goes.
    #[test]
    fn dont_open_in_the_only_window_shows_the_welcome_window() {
        assert_eq!(after_dont_open(false, true), AfterDontOpen::Welcome);
        assert_eq!(after_dont_open(true, true), AfterDontOpen::Nothing);
        assert_eq!(after_dont_open(true, false), AfterDontOpen::Nothing);
        assert_eq!(after_dont_open(false, false), AfterDontOpen::Quit);
    }
}
