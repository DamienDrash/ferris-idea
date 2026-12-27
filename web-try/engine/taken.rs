// The desktop's files the engine is built from, unchanged, with what is used of them. One list for the build
// (`build.rs`: a missing file stops it) and for the test that `web-try/README.md` names each with its reason.
const TAKEN: &[(&str, &str)] = &[
    ("languages/src/lib.rs", "`LanguageId`"),
    ("languages/src/syntax.rs", "the whole module"),
    ("languages/src/folding.rs", "the whole module"),
    ("languages/src/java_reassigned.rs", "the whole module"),
    ("core/src/fuzzy.rs", "the whole module"),
    ("ui/src/theme.rs", "`capture_key`"),
    ("database/src/lib.rs", "`Dialect`"),
    ("database/src/script.rs", "the whole module"),
    ("database/src/sql_colours.rs", "the whole module"),
    ("database/src/completion.rs", "`KEYWORDS`"),
    ("workbench/src/sql_console_model.rs", "`statements_to_run`"),
];
