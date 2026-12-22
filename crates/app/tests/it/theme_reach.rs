//! `SPEC-0060` AK-16: a theme chosen while the window runs reaches the whole window at once. The real
//! `ferris-idea` window is started in the background (as in `ui_driver_background`) with `Light`,
//! a file open, the Problems tool window and the ⌥↩ list shown, and photographed by the window
//! itself; then `Dark` is set through the MCP tool `themes` of that window, which switches it the
//! way its theme popup does (`SPEC-0060` v15.1 behaviour 18), and the same view is photographed
//! again. The window is cut into a grid, and in every cell the colour that covers
//! most of it must have changed: a part of the window that kept the old theme's colours (tool
//! window, tabs, status bar, popup, editor, gutter, toolbar) leaves a cell unchanged.
//!
//! It opens a real window, so it runs on a Mac with a logged-in, unlocked session only:
//! `cargo test -p ferris-idea --test it theme_reach -- --ignored`. The user's settings, grants and
//! keys are never read or written.

#![cfg(target_os = "macos")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::time::{Duration, Instant};

use ferris_idea_ui::theme::ThemeId;
use image::RgbaImage;
use serde_json::Value;

struct Ide {
    child: Child,
    base: PathBuf,
}

impl Drop for Ide {
    fn drop(&mut self) {
        // Only the window this test started, by its own PID.
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn drive(settings: &Path, root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .env("FERRIS_IDEA_CONFIG_DIR", settings)
        .arg("drive")
        .arg("--project")
        .arg(root)
        .arg("--json")
        .args(args)
        .output()
        .unwrap()
}

fn ok(settings: &Path, root: &Path, args: &[&str]) -> Value {
    let out = drive(settings, root, args);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "drive {args:?}: {text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_str(&text).unwrap_or(Value::String(text))
}

/// Waits until a popup of `kind` is open.
fn wait_popup(settings: &Path, root: &Path, kind: &str) {
    let mut popup = Value::Null;
    for _ in 0..40 {
        popup = ok(settings, root, &["popup"]);
        if popup["open"] == Value::Bool(true) && popup["kind"] == kind {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    panic!("no {kind} popup: {popup}");
}

/// The file open, Problems shown and the ⌥↩ list open: the parts the grid compares.
fn show_parts(settings: &Path, root: &Path) {
    ok(
        settings,
        root,
        &["open", "src/main.rs", "--line", "1", "--column", "4"],
    );
    let r = ok(settings, root, &["tool-window", "problems"]);
    assert_eq!(r["shown"], Value::Bool(true), "{r}");
    ok(
        settings,
        root,
        &["open", "src/main.rs", "--line", "1", "--column", "4"],
    );
    ok(settings, root, &["invoke", "ShowIntentionActions"]);
    wait_popup(settings, root, "intentions");
}

fn shot(settings: &Path, root: &Path, file: &Path) -> RgbaImage {
    ok(settings, root, &["screenshot", file.to_str().unwrap()]);
    image::open(file).unwrap().to_rgba8()
}

const COLUMNS: u32 = 16;
const ROWS: u32 = 10;

/// The colour that covers most of each cell of the grid, row by row.
fn dominant(image: &RgbaImage) -> Vec<[u8; 3]> {
    let (w, h) = (image.width() / COLUMNS, image.height() / ROWS);
    let mut cells = Vec::new();
    for row in 0..ROWS {
        for col in 0..COLUMNS {
            let mut count: HashMap<[u8; 3], u32> = HashMap::new();
            for y in row * h..(row + 1) * h {
                for x in col * w..(col + 1) * w {
                    let p = image.get_pixel(x, y).0;
                    *count.entry([p[0], p[1], p[2]]).or_default() += 1;
                }
            }
            let (colour, _) = count.into_iter().max_by_key(|(c, n)| (*n, *c)).unwrap();
            cells.push(colour);
        }
    }
    cells
}

#[test]
#[ignore = "opens a real window; run on the Mac with --ignored"]
fn ak16_a_theme_chosen_while_the_window_runs_reaches_the_whole_window() {
    let base = std::env::temp_dir().join(format!("ferris-idea-theme-reach-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("reach");
    let settings = base.join("settings");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"reach\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/main.rs"),
        "fn main() {\n    println!(\"hello\");\n}\n",
    )
    .unwrap();
    let root = root.canonicalize().unwrap();
    let settings = settings.canonicalize().unwrap();
    std::fs::write(
        settings.join("settings.toml"),
        "[appearance]\ntheme = \"Light\"\n\n[mcp]\nhttp = true\n\n[ui.driver]\nexternal = true\n",
    )
    .unwrap();
    std::fs::write(
        settings.join("agent-permissions.toml"),
        format!(
            "[[workspace]]\npath = \"{}\"\nallow = [\"ui\", \"settings\"]\n",
            root.display()
        ),
    )
    .unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
        .env("FERRIS_IDEA_CONFIG_DIR", &settings)
        .env("FERRIS_IDEA_UI_BACKGROUND", "1")
        .arg("ui")
        .arg(&root)
        .arg("--trust")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let _ide = Ide {
        child,
        base: base.clone(),
    };
    let end = Instant::now() + Duration::from_secs(120);
    while !drive(&settings, &root, &["status"]).status.success() {
        assert!(Instant::now() < end, "the window did not come up");
        std::thread::sleep(Duration::from_millis(500));
    }

    show_parts(&settings, &root);
    let before = shot(&settings, &root, &base.join("light.png"));
    ok(&settings, &root, &["dismiss"]);

    // `Dark` set through `themes` over the window's MCP, as an agent does.
    let script = base.join("dark.toml");
    std::fs::write(
        &script,
        format!(
            "[ferris-idea]\nkind = \"ui-script\"\nformat = 1\n\n[[step]]\ncapability = \"themes\"\narguments = {{ set = \"{}\" }}\n",
            ThemeId::Dark.name()
        ),
    )
    .unwrap();
    ok(&settings, &root, &["run", script.to_str().unwrap()]);
    show_parts(&settings, &root);
    let after = shot(&settings, &root, &base.join("dark.png"));
    // Kept for a look when the check fails.
    let keep = std::env::var_os("THEME_REACH_KEEP").map(PathBuf::from);
    if let Some(dir) = &keep {
        let _ = std::fs::create_dir_all(dir);
        let _ = before.save(dir.join("light.png"));
        let _ = after.save(dir.join("dark.png"));
    }
    assert_eq!(before.dimensions(), after.dimensions());
    assert!(before.width() > 400 && before.height() > 300);

    let (a, b) = (dominant(&before), dominant(&after));
    let kept: Vec<String> = a
        .iter()
        .zip(&b)
        .enumerate()
        .filter(|(_, (x, y))| x == y)
        .map(|(i, (x, _))| {
            format!(
                "cell {},{} #{:02x}{:02x}{:02x}",
                i as u32 % COLUMNS,
                i as u32 / COLUMNS,
                x[0],
                x[1],
                x[2]
            )
        })
        .collect();
    assert!(
        kept.is_empty(),
        "parts of the window kept the colours of `Light` after `Dark` was chosen: {kept:?}"
    );
}
