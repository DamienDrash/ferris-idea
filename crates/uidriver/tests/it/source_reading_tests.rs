//! The list `tests/source_reading_tests.txt` is complete: every test that reads files of the
//! workspace which its crate does not depend on stands in it, so the merge gate and
//! `scripts/check-pr.sh` run it when such a file changes.
//!
//! The sources are read as rustfmt writes them (an item ends with `}` at its own indentation). A
//! read is found by `CARGO_MANIFEST_DIR` with a way out of the crate, or by an `include…!` of a
//! file outside it, directly in the test or in a function or constant it uses.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const LIST: &str = "crates/uidriver/tests/source_reading_tests.txt";

/// Folders and files outside `crates/` that the selection scripts place themselves: a change of
/// `tests/` tests the whole workspace, the others stand in `INPUTS` of `scripts/ci-affected.py`.
const PLACED: [(&str, &str); 8] = [
    ("", "tests/"),
    ("", "Cargo.lock"),
    ("ferris-idea-ui", "packaging/"),
    ("ferris-idea-ui", "docs/design/assets/"),
    ("ferris-idea-ui", "docs/formats/"),
    ("ferris-idea-core", "docs/formats/"),
    ("ferris-idea-core", "CHANGELOG.md"),
    ("ferris-idea-formats", "scripts/bundle-macos.sh"),
];

/// A function or a constant of one file.
struct Item {
    name: String,
    /// Its path in the test program, as the test runners print it.
    path: String,
    public: bool,
    test: bool,
    file: usize,
    body: String,
    /// What it reads outside its crate, relative to the workspace ("" is the workspace itself).
    reads: BTreeSet<String>,
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for p in entries.flatten().map(|e| e.path()) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if p.is_dir() {
            if !matches!(name, "target" | "fixtures" | "node_modules") {
                rust_files(&p, out);
            }
        } else if name.ends_with(".rs") {
            out.push(p);
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `text` uses the item `name`: a constant by its name, a function by a call or as the
/// argument of one (`map(name)`), so a variable of the same name does not count.
fn uses(text: &str, name: &str) -> bool {
    let constant = !name.contains(char::is_lowercase);
    text.match_indices(name).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + name.len()..]);
        !before.ends_with(is_word)
            && !after.starts_with(is_word)
            && (constant
                || after.starts_with('(')
                || (before.ends_with(['(', ':']) && after.starts_with(')')))
    })
}

/// `base` followed by `path`, with `.` and `..` resolved; `None` above the workspace.
fn join(base: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// The string literals of `code` that can be paths (not the message of an `expect`).
fn literals(code: &str) -> impl Iterator<Item = &str> {
    let parts: Vec<&str> = code.split('"').collect();
    (1..parts.len())
        .step_by(2)
        .filter(|i| !parts[i - 1].ends_with(".expect("))
        .map(|i| parts[i])
        .collect::<Vec<_>>()
        .into_iter()
}

/// What a piece of code reads outside the crate `krate` (its folder), when the code stands in a
/// file of the folder `folder`.
fn outside(code: &str, krate: &str, folder: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let own = format!("{krate}/");
    let mut add = |path: Option<String>| {
        let path = path.unwrap_or_default();
        if path != krate && !path.starts_with(&own) {
            found.insert(path);
        }
    };
    for (at, _) in code.match_indices("CARGO_MANIFEST_DIR\"") {
        // The statement around it.
        let start = code[..at].rfind([';', '{', '}']).map_or(0, |n| n + 1);
        let rest = &code[at + "CARGO_MANIFEST_DIR\"".len()..];
        let rest = &rest[..rest.find(';').unwrap_or(rest.len())];
        if code[start..at].contains("..") {
            add(None); // `format!("{}/../…", env!(…))`: taken as the whole workspace
            continue;
        }
        let ups = rest.matches(".parent()").count();
        let mut path = join(krate, &"../".repeat(ups));
        if let Some(n) = rest.split_once(".ancestors()").map(|(_, r)| r) {
            let n = n.trim_start().strip_prefix(".nth(");
            let n = n.and_then(|n| n.split(')').next()?.parse().ok());
            path = n.and_then(|n| join(krate, &"../".repeat(n)));
        }
        for l in literals(rest) {
            path = path.and_then(|p| join(&p, l));
        }
        add(path);
    }
    for call in ["include_str!(", "include_bytes!(", "include!("] {
        for (at, _) in code.match_indices(call) {
            let rest = code[at + call.len()..].trim_start();
            if let Some(l) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                add(join(folder, l));
            }
        }
    }
    found
}

