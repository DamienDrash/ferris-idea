use std::path::Path;

use ferris_idea_i18n::{Arg, Catalog};
use ferris_idea_languages::inspections::{fixes_at, inspect_text};

use super::*;

/// `pattern` with a value in each place, and the values.
fn filled(pattern: &str) -> (String, Vec<&'static str>) {
    let values: Vec<&str> = ["Vaaa", "Vbbb", "Vccc", "Vddd"]
        .into_iter()
        .take(pattern.matches("{}").count())
        .collect();
    let english = values
        .iter()
        .fold(pattern.to_owned(), |s, v| s.replacen("{}", v, 1));
    (english, values)
}

/// SPEC-0369 behaviour 14: in English every message is the sentence the crate gives, and German,
/// Chinese and Bulgarian say it in their own words with every name in it.
#[test]
fn every_message_and_title_is_said_in_every_language_with_its_names() {
    let languages = ["de", "zh-CN", "bg"].map(Catalog::new);
    for (table, words) in [(MESSAGES, said as fn(&str) -> String), (TITLES, title)] {
        for (pattern, id) in table {
            let (english, values) = filled(pattern);
            assert_eq!(words(&english), english, "{id}");
            let args: Vec<(&str, Arg<'_>)> = ["a", "b", "c", "d"]
                .into_iter()
                .zip(&values)
                .map(|(name, value)| (name, Arg::from(*value)))
                .collect();
            for catalogue in &languages {
                let shown = catalogue.format(id, &args);
                assert_ne!(shown, english, "{id} {}", catalogue.tag());
                for (i, value) in values.iter().enumerate() {
                    // A name the English sentence says twice may stand once.
                    assert!(
                        shown.contains(value),
                        "{id} {} lacks value {i}: {shown}",
                        catalogue.tag()
                    );
                }
            }
        }
    }
}

const SAMPLES: [(&str, &str); 6] = [
    (
        "A.java",
        r#"import java.util.List;
class A {
    private int unused;
    private int f;
    private void never() {}
    void f(String s, int p, int[] a, int[] b) {
        try { g(); } catch (Exception e) { }
        if (s == "x") {}
        Integer i = 1, j = 2;
        if (i == j) {}
        double d = p / 2;
        s.trim();
        a.equals(b);
        String t = "" + a;
        System.out.println(a);
        a.toString();
        if (p == 1 == true) {}
        if (s.length() == 0) {}
        p = p;
        if (p > 0);
        if (1 == 1) {}
        if (p > 1) {} else if (p > 1) {}
        while (false) {}
        new Integer(3);
        synchronized (this) {}
        String n = null;
        n.length();
        String u = (String) s;
        int local = 3;
        Runnable r = new Runnable() { public void run() { g(); } };
        Runnable q = () -> { g(); };
        java.util.function.Function<String, Integer> m = x -> x.length();
    }
    public boolean equals(Object o) { return false; }
}
"#,
    ),
    (
        "A.kt",
        r#"private class Never
fun f(unused: Int, a: IntArray, b: IntArray, n: Int, s: String) {
    try { g() } catch (e: Exception) { }
    s.trim()
    a == b
    a.toString()
    println(a)
    val t = "x$a"
    val d = (n / 2).toDouble()
    n === 1000
}
"#,
    ),
    (
        "a.py",
        "import os\n\nitem = 1\n\n\ndef outer(item):\n    return item\n\n\nclass A:\n    def g(self):\n        return 1\n\n\ndef h():\n    value = 2\n    missing_name()\n\n\ntry:\n    h()\nexcept:\n    pass\n",
    ),
    (
        "a.properties",
        "key=1  \nkey=2\n# This is an test of of the teh colour and color\n",
    ),
    ("a.js", "if (a == b) {}\n"),
    ("a.txt", "<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> b\n"),
];

/// SPEC-0369 behaviour 14: what the inspections really report and offer is in the tables, so a
/// changed sentence of the languages crate cannot go back to English unnoticed.
#[test]
fn what_the_inspections_report_and_offer_is_in_the_tables() {
    let dir = std::env::temp_dir().join(format!("ferris-idea-findings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut seen = 0;
    for (name, text) in SAMPLES {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        for f in inspect_text(Path::new(&path), text) {
            assert!(of(MESSAGES, &f.message).is_some(), "{name}: {}", f.message);
            seen += 1;
            for fix in fixes_at(&path, text, f.start) {
                // "Disable rule '…'" is the inspections page's (`inspection_words`).
                let known =
                    of(TITLES, &fix.title).is_some() || fix.title.starts_with("Disable rule '");
                assert!(known, "{name}: {}", fix.title);
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(of(MESSAGES, ferris_idea_languages::spring::FIELD_INJECTION).is_some());
    assert!(seen > 25, "{seen}");
}

/// Only Ferris IDEA's own findings are worded: a server's sentence stays, even one of ours.
#[test]
fn a_servers_message_stays_as_it_is() {
    let of_a_server = "clang: Variable 'x' is never used";
    assert_eq!(problem(of_a_server, None), of_a_server);
    assert_eq!(
        problem("Variable 'x' is never used", None),
        "Variable 'x' is never used"
    );
}
