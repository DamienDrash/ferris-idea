//! Takes pieces of the desktop's source over unchanged at build time, so that the page cannot drift from them:
//! the languages by file name (`LanguageId`), the colour role of a syntax capture (`capture_key`), the SQL
//! dialects with their keywords, which statement of a script runs, and the syntax module, whose calls to grammars that are no dependency of the
//! engine go to `crate::absent`. The list and the reason for each file stand in `web-try/README.md`.
use std::{collections::BTreeSet, env, fs, path::Path, process::exit};

include!("taken.rs");

/// Ends the build with one readable sentence.
fn stop(file: &str, why: &str) -> ! {
    println!(
        "cargo::error=crates/{file}: {why}. The page in the browser is built from this file (web-try/README.md, \
         \"Taken from the desktop\"): adapt web-try/engine/build.rs and src/lib.rs to its new place or shape"
    );
    exit(1)
}

fn read(file: &str) -> String {
    let path = Path::new("../../crates").join(file);
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(&path).unwrap_or_else(|error| stop(file, &format!("not readable ({error})")))
}

/// The text of `file` from `from` up to `to`, without `to`.
fn piece(file: &str, from: &str, to: &str) -> String {
    let text = read(file);
    let Some(start) = text.find(from) else {
        stop(
            file,
            &format!("`{}` is gone", from.lines().last().unwrap_or(from)),
        )
    };
    let Some(length) = text[start..].find(to) else {
        stop(
            file,
            &format!(
                "what followed `{}` is gone",
                from.lines().last().unwrap_or(from)
            ),
        )
    };
    text[start..start + length].to_owned()
}

fn main() {
    for (file, _) in TAKEN {
        read(file);
    }
    println!("cargo:rerun-if-changed=taken.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let write = |name: &str, text: &str| {
        fs::write(Path::new(&out).join(name), text).expect("the build folder takes files");
    };

    write(
        "language.rs",
        &piece(
            "languages/src/lib.rs",
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\npub enum LanguageId",
            "/// Ignore files whose lines",
        ),
    );
    write(
        "keys.rs",
        &piece(
            "ui/src/theme.rs",
            "/// The suffixes of language-specific capture names",
            "/// Which keys a file's semantic tokens take",
        ),
    );
    let rules = "\n}\n\nimpl Dialect {";
    let end = "\n    }\n}\n";
    let dialect = piece(
        "database/src/lib.rs",
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]\n\
         #[serde(rename_all = \"lowercase\")]\npub enum Dialect",
        rules,
    ) + &piece("database/src/lib.rs", rules, end)
        + end;
    write("dialect.rs", &dialect);
    let words = piece(
        "database/src/completion.rs",
        "const KEYWORDS: &[&str]",
        "\n\n",
    );
    write("words.rs", &format!("pub {words}"));

    let console = "workbench/src/sql_console_model.rs";
    let run = piece(
        console,
        "pub fn statements_to_run(",
        "/// The statements Explain takes",
    );
    let at = piece(console, "pub fn statement_at(", "/// The text of a cell.");
    write("statements.rs", &(run + &at));

    let queries = fs::canonicalize("../../crates/languages/queries")
        .unwrap_or_else(|error| stop("languages/queries", &format!("not readable ({error})")));
    let mut syntax = piece(
        "languages/src/syntax.rs",
        "use std::ops::Range;",
        "#[cfg(test)]\nmod tests {",
    )
    .replace("\"../queries/", &format!("\"{}/", queries.display()))
    // The engine stays on tree-sitter 0.26, where the captures of a match are a field and children are
    // counted in `usize`: 0.27 brings a `malloc` and `free` for wasm32 that trust every address, beside
    // the checking ones of `alloc.rs`.
    .replace(".captures()", ".captures")
    .replace("node.child(i)", "node.child(i as u32)");
    let manifest = fs::read_to_string("Cargo.toml").expect("the engine's own manifest");
    let named: BTreeSet<String> = syntax
        .match_indices("tree_sitter_")
        .filter_map(|(at, _)| Some(syntax[at..].split_once("::")?.0.to_owned()))
        .collect();
    for grammar in named {
        if !manifest.contains(&format!("\n{} = ", grammar.replace('_', "-"))) {
            syntax = syntax.replace(&format!("{grammar}::"), "crate::absent::");
        }
    }
    write("syntax.rs", &syntax);
}
