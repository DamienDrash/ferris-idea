//! Embeds every message file under `locales/<language tag>/<area>.ftl` (SPEC-0369 behaviour 5):
//! a new language is a new folder, no code changes. Nothing is read from disk at run time.

use std::{env, fmt::Write as _, fs, path::Path};

fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files = Vec::new();
    for tag in fs::read_dir(&dir).expect("crates/i18n/locales") {
        let tag = tag.expect("locale folder").path();
        let Some(name) = tag.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if !tag.is_dir() {
            continue;
        }
        assert!(
            !name.is_empty()
                && name.split('-').all(|p| {
                    !p.is_empty() && p.len() <= 8 && p.bytes().all(|b| b.is_ascii_alphanumeric())
                }),
            "crates/i18n/locales/{name}: a folder is a language tag such as de, zh-CN or pt-BR"
        );
        for file in fs::read_dir(&tag).expect("locale files") {
            let file = file.expect("locale file").path();
            if file.extension().and_then(|e| e.to_str()) != Some("ftl") {
                continue;
            }
            let area = file
                .file_name()
                .and_then(|n| n.to_str())
                .expect("file name")
                .to_owned();
            files.push((name.clone(), area, file));
        }
    }
    files.sort();
    let mut out =
        String::from("/// (language tag, file name, contents) of every embedded message file.\n");
    out.push_str("pub(crate) static FILES: &[(&str, &str, &str)] = &[\n");
    for (tag, area, path) in &files {
        writeln!(
            out,
            "    ({tag:?}, {area:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .expect("write");
    }
    out.push_str("];\n");
    let dest = Path::new(&env::var("OUT_DIR").expect("out dir")).join("files.rs");
    fs::write(dest, out).expect("write files.rs");
}