/// The items of a file; `path` is the file's module path.
fn items(text: &str, path: &str, krate: &str, folder: &str, file: usize) -> Vec<Item> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut modules: Vec<(usize, &str)> = Vec::new();
    let mut attributes = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let code = line.trim_start();
        let indent = line.len() - code.len();
        if code.starts_with("//") || code.is_empty() {
            i += 1;
            continue;
        }
        if code.starts_with('}') {
            modules.retain(|(n, _)| *n < indent);
        }
        if code.starts_with("#[") {
            attributes.push_str(code);
            i += 1;
            continue;
        }
        let public = code.starts_with("pub");
        let mut words = code.split(|c: char| !is_word(c)).filter(|w| !w.is_empty());
        let head = words.find(|w| {
            !matches!(
                *w,
                "pub" | "crate" | "super" | "in" | "async" | "unsafe" | "extern" | "C"
            )
        });
        let mut name = words.next().unwrap_or_default();
        let mut head = head.unwrap_or_default();
        if head == "const" && name == "fn" {
            (head, name) = ("fn", words.next().unwrap_or_default());
        }
        if head == "mod" && code.ends_with('{') {
            modules.push((indent, name));
        }
        if matches!(head, "fn" | "const" | "static") {
            // To the end at the same indentation, or on the first line.
            let mut end = i;
            if !code.ends_with(';') && !code.ends_with('}') {
                let closes = |l: &str| {
                    let c = l.trim_start();
                    l.len() - c.len() == indent && (c.starts_with('}') || c.ends_with(';'))
                };
                end = (i + 1..lines.len())
                    .find(|n| closes(lines[*n]) || (head != "fn" && lines[*n].ends_with(';')))
                    .unwrap_or(lines.len() - 1);
            }
            let body: Vec<&str> = lines[i..=end]
                .iter()
                .copied()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect();
            let body = body.join("\n");
            let inner = modules.iter().map(|(_, m)| *m);
            let full: Vec<&str> = path.split("::").chain(inner).chain([name]).collect();
            let full: Vec<&str> = full.into_iter().filter(|p| !p.is_empty()).collect();
            out.push(Item {
                name: name.to_owned(),
                path: full.join("::"),
                public,
                test: attributes.contains("test]") || attributes.contains("test("),
                file,
                reads: outside(&body, krate, folder),
                body,
            });
            i = end;
        }
        attributes.clear();
        i += 1;
    }
    out
}

/// The target and module path of a source file, relative to its crate.
fn place(file: &str, has_lib: bool) -> Option<(String, String)> {
    let path = file.strip_suffix(".rs")?;
    let (target, rest) = if path == "src/main" {
        ("bin", "")
    } else if let Some(rest) = path.strip_prefix("src/") {
        (if has_lib { "lib" } else { "bin" }, rest)
    } else {
        let rest = path.strip_prefix("tests/")?;
        rest.split_once('/').unwrap_or((rest, ""))
    };
    let module: Vec<&str> = rest
        .split('/')
        .filter(|p| !matches!(*p, "" | "lib" | "main" | "mod"))
        .collect();
    Some((target.to_owned(), module.join("::")))
}

