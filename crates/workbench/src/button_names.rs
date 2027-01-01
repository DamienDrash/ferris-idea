//! The names of the tool windows in the window's language, and how a name and a key stand under an
//! icon of the side bars (`SPEC-0061` v28 behaviour 75).

use ferris_idea_i18n as i18n;
use ferris_idea_ui::theme::{Rgba, contrast, over};
use ferris_idea_ui::tool_windows::ToolWindow;

use crate::palette::{Palette, TEXT_CONTRAST};
use crate::toolbar_fit::{Group, fit_with};

/// The action of the switch.
pub const SWITCH: &str = "FerrisIDEA.ButtonNames";
/// Size of a name and a key under an icon.
pub const TEXT_SIZE: f32 = 11.;
/// Height of one line of them.
pub const LINE: f32 = 13.;
/// Space over the icon, between icon and name, and under the last line.
const SPACE: [f32; 3] = [4., 2., 4.];
/// Space beside the text.
const BESIDE: f32 = 1.;
/// Where a translation allows a hyphen (`{"\u00AD"}` in the message files).
const HYPHEN: char = '\u{ad}';

// i18n-id: window-project window-commit window-git window-problems window-run window-debug
// i18n-id: window-services window-terminal window-database window-build window-plugins window-structure
// i18n-id: window-find window-find-in-files window-endpoints window-spring window-ai-chat window-python
// i18n-id: window-containers window-profiler window-remote window-bookmarks window-todo window-tickets
// i18n-id: window-cockpit window-memory window-knowledge window-change-sets window-session-history
// i18n-id: window-notifications
fn message(w: ToolWindow) -> String {
    i18n::message(&format!("window-{}", w.id().replace('_', "-")))
}

/// The name of `w` in the window's language: in its header, its button and every list.
pub fn window_name(w: ToolWindow) -> String {
    message(w).replace(HYPHEN, "")
}

/// Actions Search Everywhere also finds by their name in the window's language, as `(id, title)`:
/// those of the tool windows and the switch. The English titles it knows itself.
pub fn search_titles() -> Vec<(String, String)> {
    let windows = ToolWindow::ALL
        .into_iter()
        .map(|w| (w.action(), window_name(w), w.title()));
    let switch = i18n::t!("settings-appearance-button-names");
    windows
        .chain([(SWITCH, switch, "Button Names")]) // not-shown: the English title the name is compared with
        .filter(|(_, name, english)| name != english)
        .map(|(id, name, _)| (id.to_owned(), name))
        .collect()
}

/// The lines under an icon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Label {
    /// The name.
    pub name: Vec<String>,
    /// The key, empty without one.
    pub key: Vec<String>,
}

impl Label {
    /// The lines of `w` in a button `width` wide; `measure` gives the width of a text.
    pub fn of(w: ToolWindow, width: f32, measure: impl Fn(&str) -> f32) -> Self {
        let key = crate::keymaps::label(w.action());
        Self::new(&message(w), &key, width, measure)
    }

    /// The lines of `name` and `key`.
    pub fn new(name: &str, key: &str, width: f32, measure: impl Fn(&str) -> f32) -> Self {
        let room = width - 2. * BESIDE;
        Self {
            name: lines(name, room, &measure),
            key: lines(key, room, &measure),
        }
    }

    /// The height of a button with these lines under an icon `icon` high.
    pub fn height(&self, icon: f32) -> f32 {
        let lines = (self.name.len() + self.key.len()) as f32;
        icon + SPACE.iter().sum::<f32>() + lines * LINE
    }

    /// Space over the icon and between icon and name.
    pub fn space() -> [f32; 2] {
        [SPACE[0], SPACE[1]]
    }
}

