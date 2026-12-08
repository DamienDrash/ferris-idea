//! SPEC-0366 v2 AK-15: the crate `ferris-idea` (`packaging/crates-io/ferris-idea`, a workspace of
//! its own) is a library without a binary that re-exports exactly this version of the SDK.

/// Its source, built here against the SDK of the workspace.
#[path = "../../../packaging/crates-io/ferris-idea/src/lib.rs"]
mod ferris_idea;

const DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packaging/crates-io/ferris-idea"
);

fn read(file: &str) -> String {
    std::fs::read_to_string(format!("{DIR}/{file}")).unwrap()
}

#[test]
fn the_crate_reexports_the_sdk() {
    let connect: fn(&str) -> Result<ferris_idea::Client, ferris_idea::Error> =
        |p| ferris_idea::Client::connect(p);
    let _ = connect;
    assert_eq!(ferris_idea::ErrorCode::NotFound.exit_status(), 3);
    assert_eq!(
        <ferris_idea::verbs::ReadFile as ferris_idea::verbs::Verb>::CAPABILITY,
        "workspace.read_file"
    );
}

#[test]
fn the_manifest_is_a_library_of_the_sdk_version() {
    let manifest = read("Cargo.toml");
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        manifest.contains("\nname = \"ferris-idea\"\n"),
        "{manifest}"
    );
    assert!(
        manifest.contains(&format!("\nversion = \"{version}\"\n")),
        "{manifest}"
    );
    let dependencies = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|d| d.split("\n[").next())
        .unwrap_or_default();
    let lines: Vec<&str> = dependencies
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(lines, [format!("ferris-idea-sdk = \"={version}\"")]);
    assert!(!manifest.contains("path =") || manifest.contains("path = \"src/lib.rs\""));
    assert!(!manifest.contains("[[bin]]"));
    assert!(manifest.contains("\n[workspace]\n"));
    assert!(manifest.contains("publish = [\"crates-io\"]"));
    for field in [
        "description",
        "license",
        "repository",
        "readme",
        "keywords",
        "categories",
    ] {
        assert!(manifest.contains(&format!("\n{field} = ")), "{field}");
    }
    assert!(read("README.md").contains("Early preview (0.0.x). The API will change."));
    assert!(read("LICENSE.md").contains("Apache License"));
    assert!(read(".gitignore").contains("/Cargo.lock"));
    // No binary target by file either.
    assert!(!std::path::Path::new(&format!("{DIR}/src/main.rs")).exists());
    assert!(!std::path::Path::new(&format!("{DIR}/src/bin")).exists());
}