/// The crates of the workspace: package name to folder and the workspace crates its manifest names.
fn crates(root: &Path) -> BTreeMap<String, (String, BTreeSet<String>)> {
    let mut out = BTreeMap::new();
    for dir in std::fs::read_dir(root.join("crates")).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(dir.path().join("Cargo.toml")) else {
            continue;
        };
        let name = text.lines().find_map(|l| l.strip_prefix("name = "));
        let name = name.expect("a package name").trim_matches('"').to_owned();
        let uses = text
            .lines()
            .filter(|l| l.starts_with("ferris-idea-"))
            .map(|l| {
                l.split(|c: char| !is_word(c) && c != '-')
                    .next()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        let folder = format!("crates/{}", dir.file_name().to_string_lossy());
        out.insert(name, (folder, uses));
    }
    out
}

/// Every test that reads outside what its crate depends on: `crate target test` to what it reads.
/// The items of `skip` read nothing that matters; each one met is taken out of the set.
fn source_reading_tests(
    root: &Path,
    skip: &mut BTreeSet<String>,
) -> BTreeMap<String, BTreeSet<String>> {
    let crates = crates(root);
    let mut found = BTreeMap::new();
    for (name, (folder, _)) in &crates {
        let mut reach = BTreeSet::from([name.clone()]);
        let mut todo = vec![name.clone()];
        while let Some(c) = todo.pop() {
            for d in crates.get(&c).map(|c| &c.1).into_iter().flatten() {
                if reach.insert(d.clone()) {
                    todo.push(d.clone());
                }
            }
        }
        let dir = root.join(folder);
        let mut files = Vec::new();
        rust_files(&dir.join("src"), &mut files);
        rust_files(&dir.join("tests"), &mut files);
        let has_lib = dir.join("src/lib.rs").is_file();
        let (mut all, mut targets) = (Vec::new(), Vec::new());
        for f in &files {
            let rel = f.strip_prefix(&dir).unwrap().to_string_lossy();
            let rel = rel.replace('\\', "/");
            let Some((target, module)) = place(&rel, has_lib) else {
                continue;
            };
            let text = std::fs::read_to_string(f).unwrap();
            let parent = format!("{folder}/{}", rel.rsplit_once('/').unwrap().0);
            all.extend(items(&text, &module, folder, &parent, targets.len()));
            targets.push(target);
        }
        for item in all.iter_mut().filter(|i| !i.reads.is_empty()) {
            if skip.remove(&format!("{name} {} {}", targets[item.file], item.path)) {
                item.reads.clear();
            }
        }
        // A file's own item hides a public one of the same name elsewhere.
        let own: BTreeSet<(usize, String)> = all.iter().map(|i| (i.file, i.name.clone())).collect();
        // What an item reads, each item that uses it reads too.
        let mut todo: Vec<usize> = (0..all.len())
            .filter(|i| !all[*i].reads.is_empty())
            .collect();
        while let Some(i) = todo.pop() {
            if all[i].test {
                continue;
            }
            let (name, reads) = (all[i].name.clone(), all[i].reads.clone());
            let (file, public) = (all[i].file, all[i].public);
            for (n, user) in all.iter_mut().enumerate() {
                let near = user.file == file
                    || (public
                        && targets[user.file] == targets[file]
                        && !own.contains(&(user.file, name.clone())));
                if near && n != i && !reads.is_subset(&user.reads) && uses(&user.body, &name) {
                    user.reads.extend(reads.iter().cloned());
                    todo.push(n);
                }
            }
        }
        for item in all.iter().filter(|i| i.test) {
            let unknown = item.reads.iter().filter(|r| {
                let dir = format!("{r}/");
                let placed = PLACED.iter().any(|(c, p)| {
                    (c.is_empty() || c == name) && dir.starts_with(p.trim_end_matches('/'))
                });
                let depended = reach.iter().any(|c| {
                    crates
                        .get(c)
                        .is_some_and(|(f, _)| dir.starts_with(&format!("{f}/")))
                });
                !placed && !depended
            });
            let unknown: BTreeSet<String> = unknown.cloned().collect();
            if !unknown.is_empty() {
                let key = format!("{name} {} {}", targets[item.file], item.path);
                found.insert(key, unknown);
            }
        }
    }
    found
}

/// Whether `path` has the form `pattern`, where `*` stands for any text.
fn matches(pattern: &str, path: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == path,
        Some((head, tail)) => path.strip_prefix(head).is_some_and(|rest| {
            (0..=rest.len())
                .filter(|n| rest.is_char_boundary(*n))
                .any(|n| matches(tail, &rest[n..]))
        }),
    }
}

