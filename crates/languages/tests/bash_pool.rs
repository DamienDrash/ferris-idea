//! SPEC-0042 v29 AK-34 (behaviour 34): in the pool of running servers, shell texts that differ from
//! the saved files are answered from the editor's text, also those opened while
//! bash-language-server still reads the saved files in the background. Before v29 only the first
//! file was sent again, right after its first diagnostics, which can come before the end of that
//! read (the server CI, 2026-12-09). A test binary of its own, because the pool is switched on for
//! the whole process. Skipped without bash-language-server.

use std::time::Duration;

use ferris_idea_languages::insight::{complete_in, symbols_in};
use ferris_idea_languages::pool;

#[tokio::test]
async fn unsaved_shell_texts_are_answered_from_the_editor() {
    let bash = ferris_idea_languages::servers::resolve(ferris_idea_languages::LanguageId::Shell)
        .ok()
        .filter(|r| r.candidate.program == "bash-language-server");
    if bash.is_none() {
        assert!(
            ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
            "required tool missing: bash-language-server"
        );
        eprintln!("skipped: bash-language-server not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!("ferris-idea-bash-pool-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let (run, lib) = (root.join("run.sh"), root.join("lib.sh"));
    // On disk only stubs; the functions are in the editor's texts.
    std::fs::write(&run, "\n").unwrap();
    std::fs::write(&lib, "\n").unwrap();
    pool::enable();
    let wait = Duration::from_secs(60);
    let run_text = "#!/bin/bash\ngreet() {\n  echo \"hi $1\"\n}\ngre\n";
    let lib_text = "#!/bin/bash\nfarewell() {\n  echo \"bye $1\"\n}\nfar\n";
    let (first, second) = tokio::join!(
        complete_in(&root, &run, Some(run_text), 4, 3, 200, wait),
        complete_in(&root, &lib, Some(lib_text), 4, 3, 200, wait),
    );
    for (items, want) in [(first.unwrap(), "greet"), (second.unwrap(), "farewell")] {
        assert!(
            items.iter().any(|i| i.label.trim().starts_with(want)),
            "{want} in {:?}",
            items.iter().map(|i| &i.label).collect::<Vec<_>>()
        );
    }
    let symbols = symbols_in(&root, &lib, Some(lib_text), wait).await.unwrap();
    assert!(symbols.iter().any(|s| s.name == "farewell"), "{symbols:?}");
    let _ = std::fs::remove_dir_all(&root);
}
