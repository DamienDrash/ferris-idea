//! The design tokens of the mobile apps, taken from the desktop themes `Ferris IDEA Dark` and
//! `Ferris IDEA Light` (SPEC-0382 behaviour 1), so the apps cannot drift from the desktop.
//!
//! The test resolves every token through the desktop's own theme loader, checks the contrast of
//! each text pair (WCAG 2.2 AA), and compares the generated Swift file in `mobile/ios` and its
//! Kotlin twin in `mobile/android` with what it would write. After a theme change:
//! `FERRIS_IDEA_BLESS=1 cargo test -p ferris-idea-ui --test mobile_tokens` writes them again.

use std::fmt::Write as _;
use std::path::PathBuf;

use ferris_idea_ui::metrics;
use ferris_idea_ui::theme::{ColorScheme, ThemeId, UiTheme, contrast};

const SWIFT: &str = "mobile/ios/FerrisIDEA/Tokens.generated.swift";
const KOTLIN: &str = "mobile/android/app/src/main/kotlin/dev/ferrisidea/mobile/Tokens.generated.kt";

/// Token name (the same in Swift and Kotlin) and where the desktop keeps it.
enum Source {
    /// A key of the UI theme.
    Ui(&'static str),
    /// A colour of the editor scheme.
    Scheme(&'static str),
    /// The foreground of an editor scheme attribute.
    Text(&'static str),
    /// The background of an editor scheme attribute.
    Back(&'static str),
    /// A named colour of the theme file's own `colors` (the status text colours).
    Named(&'static str),
}

const TOKENS: [(&str, Source); 29] = [
    ("window", Source::Ui("MainWindow.background")),
    ("island", Source::Ui("ToolWindow.background")),
    ("popup", Source::Ui("Popup.background")),
    ("border", Source::Ui("Borders.color")),
    ("text", Source::Ui("*.foreground")),
    ("textMuted", Source::Ui("StatusBar.Widget.foreground")),
    ("link", Source::Ui("Link.activeForeground")),
    ("accent", Source::Ui("Button.default.startBackground")),
    ("onAccent", Source::Ui("Button.default.foreground")),
    ("selection", Source::Ui("Tree.selectionBackground")),
    (
        "selectionInactive",
        Source::Ui("Tree.selectionInactiveBackground"),
    ),
    (
        "tabSelected",
        Source::Ui("EditorTabs.underlinedTabBackground"),
    ),
    ("tabUnderline", Source::Ui("EditorTabs.underlineColor")),
    ("error", Source::Named("text-error")),
    ("warning", Source::Named("text-warning")),
    ("success", Source::Named("text-success")),
    ("editorBackground", Source::Back("TEXT")),
    ("editorText", Source::Text("TEXT")),
    ("caretRow", Source::Scheme("CARET_ROW_COLOR")),
    ("editorSelection", Source::Scheme("SELECTION_BACKGROUND")),
    ("lineNumber", Source::Scheme("LINE_NUMBERS_COLOR")),
    ("keyword", Source::Text("DEFAULT_KEYWORD")),
    ("string", Source::Text("DEFAULT_STRING")),
    ("number", Source::Text("DEFAULT_NUMBER")),
    ("comment", Source::Text("DEFAULT_LINE_COMMENT")),
    ("function", Source::Text("DEFAULT_FUNCTION_DECLARATION")),
    ("type", Source::Text("DEFAULT_CLASS_NAME")),
    ("metadata", Source::Text("DEFAULT_METADATA")),
    ("escape", Source::Text("DEFAULT_VALID_STRING_ESCAPE")),
];

/// Sizes in points (dp on Android), from the desktop's metrics (Jewel, ADR-0009).
const METRICS: [(&str, f32); 7] = [
    ("radiusPopup", metrics::MENU_CORNER),
    ("radiusControl", metrics::HEADER_PILL_ARC),
    ("radiusSelection", metrics::MENU_SELECTION_CORNER),
    ("tabUnderlineHeight", metrics::TAB_UNDERLINE),
    ("treeIndent", metrics::TREE_INDENT),
    ("headerHeight", metrics::HEADER_HEIGHT),
    ("statusHeight", metrics::STATUS_HEIGHT_ISLANDS[1]),
];

/// Text pairs that must reach WCAG AA, 4.5 : 1 (foreground, background).
const TEXT_PAIRS: [(&str, &str); 25] = [
    ("text", "island"),
    ("text", "window"),
    ("text", "popup"),
    ("textMuted", "island"),
    ("textMuted", "window"),
    ("textMuted", "popup"),
    ("link", "island"),
    ("onAccent", "accent"),
    ("text", "selection"),
    ("text", "selectionInactive"),
    ("text", "tabSelected"),
    ("error", "island"),
    ("warning", "island"),
    ("success", "island"),
    ("editorText", "editorBackground"),
    ("editorText", "caretRow"),
    ("editorText", "editorSelection"),
    ("keyword", "editorBackground"),
    ("string", "editorBackground"),
    ("number", "editorBackground"),
    ("comment", "editorBackground"),
    ("function", "editorBackground"),
    ("type", "editorBackground"),
    ("metadata", "editorBackground"),
    ("escape", "editorBackground"),
];

/// Marks that are not running text reach 3 : 1 (WCAG 1.4.11): line numbers, as on the desktop
/// (SPEC-0060), the tab underline and the accent on the island.
const MARK_PAIRS: [(&str, &str); 3] = [
    ("lineNumber", "editorBackground"),
    ("tabUnderline", "island"),
    ("accent", "island"),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn named(id: ThemeId, name: &str) -> u32 {
    let file = match id {
        ThemeId::FerrisIdeaDark => "FerrisIDEADark.theme.json",
        _ => "FerrisIDEALight.theme.json",
    };
    let text = std::fs::read_to_string(root().join("crates/ui/themes").join(file)).expect(file);
    let json: serde_json::Value = serde_json::from_str(&text).expect("theme JSON");
    let colors = &json["colors"];
    let mut value = colors[name].as_str().expect(name).to_owned();
    while !value.starts_with('#') {
        value = colors[value.as_str()]
            .as_str()
            .expect("named colour")
            .to_owned();
    }
    u32::from_str_radix(&value[1..7], 16).expect("hex colour")
}

fn palette(id: ThemeId) -> Vec<(&'static str, u32)> {
    let ui = UiTheme::for_theme(id);
    let scheme = ColorScheme::for_theme(id);
    TOKENS
        .iter()
        .map(|(name, source)| {
            let rgb = match source {
                Source::Ui(key) => {
                    let c = ui.color(key).unwrap_or_else(|| panic!("{key}"));
                    assert_eq!(c.alpha, 255, "{key} is not opaque");
                    c.rgb
                }
                Source::Scheme(key) => scheme.color(key).unwrap_or_else(|| panic!("{key}")),
                Source::Text(key) => scheme
                    .attributes(key)
                    .foreground
                    .unwrap_or_else(|| panic!("{key}")),
                Source::Back(key) => scheme
                    .attributes(key)
                    .background
                    .unwrap_or_else(|| panic!("{key}")),
                Source::Named(key) => named(id, key),
            };
            (*name, rgb)
        })
        .collect()
}

fn header(comment: &str) -> String {
    format!(
        "{comment} Generated by crates/ui/tests/mobile_tokens.rs from the desktop themes Ferris IDEA Dark and\n\
         {comment} Ferris IDEA Light (SPEC-0382 behaviour 1). Do not edit: after a theme change run\n\
         {comment} FERRIS_IDEA_BLESS=1 cargo test -p ferris-idea-ui --test mobile_tokens\n"
    )
}

fn swift(dark: &[(&str, u32)], light: &[(&str, u32)]) -> String {
    let mut out = header("//");
    out.push_str("\nimport CoreGraphics\n\n/// The desktop's colours as 0xRRGGBB and its sizes in points.\nenum Tokens {\n");
    out.push_str("    struct Palette {\n");
    for (name, _) in dark {
        let _ = writeln!(out, "        let {name}: UInt32");
    }
    out.push_str("    }\n");
    for (theme, colours) in [("dark", dark), ("light", light)] {
        let _ = writeln!(out, "\n    static let {theme} = Palette(");
        let last = colours.len() - 1;
        for (i, (name, rgb)) in colours.iter().enumerate() {
            let sep = if i == last { "" } else { "," };
            let _ = writeln!(out, "        {name}: 0x{rgb:06X}{sep}");
        }
        out.push_str("    )\n");
    }
    out.push('\n');
    for (name, value) in METRICS {
        let _ = writeln!(out, "    static let {name}: CGFloat = {value:.1}");
    }
    out.push_str("}\n");
    out
}

fn kotlin(dark: &[(&str, u32)], light: &[(&str, u32)]) -> String {
    let mut out = header("//");
    out.push_str("\npackage dev.ferrisidea.mobile\n\nimport androidx.compose.ui.graphics.Color\nimport androidx.compose.ui.unit.dp\n");
    out.push_str("\n/** The desktop's colours and its sizes. */\ninternal object Tokens {\n    class Palette(\n");
    for (name, _) in dark {
        let _ = writeln!(out, "        val {name}: Color,");
    }
    out.push_str("    )\n");
    for (theme, colours) in [("dark", dark), ("light", light)] {
        let _ = writeln!(out, "\n    val {theme} =\n        Palette(");
        for (name, rgb) in colours {
            let _ = writeln!(out, "            {name} = Color(0xFF{rgb:06X}),");
        }
        out.push_str("        )\n");
    }
    out.push('\n');
    for (name, value) in METRICS {
        let _ = writeln!(out, "    val {name} = {value:.1}.dp");
    }
    out.push_str("}\n");
    out
}

#[test]
fn mobile_tokens_match_the_desktop_themes() {
    let dark = palette(ThemeId::FerrisIdeaDark);
    let light = palette(ThemeId::FerrisIdeaLight);

    for (theme, colours) in [("dark", &dark), ("light", &light)] {
        let get = |n: &str| colours.iter().find(|(k, _)| *k == n).expect(n).1;
        for (pairs, min) in [(&TEXT_PAIRS[..], 4.5), (&MARK_PAIRS[..], 3.0)] {
            for (fg, bg) in pairs {
                let ratio = contrast(get(fg), get(bg));
                assert!(
                    ratio >= min,
                    "{theme}: {fg} on {bg} is {ratio:.2} : 1, below {min}"
                );
            }
        }
    }

    for (name, text) in [
        (SWIFT, swift(&dark, &light)),
        (KOTLIN, kotlin(&dark, &light)),
    ] {
        let file = root().join(name);
        if std::env::var_os("FERRIS_IDEA_BLESS").is_some() {
            std::fs::write(&file, &text).expect(name);
        }
        let on_disk = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(
            on_disk == text,
            "{name} differs from the desktop themes; run FERRIS_IDEA_BLESS=1 cargo test -p ferris-idea-ui --test mobile_tokens"
        );
    }
}
