//! Client assets from the server itself (`SPEC-0325` v4 behaviour 16): compiled into the binary and
//! served under the SHA-256 of their bytes, so a page and its script always come from one build.
//! `SPEC-0383` behaviour 3: the web client at `/`, the connection check at `/check`.

use std::sync::OnceLock;

use ring::digest;

const CHECK_HTML: &str = include_str!("../assets/check.html");
const CHECK_JS: &[u8] = include_bytes!("../assets/check.js");
const CLIENT_HTML: &str = include_str!("../assets/client.html");
const CLIENT_JS: &[u8] = include_bytes!("../assets/client.js");
const CLIENT_CSS: &[u8] = include_bytes!("../assets/client.css");
const OT_JS: &[u8] = include_bytes!("../assets/ot.js");
const SHARE_JS: &[u8] = include_bytes!("../assets/share.js");
const WORKSPACE_JS: &[u8] = include_bytes!("../assets/workspace.js");
const SCREEN_JS: &[u8] = include_bytes!("../assets/screen.js");
const CELLS_JS: &[u8] = include_bytes!("../assets/cells.js");
const KEYS_JS: &[u8] = include_bytes!("../assets/keys.js");
const TERMINAL_JS: &[u8] = include_bytes!("../assets/terminal.js");
const RUNS_JS: &[u8] = include_bytes!("../assets/runs.js");
const AGENTS_JS: &[u8] = include_bytes!("../assets/agents.js");

/// A served asset.
#[derive(Debug)]
pub struct Asset {
    /// The path it is served under.
    pub path: String,
    /// Its media type.
    pub content_type: &'static str,
    /// Its bytes.
    pub body: Vec<u8>,
    /// `"sha256-<hex>"`, quoted, for `ETag`.
    pub etag: String,
}

struct Table {
    pages: Vec<Asset>,
    files: Vec<Asset>,
}

fn sha256(bytes: &[u8]) -> (String, [u8; 32]) {
    let mut raw = [0u8; 32];
    raw.copy_from_slice(digest::digest(&digest::SHA256, bytes).as_ref());
    (ferris_idea_session::hello::hex(&raw), raw)
}

/// Standard base64 with padding, for `integrity`.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A script or style sheet under its hash, and its `integrity` value.
fn file(name: &str, body: &[u8]) -> (Asset, String) {
    let (hex, raw) = sha256(body);
    let content_type = if name.ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        "text/javascript; charset=utf-8"
    };
    let asset = Asset {
        path: format!("/assets/{hex}/{name}"),
        content_type,
        body: body.to_vec(),
        etag: format!("\"sha256-{hex}\""),
    };
    (asset, format!("sha256-{}", base64(&raw)))
}

/// A page at `path` with each `{{name}}` and `{{name.integrity}}` filled from `files`.
fn page(path: &str, html: &str, files: &[(Asset, String, &str)]) -> Asset {
    let mut html = html.to_owned();
    for (asset, integrity, name) in files {
        html = html
            .replace(&format!("{{{{{name}.integrity}}}}"), integrity)
            .replace(&format!("{{{{{name}}}}}"), &asset.path);
    }
    let (hex, _) = sha256(html.as_bytes());
    Asset {
        path: path.into(),
        content_type: "text/html; charset=utf-8",
        body: html.into_bytes(),
        etag: format!("\"sha256-{hex}\""),
    }
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let with = |name, body| {
            let (asset, integrity) = file(name, body);
            (asset, integrity, name)
        };
        let check = [with("check.js", CHECK_JS)];
        let client = [
            with("ot.js", OT_JS),
            with("share.js", SHARE_JS),
            with("workspace.js", WORKSPACE_JS),
            with("screen.js", SCREEN_JS),
            with("cells.js", CELLS_JS),
            with("keys.js", KEYS_JS),
            with("terminal.js", TERMINAL_JS),
            with("runs.js", RUNS_JS),
            with("agents.js", AGENTS_JS),
            with("client.js", CLIENT_JS),
            with("client.css", CLIENT_CSS),
        ];
        // The shortcut table as a JSON data block (`SPEC-0383` behaviour 20); `</` cannot end it.
        let keymap = crate::keymap::to_json().to_string().replace("</", "<\\/");
        let pages = vec![
            page("/", &CLIENT_HTML.replace("{{keymap}}", &keymap), &client),
            page("/check", CHECK_HTML, &check),
        ];
        let files = check.into_iter().chain(client).map(|(a, ..)| a).collect();
        Table { pages, files }
    })
}