/// `text` in lines at most `room` wide, broken after a space, at a hyphenation point, after a
/// "+" or "-", and between two letters where not even a part fits. Nothing is left out.
fn lines(text: &str, room: f32, measure: &impl Fn(&str) -> f32) -> Vec<String> {
    let whole = |rest: &str| rest.replace(HYPHEN, "");
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        if measure(&whole(rest)) <= room {
            out.push(whole(rest));
            break;
        }
        // The last place whose line fits, with what the line then ends with.
        let places = rest.char_indices().skip(1).filter_map(|(i, c)| match c {
            ' ' => Some((i, i + 1, "")),
            HYPHEN => Some((i, i + c.len_utf8(), "-")),
            '+' | '-' if i + 1 < rest.len() => Some((i + 1, i + 1, "")),
            _ => None,
        });
        let fitting = places
            .map(|(end, next, tail)| (whole(&rest[..end]) + tail, next))
            .take_while(|(line, _)| measure(line) <= room)
            .last();
        let (line, next) = fitting.unwrap_or_else(|| {
            let ends = rest.char_indices().map(|(i, c)| i + c.len_utf8());
            let first = ends.clone().next().unwrap_or(rest.len());
            let end = ends
                .take_while(|end| measure(&whole(&rest[..*end])) <= room)
                .last()
                .unwrap_or(first);
            (whole(&rest[..end]), end)
        });
        out.push(line);
        rest = rest[next..].trim_start_matches([' ', HYPHEN]);
    }
    out
}

/// One button of a side bar for [`fit_bar`].
#[derive(Clone, Copy, Debug)]
pub struct BarButton {
    /// Its window.
    pub window: ToolWindow,
    /// Its height.
    pub height: f32,
    /// Its place in its group, 0 for the first the group shows.
    pub place: usize,
    /// Whether its window is shown.
    pub shown: bool,
}

/// The windows whose buttons do not fit a bar `room` high beside `fixed`; `more` is the height the
/// "…" button needs when it is there only for them. The last of each group gives way first, one
/// whose window is shown last.
pub fn fit_bar(buttons: &[BarButton], room: f32, fixed: f32, more: f32) -> Vec<ToolWindow> {
    let groups: Vec<Group<ToolWindow>> = buttons
        .iter()
        .map(|b| Group {
            key: b.window,
            width: b.height,
            gives_way: if b.shown {
                1
            } else {
                2 + b.place.min(200) as u8
            },
        })
        .collect();
    // A room of nothing would mean "not measured yet".
    fit_with(&groups, (room - fixed).max(1.), more).1
}

/// The first of `wanted` that reads on `background`, else black or white.
pub fn readable(wanted: &[Rgba], background: u32) -> Rgba {
    let ratio = |c: &Rgba| contrast(over(c.rgb, c.alpha, background), background);
    let plain = [0xffffff, 0x000000].map(|rgb| Rgba { rgb, alpha: 255 });
    let best = if ratio(&plain[0]) > ratio(&plain[1]) {
        plain[0]
    } else {
        plain[1]
    };
    let found = wanted.iter().find(|c| ratio(c) >= TEXT_CONTRAST);
    found.copied().unwrap_or(best)
}

/// The colours of a name and a key: `selected` for the window with the focus, `shown` for one shown
/// without it.
pub fn colours(p: &Palette, selected: bool, shown: bool) -> [Rgba; 2] {
    let bar = p.window.rgb;
    let background = match (selected, shown) {
        (true, _) => over(p.stripe_selected.rgb, p.stripe_selected.alpha, bar),
        (_, true) => over(p.stripe_shown.rgb, p.stripe_shown.alpha, bar),
        _ => bar,
    };
    [
        readable(&[p.ui_text, p.accent_text], background),
        readable(&[p.ui_muted, p.ui_text, p.accent_text], background),
    ]
}

