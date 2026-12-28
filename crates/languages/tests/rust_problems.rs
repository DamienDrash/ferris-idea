//! `SPEC-0042` AK-59 (v32, behaviours 50 and 51): a type error and a missing module reach the
//! editor's diagnostics from the real rust-analyzer, while typing and after the save. A test
//! binary of its own, because the pool is switched on for the whole process. Skipped without
//! rust-analyzer.

use std::path::Path;
use std::time::{Duration, Instant};

use ferris_idea_languages::watched_files::Kind;
use ferris_idea_languages::{lsp::Diagnostic, pool};

/// rust-analyzer answers, not only the rustup proxy without the component.
fn available() -> bool {
    std::process::Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// The newest diagnostics of `file` once they satisfy `want`.
async fn wait_for(file: &Path, what: &str, want: impl Fn(&[Diagnostic]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut last = Vec::new();
    while Instant::now() < deadline {
        if let Some((_, d)) = pool::diagnostics_since(0)
            .1
            .into_iter()
            .find(|(p, _)| p == file)
        {
            if want(&d) {
                return;
            }
            last = d;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("{what}: {last:?}");
}

fn has(found: &[Diagnostic], code: &str, source: Option<&str>) -> bool {
    found.iter().any(|d| {
        d.code.as_deref() == Some(code) && source.is_none_or(|s| d.source.as_deref() == Some(s))
    })
}

#[tokio::test]
async fn semantic_errors_come_while_typing_and_the_compilers_after_the_save() {
    if !available() {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "required tool missing: rust-analyzer"
        );
        eprintln!("skipped: rust-analyzer not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!("ferris-idea-ra-late-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"late\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let root = root.canonicalize().unwrap();
    let file = root.join("src/main.rs");
    let good = "fn main() {}\n";
    std::fs::write(&file, good).unwrap();
    ferris_idea_core::trust::trust_for_process(&root);
    pool::enable();

    pool::sync_text(&root, &file, good).await.unwrap();
    wait_for(&file, "a clean file", |d| d.is_empty()).await;

    // Typed, not saved.
    let bad =
        format!("{good}#[allow(dead_code)]\nfn wrong() -> i32 {{ \"text\" }}\nmod nichtda;\n");
    pool::sync_text(&root, &file, &bad).await.unwrap();
    wait_for(&file, "both errors while typing", |d| {
        has(d, "E0308", None) && has(d, "E0583", None)
    })
    .await;

    // Saved: the disk watch tells it, and the compiler has its say.
    std::fs::write(&file, &bad).unwrap();
    pool::disk_changed(&root, vec![("src/main.rs".into(), Kind::Changed)]);
    wait_for(&file, "the compiler's errors after the save", |d| {
        has(d, "E0308", Some("rustc")) && has(d, "E0583", Some("rustc"))
    })
    .await;

    // Repaired and saved: nothing stays behind.
    pool::sync_text(&root, &file, good).await.unwrap();
    std::fs::write(&file, good).unwrap();
    pool::disk_changed(&root, vec![("src/main.rs".into(), Kind::Changed)]);
    wait_for(&file, "the repaired file", |d| d.is_empty()).await;

    rust_optimize_imports(&root, &file).await;
    pool::shutdown();
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0075 v8 AK-9. Only rustc knows that the write! macro needs Write in scope.
async fn rust_optimize_imports(root: &Path, file: &Path) {
    use ferris_idea_languages::format::organize_imports_in;

    let body = r#"pub use std::sync::Arc;
fn main() {
    let mut s = String::new();
    write!(s, "hello").unwrap();
}
"#;
    let src = format!(
        "use std::time::Duration;\nuse std::fmt::{{Write, Debug, Formatter as F}};\n{body}"
    );
    pool::sync_text(root, file, &src).await.unwrap();
    std::fs::write(file, &src).unwrap();
    pool::disk_changed(root, vec![("src/main.rs".into(), Kind::Changed)]);
    wait_for(file, "compiler warnings", |d| {
        has(d, "unused_imports", Some("rustc"))
    })
    .await;

    let wait = Duration::from_secs(30);
    let (done, _) = organize_imports_in(root, file, &src, wait).await.unwrap();
    assert_eq!(done.removed, ["Duration", "Debug", "F"], "{done:?}");
    assert_eq!(done.text, format!("use std::fmt::Write;\n{body}"));
    assert_eq!(std::fs::read_to_string(file).unwrap(), src);

    // The old compiler ranges still match, but this buffer now uses Duration.
    let edited = format!("{src}fn keep(_: Duration) {{}}\n");
    let (kept, summary) = organize_imports_in(root, file, &edited, wait)
        .await
        .unwrap();
    assert!(kept.text.contains("use std::time::Duration;"));
    assert!(kept.removed.is_empty());
    assert!(summary.contains("saved Cargo source file"));
}
