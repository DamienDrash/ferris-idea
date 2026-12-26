//! `SPEC-0383` AK-16: the terminal's screen (`assets/screen.js`) against sequences programs send and against
//! hostile ones, how its cells become text of the page (`cells.js`) and what keys send (`keys.js`). The script runs in Node; without Node the test is skipped, unless `FERRIS_IDEA_REQUIRE_TOOLS` is
//! set (the CI), where it fails.

use std::process::Command;

use serde_json::{Value, json};

const SCREEN_JS: &str = include_str!("../assets/screen.js");
const CELLS_JS: &str = include_str!("../assets/cells.js");
const KEYS_JS: &str = include_str!("../assets/keys.js");

/// Runs `steps` after the script and answers its `out`. `show(text)` is a screen of 10 by 4 after `text`: its
/// lines, the cursor's column and row, and what it replied.
fn run(steps: &str) -> Option<Value> {
    let script = format!(
        "{SCREEN_JS}\n{CELLS_JS}\n{KEYS_JS}\nconst bytes = (t) => new TextEncoder().encode(t);\n\
         const show = (text) => {{ const said = []; const s = new screen.Screen(10, 4, (r) => said.push(r));\n\
         s.write(bytes(text)); return [s.text().join('|'), s.x, s.y, ...said]; }};\n{steps}\n\
         process.stdout.write(JSON.stringify(out));"
    );
    let output = match Command::new("node").arg("-e").arg(&script).output() {
        Ok(o) => o,
        Err(e) if std::env::var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none() => {
            eprintln!("skipped: node not found ({e})");
            return None;
        }
        Err(e) => panic!("node is required: {e}"),
    };
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{said}");
    Some(serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn the_screen_follows_what_programs_send() {
    let cases = [
        ("hello\r\nworld", json!(["hello|world||", 5, 1])),
        ("0123456789ab", json!(["0123456789|ab||", 2, 1])),
        ("a\r\nb\r\nc\r\nd\r\ne", json!(["b|c|d|e", 1, 3])),
        ("abcdef\x1b[3D\x1b[K", json!(["abc|||", 3, 0])),
        ("abc\x1b[2J\x1b[Hx", json!(["x|||", 1, 0])),
        ("\x1b[2;3r1\r\n2\r\n3\r\n4", json!(["1|3|4|", 1, 2])),
        ("main\x1b[?1049halt\x1b[?1049l!", json!(["main!|||", 5, 0])),
        ("\x1b[2;2Hx\x1b[6n", json!(["| x||", 2, 1, "\x1b[2;3R"])),
        ("日本語x\x1b[1;2H-", json!([" -本語x|||", 2, 0])),
        ("e\u{301}x", json!(["e\u{301}x|||", 2, 0])),
        ("\x1b(0lqk\x1b(Bq", json!(["┌─┐q|||", 4, 0])),
        ("abc\x1b[1P\x1b[2D\x1b[1@", json!(["a bc|||", 1, 0])),
        ("1\r\n2\r\n3\x1b[2;1H\x1b[M", json!(["1|3||", 0, 1])),
        ("1\r\n2\r\n3\x1b[2;1H\x1b[L", json!(["1||2|3", 0, 1])),
    ];
    let texts: Vec<_> = cases.iter().map(|(text, _)| text).collect();
    let Some(got) = run(&format!("const out = {}.map(show);", json!(texts))) else {
        return;
    };
    for ((text, want), got) in cases.iter().zip(got.as_array().unwrap()) {
        assert_eq!(got, want, "{text:?}");
    }
    let got = run(r##"
        const s = new screen.Screen(10, 4, () => {});
        s.write(bytes("\x1b[1;31mr\x1b[0;38;5;200;48;2;1;2;3mx\x1b[mz\x1b[?1;2004h\x1b[?25l"));
        const out = { styles: s.lines[0].slice(0, 3).map((c) => c.s), modes: [s.appKeys, s.paste, s.cursor] };
        const split = bytes("日");
        s.write(split.slice(0, 1));
        s.write(split.slice(1));
        s.resize(4, 2);
        out.small = [s.text(), s.x, s.y];
        "##)
    .unwrap();
    let styles = json!([{"bold": true, "fg": 1}, {"fg": 200, "bg": "#010203"}, {}]);
    assert_eq!(got["styles"], styles);
    assert_eq!(got["modes"], json!([true, true, false]));
    assert_eq!(got["small"], json!([["rxz", ""], 3, 0]));
}

/// Behaviour 35: strings that would open, copy or name something are dropped, also one without an end; no
/// sequence leaves the screen, answers its text or makes it larger than its limits.
#[test]
fn hostile_output_stays_text_within_the_limits() {
    let Some(got) = run(r#"
        const out = { shown: ["a\x1b]8;;javascript:alert(1)\x07link\x1b]8;;\x1b\\b", "\x1b]52;c;c2VjcmV0\x07ok\x1b]0;title\x1b\\!",
          "\x1bPq#0;2;0;0;0\x1b\\<b>x</b>", "secret\x1b[21t\x1b]52;c;?\x07\x1b[1;1H\x1b[?996n"].map(show) };
        const s = new screen.Screen(10, 4, () => {});
        s.write(bytes("\x1b]52;c;" + "x".repeat(1e6)));
        out.unending = [s.text().join(""), JSON.stringify(s).length < 10000];
        s.write(bytes("\x07\x1b[99999;99999Hz\x1b[99999b\x1b[99999S\x1b[" + "9;".repeat(1e5) + "m"));
        for (let i = 0; i < 3000; i++) s.write(bytes("l\r\n"));
        const noise = new Uint8Array(1 << 18).map((_, i) => (i * 7919 + (i >> 3)) % 256);
        s.write(noise);
        out.limits = [s.back.length <= screen.LINES_BACK, s.lines.length, s.lines.every((l) => l.length === 10),
          s.x >= 0 && s.x <= 10 && s.y >= 0 && s.y < 4];
        "#)
    else {
        return;
    };
    let shown = json!([
        ["alinkb|||", 6, 0],
        ["ok!|||", 3, 0],
        ["<b>x</b>|||", 8, 0],
        ["secret|||", 0, 0]
    ]);
    assert_eq!(got["shown"], shown, "and nothing was replied");
    assert_eq!(got["unending"], json!(["", true]));
    assert_eq!(got["limits"], json!([true, 4, true, true]));
}

/// Behaviour 35: a line becomes elements that hold its text and get their colours as properties; every colour a
/// program chooses can be read on every ground; a view can count the lines that went back.
#[test]
fn cells_become_text_that_can_be_read() {
    let steps = r#"
        globalThis.document = { createElement: (tag) => ({ tag, style: {} }) };
        const page = { ink: [216, 222, 233], ground: [46, 52, 64] };
        const s = new screen.Screen(30, 4, () => {});
        s.write(bytes("<b onclick=x>\x1b[31mred\x1b[0m\x1b]8;;https://x.test\x07link\x1b]8;;\x07 \u65e5\x1b[1;7mI"));
        const line = cells.draw(s.lines[0], page, s.x);
        const out = { line: line.map((n) => [n.tag, n.textContent, n.className, Object.keys(n.style)]) };
        out.keys = [...new Set(line.flatMap(Object.keys))].sort();
        out.inverse = [line[4].style.color, line[4].style.backgroundColor];
        out.blank = cells.parts(s.lines[1]).length;
        const readable = (g, colour) => cells.contrast(cells.readable(cells.rgb(colour), g), g) >= 4.5;
        const every = [...Array(256).keys(), '#000000', '#ffffff', '#777777'];
        out.readable = every.every((ground) => every.every((ink) => readable(cells.rgb(ground), ink)));
        out.kept = cells.readable([163, 190, 140], page.ground);
        out.cube = [cells.rgb(16), cells.rgb(196), cells.rgb(231), cells.rgb(244), cells.rgb('#0102ff')];
        s.write(bytes("\n".repeat(1200)));
        out.gone = [s.gone, s.back.length];
        s.resize(30, 2);
        out.cut = s.gone;
        "#;
    let Some(out) = run(steps) else { return };
    let line = json!([
        ["span", "<b onclick=x>", "", []],
        ["span", "red", "", ["color"]],
        ["span", "link ", "", []],
        ["span", "日", "wide", []],
        ["span", "I", "bold", ["color", "backgroundColor"]],
        ["span", " ", "", ["color", "backgroundColor"]]
    ]);
    assert_eq!(out["line"], line);
    let kept = json!(["className", "style", "tag", "textContent"]);
    assert_eq!(out["keys"], kept, "no markup and no address");
    assert_eq!(out["inverse"], json!(["rgb(46,52,64)", "rgb(216,222,233)"]));
    assert_eq!(out["blank"], 0);
    assert_eq!(out["readable"], true);
    assert_eq!(out["kept"], json!([163, 190, 140]));
    let cube = json!([
        [0, 0, 0],
        [255, 0, 0],
        [255, 255, 255],
        [128, 128, 128],
        [1, 2, 255]
    ]);
    assert_eq!(out["cube"], cube);
    assert_eq!(out["gone"], json!([1197, 1000]));
    assert_eq!(out["cut"], 1199);
}

/// Behaviour 36: a key sends what the desktop's terminal sends (`ferris-idea-terminal`, `keys.rs`); keys that type
/// and those of the browser's clipboard are left alone; pasted text cannot end its brackets.
#[test]
fn keys_send_what_the_desktop_sends() {
    let steps = r#"
        const key = (name, mods = "", app = false, onMac = false) => keys.text({ key: name, ctrlKey: mods.includes("c"),
          altKey: mods.includes("a"), shiftKey: mods.includes("s"), metaKey: mods.includes("m") }, app, onMac);
        const out = {
          named: [["Enter"], ["Tab"], ["Tab", "s"], ["Escape"], ["Backspace"], ["Backspace", "c"], ["ArrowUp"], ["ArrowUp", "", true],
            ["ArrowLeft", "c"], ["ArrowRight", "a", true], ["End"], ["Delete"], ["PageUp", "s"], ["F1"], ["F4", "c"], ["F5"], ["F12"]]
            .map((k) => key(...k)),
          control: [["c", "c"], ["D", "cs"], ["[", "c"], [" ", "c"], ["_", "cs"], ["/", "c"], ["b", "a"], ["B", "as"]].map((k) => key(...k)),
          none: [["a"], ["\u00e4"], ["v", "m"], ["C", "cs"], ["V", "cs"], ["Insert", "s"], ["@", "ca"], ["Shift", "s"], ["Dead"],
            ["\u222b", "a", false, true], ["1", "c"]].map((k) => key(...k)),
          paste: [keys.paste("a\r\nb\tc\nd", false), keys.paste("rm\n\x1b[201~\x9b31m\x03x", true)],
        };
        "#;
    let Some(out) = run(steps) else { return };
    let named = json!([
        "\r",
        "\t",
        "\u{1b}[Z",
        "\u{1b}",
        "\u{7f}",
        "\u{8}",
        "\u{1b}[A",
        "\u{1b}OA",
        "\u{1b}[1;5D",
        "\u{1b}[1;3C",
        "\u{1b}[F",
        "\u{1b}[3~",
        "\u{1b}[5;2~",
        "\u{1b}OP",
        "\u{1b}[1;5S",
        "\u{1b}[15~",
        "\u{1b}[24~"
    ]);
    assert_eq!(out["named"], named);
    let control = json!([
        "\u{3}", "\u{4}", "\u{1b}", "\u{0}", "\u{1f}", "\u{1f}", "\u{1b}b", "\u{1b}B"
    ]);
    assert_eq!(out["control"], control);
    assert_eq!(out["none"], json!(vec![Value::Null; 11]));
    let paste = json!(["a\rb\tc\rd", "\u{1b}[200~rm\r[201~31mx\u{1b}[201~"]);
    assert_eq!(out["paste"], paste);
}