/// The asset served at `path`, if this binary has one there.
pub fn lookup(path: &str) -> Option<&'static Asset> {
    let table = table();
    table
        .pages
        .iter()
        .chain(&table.files)
        .find(|a| a.path == path)
}

/// The path of the asset `name` (`check.js`, `client.js`, `client.css`) in this build.
pub fn asset_path(name: &str) -> &'static str {
    table()
        .files
        .iter()
        .find(|a| a.path.rsplit('/').next() == Some(name))
        .map_or("", |a| a.path.as_str())
}

/// The path of the check page's script in this build.
pub fn check_script_path() -> &'static str {
    asset_path("check.js")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), expected);
        }
    }

    #[test]
    fn ak18_the_page_names_its_script_by_hash_with_integrity() {
        let page = lookup("/check").unwrap();
        let html = String::from_utf8(page.body.clone()).unwrap();
        assert!(!html.contains("{{"), "every placeholder filled");
        let (hex, raw) = sha256(CHECK_JS);
        let path = format!("/assets/{hex}/check.js");
        assert_eq!(check_script_path(), path);
        assert!(html.contains(&format!("src=\"{path}\"")), "{html}");
        assert!(html.contains(&format!("integrity=\"sha256-{}\"", base64(&raw))));
        let js = lookup(&path).unwrap();
        assert_eq!(js.body, CHECK_JS);
        assert_eq!(js.etag, format!("\"sha256-{hex}\""));
        assert!(lookup("/check.js").is_none());
        assert!(lookup(&format!("/assets/{}/check.js", "0".repeat(64))).is_none());
    }

    #[test]
    fn ak3_the_check_script_speaks_only_wss_and_writes_no_html() {
        let js = String::from_utf8_lossy(CHECK_JS);
        assert!(js.contains("\"wss://\""));
        // "wss://" does not contain "ws://", so any match is a plaintext URL.
        assert!(!js.contains("ws://"));
        assert!(!js.contains("innerHTML") && !js.contains("eval("));
    }

    /// `SPEC-0383` AK-1: the client page names its script and style sheet by hash with integrity.
    #[test]
    fn spec0383_ak1_the_client_page_names_its_assets_by_hash() {
        let page = lookup("/").unwrap();
        let html = String::from_utf8(page.body.clone()).unwrap();
        assert!(!html.contains("{{"), "every placeholder filled");
        for (name, body) in [
            ("ot.js", OT_JS),
            ("share.js", SHARE_JS),
            ("workspace.js", WORKSPACE_JS),
            ("screen.js", SCREEN_JS),
            ("cells.js", CELLS_JS),
            ("keys.js", KEYS_JS),
            ("terminal.js", TERMINAL_JS),
            ("runs.js", RUNS_JS),
            ("agents.js", AGENTS_JS),
            ("client.js", CLIENT_JS),
            ("client.css", CLIENT_CSS),
        ] {
            let (hex, raw) = sha256(body);
            let path = format!("/assets/{hex}/{name}");
            assert_eq!(asset_path(name), path);
            assert!(html.contains(&format!("\"{path}\" integrity=\"sha256-{}\"", base64(&raw))));
            let asset = lookup(&path).unwrap();
            assert_eq!(asset.body, body);
            assert!(asset.content_type.starts_with(if name.ends_with(".css") {
                "text/css"
            } else {
                "text/javascript"
            }));
        }
        assert!(!html.contains("check.js"));
        let js = String::from_utf8_lossy(CLIENT_JS);
        assert!(js.contains("\"wss://\" + location.host"));
        assert!(!js.contains("ws://"));
    }

    /// `SPEC-0383` AK-2: no browser storage, no HTML sink, no `eval`, no console, no address read.
    #[test]
    fn spec0383_ak2_the_client_keeps_no_secret_and_writes_no_html() {
        let js = [
            CLIENT_JS,
            OT_JS,
            SHARE_JS,
            WORKSPACE_JS,
            SCREEN_JS,
            CELLS_JS,
            KEYS_JS,
            TERMINAL_JS,
            RUNS_JS,
            AGENTS_JS,
        ]
        .map(String::from_utf8_lossy)
        .join("\n");
        for banned in [
            "localStorage",
            "sessionStorage",
            "indexedDB",
            "document.cookie",
            "caches.",
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
            "eval(",
            "Function(",
            "console.",
            "location.hash",
            "location.search",
            "location.href",
        ] {
            assert!(!js.contains(banned), "client.js uses {banned}");
        }
        // String timers would evaluate code: every timer gets a function.
        for timer in [
            "setTimeout(\"",
            "setInterval(\"",
            "setTimeout('",
            "setInterval('",
        ] {
            assert!(!js.contains(timer));
        }
        let html = String::from_utf8_lossy(lookup("/").unwrap().body.as_slice()).into_owned();
        assert!(html.contains("type=\"password\" autocomplete=\"off\""));
        assert!(!html.contains("<script>"), "no inline script");
        let handler = html.split(" on").skip(1).any(|rest| {
            let name = rest.trim_start_matches(|c: char| c.is_ascii_lowercase());
            name.len() < rest.len() && name.starts_with('=')
        });
        assert!(!handler, "no inline event handler");
    }

    /// `SPEC-0383` AK-13: "Start Room" is offered with the rights the server asks for, no fewer.
    #[test]
    fn spec0383_ak13_the_page_knows_every_right() {
        use ferris_idea_session::backend::Right;
        let js = std::str::from_utf8(SHARE_JS).unwrap();
        let (_, list) = js.split_once("const everyRight = [").unwrap();
        let list = list.split_once(']').unwrap().0;
        let named: Vec<_> = list.split(", ").map(|n| n.trim_matches('"')).collect();
        let mut all = Right::ALL.map(Right::name).to_vec();
        let mut sorted = named.clone();
        all.sort_unstable();
        sorted.sort_unstable();
        assert_eq!(sorted, all);
    }

    /// `SPEC-0383` AK-12: text is readable on every ground it stands on, in the dark and the light theme.
    #[test]
    fn spec0383_ak12_text_has_contrast_in_both_themes() {
        let css = std::str::from_utf8(CLIENT_CSS).unwrap();
        let (dark, light) = css.split_once("prefers-color-scheme: light").unwrap();
        let light = light.split_once("\nbody {").unwrap().0;
        // The browser's own colour of an example in a field is too faint in both; `muted` is measured below.
        assert!(css.contains("::placeholder { color: var(--muted); opacity: 1; }"));
        let of = |theme: &str, name: &str| {
            let (_, rest) = theme.split_once(&format!("--{name}: #")).unwrap();
            let channel = |at: usize| {
                let c = f64::from(u8::from_str_radix(&rest[at..at + 2], 16).unwrap()) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4) + 0.05
        };
        for (theme, colours) in [("dark", dark), ("light", light)] {
            for (text, ground) in [
                ("text", "bg"),
                ("text", "bg-1"),
                ("text", "bg-2"),
                ("muted", "bg"),
                ("muted", "bg-1"),
                ("error", "bg"),
            ] {
                let (a, b) = (of(colours, text), of(colours, ground));
                let ratio = a.max(b) / a.min(b);
                assert!(ratio >= 4.5, "{theme}: {text} on {ground} is {ratio:.2}");
            }
        }
    }

    /// `SPEC-0383` AK-3: the page's JSON block is the table.
    #[test]
    fn spec0383_ak3_the_page_carries_the_shortcut_table() {
        let html = String::from_utf8_lossy(&lookup("/").unwrap().body).into_owned();
        let block = html
            .split_once("<script type=\"application/json\" id=\"keymap\">")
            .and_then(|(_, rest)| rest.split_once("</script>"))
            .unwrap()
            .0;
        let parsed: serde_json::Value = serde_json::from_str(block).unwrap();
        assert_eq!(parsed, crate::keymap::to_json());
    }
}