/// The colour a name is seen in, for the icon above it.
pub fn name_rgb(p: &Palette, selected: bool, shown: bool) -> u32 {
    let on = if selected {
        p.stripe_selected
    } else {
        p.stripe_shown
    };
    let on = match selected || shown {
        true => over(on.rgb, on.alpha, p.window.rgb),
        false => p.window.rgb,
    };
    let [name, _] = colours(p, selected, shown);
    over(name.rgb, name.alpha, on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Palette;
    use ferris_idea_ui::theme::ThemeId;

    /// Every letter 6 wide.
    fn six(text: &str) -> f32 {
        text.chars().count() as f32 * 6.
    }

    /// SPEC-0061 AK-52: broken where it may be, and nothing is lost.
    #[test]
    fn lines_break_and_lose_nothing() {
        let l = |text: &str| lines(text, 50., &six);
        assert_eq!(l("Git"), ["Git"]);
        assert_eq!(l("Notifi\u{ad}cations"), ["Notifi-", "cations"]);
        assert_eq!(l("Struk\u{ad}tur"), ["Struktur"], "no hyphen where it fits");
        assert_eq!(l("Find in Files"), ["Find in", "Files"]);
        assert_eq!(l("Alt+Shift+1"), ["Alt+", "Shift+1"]);
        assert_eq!(l("Alt+F12"), ["Alt+F12"]);
        assert_eq!(l("Python-Pakete"), ["Python-", "Pakete"]);
        assert_eq!(l("abcdefghijklm"), ["abcdefgh", "ijklm"]);
        assert_eq!(
            l("在文件中查找在文件中查找"),
            ["在文件中查找在文", "件中查找"]
        );
        assert!(l("").is_empty());
        assert_eq!(lines("ab", 1., &six), ["a", "b"], "never without end");
        for w in ToolWindow::ALL {
            for line in Label::of(w, 52., six).name {
                assert!(six(&line) <= 50., "{line}");
            }
        }
    }

    /// SPEC-0061 AK-52: the last of a group goes first, a shown window's button last.
    #[test]
    fn buttons_give_way_from_the_end_of_their_group() {
        use ToolWindow::*;
        let b = |window, place, shown| BarButton {
            window,
            height: 50.,
            place,
            shown,
        };
        let bar = [
            b(Project, 0, false),
            b(Commit, 1, false),
            b(Structure, 2, true),
            b(Terminal, 2, false),
            b(Problems, 1, false),
            b(Git, 0, false),
        ];
        assert!(fit_bar(&bar, 340., 40., 0.).is_empty());
        assert_eq!(fit_bar(&bar, 339., 40., 0.), [Terminal]);
        assert_eq!(fit_bar(&bar, 240., 40., 0.), [Terminal, Problems]);
        assert_eq!(
            fit_bar(&bar, 140., 40., 0.),
            [Commit, Terminal, Problems, Git]
        );
        // The "…" button that comes with it needs its own room.
        assert_eq!(fit_bar(&bar, 299., 0., 45.), [Terminal]);
        assert_eq!(fit_bar(&bar, 290., 0., 45.), [Terminal, Problems]);
        assert_eq!(fit_bar(&bar, 10., 40., 0.).len(), 6);
    }

    /// SPEC-0061 AK-52: a person who knows the English names finds the same words.
    #[test]
    fn english_names_are_the_titles() {
        let english = i18n::Catalog::new("en");
        for w in ToolWindow::ALL {
            let id = format!("window-{}", w.id().replace('_', "-"));
            crate::menu_texts::in_every_language([id.as_str()]);
            assert_eq!(english.format(&id, &[]).replace(HYPHEN, ""), w.title());
        }
    }

    /// SPEC-0061 AK-52.
    #[test]
    fn names_and_keys_read_in_every_theme() {
        for id in ThemeId::ALL {
            let p = Palette::bundled(id);
            let bar = p.window.rgb;
            for (selected, shown, on) in [
                (false, false, p.window),
                (false, true, p.stripe_shown),
                (true, true, p.stripe_selected),
            ] {
                let on = over(on.rgb, on.alpha, bar);
                for c in colours(&p, selected, shown) {
                    let ratio = contrast(over(c.rgb, c.alpha, on), on);
                    assert!(ratio >= TEXT_CONTRAST, "{id:?} {selected} {shown}: {ratio}");
                }
            }
        }
    }
}