/// Every source-reading test stands in the list, with files that exist and cover what the check
/// saw it read, and the list names no test that is gone.
#[test]
fn the_list_is_complete() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let list = std::fs::read_to_string(root.join(LIST)).unwrap();
    let (mut run, mut skip) = (BTreeMap::new(), BTreeSet::new());
    for line in list
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let words: Vec<&str> = line.split_whitespace().collect();
        assert!(words.len() > 4, "{LIST}: an incomplete line: {line}");
        let key = words[1..4].join(" ");
        let new = match words[0] {
            "run" => run.insert(key, words[4..].to_vec()).is_none(),
            "skip" => skip.insert(key),
            other => panic!("{LIST}: `{other}` is neither run nor skip"),
        };
        assert!(new, "{LIST}: listed twice: {line}");
    }
    let mut found = source_reading_tests(&root, &mut skip);
    let this = "ferris-idea-uidriver it source_reading_tests::the_list_is_complete";
    assert!(found.contains_key(this), "the check finds itself");
    let mut wrong: Vec<String> = Vec::new();
    for (test, reads) in &found {
        let Some(patterns) = run.get(test) else {
            wrong.push(format!(
                "missing: run {test} <the files it reads, below {reads:?}>"
            ));
            continue;
        };
        for read in reads.iter().filter(|r| !r.is_empty()) {
            if !patterns.iter().any(|p| p.starts_with(read.as_str())) {
                wrong.push(format!("{test} reads {read}, its entry does not"));
            }
        }
    }
    found.retain(|test, _| run.contains_key(test));
    wrong.extend(
        run.keys()
            .filter(|t| !found.contains_key(*t))
            .map(|t| format!("no source-reading test any more: {t}")),
    );
    wrong.extend(
        skip.iter()
            .map(|s| format!("nothing to skip any more: {s}")),
    );
    let mut files = Vec::new();
    for dir in ["crates", "docs", "mobile", "packaging", "scripts"] {
        all_files(&root, dir, &mut files);
    }
    files.push("README.md".into());
    for (test, patterns) in &run {
        for p in patterns {
            // The C and Swift files of the scans are looked for, there need not be one.
            if !p.starts_with("scripts/*") && !p.ends_with(".swift") && !p.ends_with(".c") {
                let known = files.iter().any(|f| matches(p, f));
                if !known {
                    wrong.push(format!("{test}: no file {p}"));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{LIST} is out of date:\n{}",
        wrong.join("\n")
    );
}

/// Every file below `dir`, as paths from `root`.
fn all_files(root: &Path, dir: &str, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(root.join(dir))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{dir}/{name}");
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            out.push(path);
        } else if !matches!(name.as_str(), "target" | "node_modules") {
            all_files(root, &path, out);
        }
    }
}

/// The check sees each way out of a crate the workspace uses, and what stays inside it.
#[test]
fn the_check_finds_reads_outside_the_crate() {
    let reads = |code: &str| -> Vec<String> {
        outside(code, "crates/a", "crates/a/tests/it")
            .into_iter()
            .collect()
    };
    let dir = "env!(\"CARGO_MANIFEST_DIR\")";
    for (code, want) in [
        (
            format!("Path::new({dir}).join(\"../b/src\");"),
            "crates/b/src",
        ),
        (format!("Path::new({dir}).join(\"../..\")"), ""),
        (format!("Path::new({dir}).parent().unwrap();"), "crates"),
        (format!("Path::new({dir}).ancestors().nth(2).unwrap()"), ""),
        (
            format!("concat!({dir}, \"/../b/x.json\");"),
            "crates/b/x.json",
        ),
        (format!("format!(\"{{}}/../b\", {dir});"), ""),
        (
            "include_str!(\"../../../b/x.rs\")".to_owned(),
            "crates/b/x.rs",
        ),
    ] {
        assert_eq!(reads(&code), [want], "{code}");
    }
    assert!(reads(&format!("Path::new({dir}).join(\"src\");")).is_empty());
    assert!(reads("include_str!(\"../fixtures/x.json\")").is_empty());
    let text = "fn up() -> PathBuf {\n    Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../..\")\n}\n\nmod tests {\n    #[test]\n    fn reads() {\n        up();\n    }\n}\n";
    let found = items(text, "m", "crates/a", "crates/a/src", 0);
    let shown: Vec<_> = found.iter().map(|i| (i.path.as_str(), i.test)).collect();
    assert_eq!(shown, [("m::up", false), ("m::tests::reads", true)]);
    assert!(uses(&found[1].body, "up") && !uses(&found[1].body, "u"));
    assert!(uses("x.map(up)", "up") && !uses("x.contains(&up)", "up"));
    assert!(uses("read(&DIR)", "DIR"));
}
