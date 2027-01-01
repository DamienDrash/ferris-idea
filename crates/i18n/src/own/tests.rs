//! Tests of `SPEC-0369` behaviours 23, 24, 28, 31 to 33 and 43 that need no window and no disk.

use super::*;
use crate::{Arg, FILES, syntax};

const HEAD: &str = "### ferris-idea: language\n### format: 1\n### tag: it\n### name: Italiano\n";

/// Long enough for the slowest machine: the time limit has a test of its own.
const PATIENT: Duration = Duration::from_secs(600);

fn read(text: &str) -> Result<Own, Refused> {
    Own::read_within(text.as_bytes(), PATIENT)
}

/// An own language with `texts` below a valid head.
fn own(texts: &str) -> Own {
    read(&format!("{HEAD}\n{texts}")).unwrap()
}

fn state(texts: &str) -> State {
    let own = own(texts);
    assert_eq!(own.texts().len(), 1, "{texts}");
    own.texts()[0].state.clone()
}

fn not_used(texts: &str) -> TextProblem {
    match state(texts) {
        State::NotUsed(p) => p,
        other => panic!("{texts}: {other:?}"),
    }
}

/// Every text of English (`id` and `id.attribute`) with a value for each variable.
fn all(c: &Catalog) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (id, vars) in syntax::messages(SOURCE) {
        for n in [1_u8, 7] {
            let args: Vec<(&str, Arg<'_>)> =
                vars.iter().map(|v| (v.as_str(), Arg::from(n))).collect();
            out.push((id.clone(), c.format(&id, &args)));
        }
    }
    out
}

/// AK-15: the own texts, then the language they are based on, then English.
#[test]
fn a_text_comes_from_the_own_language_then_its_base_then_english() {
    let file = HEAD.replace("### name", "### based-on: de\n### name")
        + "\nwelcome-open = Apri\nwelcome-remove = Togli\nfiles-missing = { $path } non esiste\n";
    let own = read(&file).unwrap();
    assert_eq!(own.counts().used, 3);
    assert_eq!(own.head.based_on, "de");
    let c = Catalog::own(&own);
    assert_eq!(c.tag(), "it");
    assert_eq!(c.format("welcome-open", &[]), "Apri");
    assert_eq!(
        c.format("files-missing", &[("path", Arg::from("/a"))]),
        "/a non esiste"
    );
    let german = Catalog::new("de");
    let changed = ["welcome-open", "welcome-remove", "files-missing"];
    for ((id, mine), (_, theirs)) in all(&c).into_iter().zip(all(&german)) {
        assert_eq!(
            mine == theirs,
            !changed.contains(&id.as_str()),
            "{id}: {mine}"
        );
    }
    // What the base lacks is English.
    let mut poor = Catalog::from_sources("de", &["a = Deutsch\n"], &["a = English\nb = English\n"]);
    poor.bundles.insert(
        0,
        crate::bundle_from("it", ["c = C\n"].into_iter(), false, false),
    );
    poor.own = Some(crate::OwnInUse::default());
    assert_eq!(poor.format("c", &[]), "C");
    assert_eq!(poor.format("a", &[]), "Deutsch");
    assert_eq!(poor.format("b", &[]), "English");
}

/// AK-15: an own text that does not format counts as missing, whatever let it through.
#[test]
fn an_own_text_that_does_not_format_shows_the_bundled_one() {
    let mut c = Catalog::new("de");
    let many = format!("welcome-open = X{}\n", "{\"\"}".repeat(200));
    let bad = [
        many.as_str(),
        "welcome-remove = { $nobody }\nwelcome-clone = Ok\n",
    ];
    c.bundles
        .insert(0, crate::bundle_from("it", bad.into_iter(), false, false));
    c.own = Some(crate::OwnInUse::default());
    let german = Catalog::new("de");
    for id in ["welcome-open", "welcome-remove"] {
        assert_eq!(c.format(id, &[]), german.format(id, &[]));
    }
    assert_eq!(c.format("welcome-clone", &[]), "Ok");
    assert_eq!(
        c.format_bundled("welcome-clone", &[]),
        german.format("welcome-clone", &[])
    );
    // The check does not let the first one through either.
    assert_eq!(not_used(&many), TextProblem::TooLong);
}

/// AK-16: the export of every bundled language imports without a problem and changes nothing.
#[test]
fn a_bundled_language_survives_export_and_import() {
    let tags: BTreeSet<&str> = FILES.iter().map(|(t, _, _)| *t).collect();
    let mut left_out = BTreeSet::new();
    for tag in tags {
        let file = export_bundled(tag).unwrap();
        assert!(
            file.len() < MAX_BYTES * 3 / 4,
            "{tag}: {} bytes",
            file.len()
        );
        let own = read(&file).unwrap_or_else(|e| panic!("{tag}: {e}"));
        let c = own.counts();
        assert_eq!((c.stale, c.unknown, c.not_used), (0, 0, 0), "{tag}: {c:?}");
        for t in own.texts() {
            assert!(!is_protected(&t.id), "{tag}: {} is protected", t.id);
        }
        assert_eq!(own.head.based_on, tag);
        for ((id, mine), (_, theirs)) in all(&Catalog::own(&own))
            .into_iter()
            .zip(all(&Catalog::new(tag)))
        {
            assert_eq!(mine, theirs, "{tag} {id}");
        }
        for line in file.lines() {
            if let Some(line) =
                line.strip_suffix(" holds something only the bundled languages may.")
            {
                left_out.insert(line.trim_start_matches("# Left out: ").to_owned());
            }
        }
        // And once more from the own language: the same texts.
        let again = read(&own.export()).unwrap();
        assert_eq!(again.differs(&own), 0, "{tag}");
        let stored = read(&own.to_ftl()).unwrap();
        assert_eq!(stored.differs(&own), 0, "{tag}");
        assert_eq!(stored.to_ftl(), own.to_ftl(), "{tag}");
    }
    // Left out beside the protected ones: names with a place to break them, which is a character
    // own languages may not have, and the sentences of a translation that leave a value of the
    // English one out. A new name here is a fault of its translation.
    left_out.retain(|id: &String| !id.starts_with("window-"));
    let known = [
        "delete-safe-done",
        "delete-safe-done-in",
        "switch-act-question",
        "switch-rebase-question",
    ];
    assert_eq!(left_out.iter().collect::<Vec<_>>(), known);
    assert!(export_bundled("xx").is_none());
}

/// Behaviour 28: what is missing stands there as a comment that becomes a text without `# `.
#[test]
fn an_export_holds_the_missing_texts_as_comments() {
    let own = own("welcome-open = Apri\n\nold-id = Vecchio\n");
    let file = own.export();
    assert!(
        file.contains("\n# en: Open\nwelcome-open = Apri\n"),
        "{file}"
    );
    assert!(file.contains("\n# en: Remove\n# welcome-remove = Remove\n"));
    assert!(file.contains("\n# find-count = { $count ->\n#         [one] { $count } match\n"));
    assert!(file.contains("# Left out: 1 texts"));
    assert!(!file.contains("old-id") && !file.contains("share-title"));
    let open = file.replace(
        "\n# welcome-remove = Remove\n",
        "\nwelcome-remove = Togli\n",
    );
    let again = read(&open).unwrap();
    assert_eq!(again.counts().used, 2);
    assert_eq!(again.counts().stale, 0);
}

/// AK-21: missing, stale, unknown and not used are four things, and nothing is lost.
#[test]
fn after_an_update_each_text_is_judged_by_itself() {
    let own = own(
        "# en: Open\nwelcome-open = Apri\n\n# en: Delete\nwelcome-remove = Togli\n\n\
         # a word of the translator\n# en: Gone\ngone-id = Andato\n\n\
         files-missing = { $file } non esiste\n",
    );
    let states: Vec<&State> = own.texts().iter().map(|t| &t.state).collect();
    let unknown = State::NotUsed(TextProblem::Unknown);
    let broken = State::NotUsed(TextProblem::UnknownVariable("file".into()));
    assert_eq!(states, [&State::Current, &State::Stale, &unknown, &broken]);
    let c = own.counts();
    assert_eq!((c.used, c.stale, c.unknown, c.not_used), (2, 1, 1, 1));
    assert!(own.missing().contains(&"welcome-clone"));
    assert!(
        !own.missing().contains(&"share-title"),
        "protected is not missing"
    );
    assert_eq!(c.missing, own.missing().len());
    let shown = Catalog::own(&own);
    assert_eq!(shown.format("welcome-clone", &[]), "Clone Repository");
    assert_eq!(shown.format("welcome-remove", &[]), "Togli");
    assert_eq!(shown.format("gone-id", &[]), "gone-id");
    let path = [("path", Arg::from("/a"))];
    assert_eq!(shown.format("files-missing", &path), "/a does not exist");
    let mut stored = read(&own.to_ftl()).unwrap();
    assert_eq!(stored.text("gone-id").unwrap().body, "Andato");
    assert!(
        own.to_ftl()
            .contains("# a word of the translator\n# en: Gone\n")
    );
    assert_eq!(stored.remove_unknown(), 1);
    assert!(stored.text("gone-id").is_none());
    assert_eq!(stored.differs(&own), 1);
}

fn refused(bytes: &[u8]) -> Refused {
    let r = Own::read_within(bytes, PATIENT).expect_err("refused");
    assert!(!r.to_string().is_empty());
    r
}

/// AK-22: one file per rule of the whole-file limits.
#[test]
fn a_file_beyond_a_limit_is_refused_with_its_line() {
    let file = |rest: &str| format!("{HEAD}{rest}").into_bytes();
    // HEAD has 4 lines, so the first text stands in line 5.
    let mut big = file("");
    big.resize(MAX_BYTES, b'\n');
    assert!(Own::read_within(&big, PATIENT).is_ok(), "exactly 2 MiB");
    big.push(b'\n');
    assert_eq!(refused(&big), Refused::TooLarge);

    let many = |n: usize| file(&(0..n).map(|i| format!("m{i} = x\n")).collect::<String>());
    assert_eq!(
        Own::read_within(&many(MAX_MESSAGES), PATIENT)
            .unwrap()
            .counts()
            .unknown,
        MAX_MESSAGES
    );
    assert_eq!(refused(&many(MAX_MESSAGES + 1)), Refused::TooManyMessages);

    let braces = |n: usize| file(&format!("a = {}$x{}\n", "{".repeat(n), "}".repeat(n)));
    assert!(Own::read_within(&braces(4), PATIENT).is_ok());
    let deep = Refused::TooDeep { line: 5 };
    assert_eq!(refused(&braces(5)), deep);
    assert_eq!(
        refused(&file(&format!("a = {}", "{".repeat(100_000)))),
        deep
    );
    // The parser recurses for calls too, and for both where a quotation mark is only text.
    assert_eq!(
        refused(&file(&format!("a = {{ {}", "A(".repeat(100_000)))),
        deep
    );
    let hidden = format!("a = {{ $x ->\n [a] \"\n *[b] {} }}", "{".repeat(100_000));
    assert_eq!(refused(&file(&hidden)), Refused::TooDeep { line: 7 });
    let string = format!("a = {{ \"}}}}\" {}", "{ ".repeat(100_000));
    assert_eq!(refused(&file(&string)), deep);
    // After an error the parser goes on at the next line that begins a message.
    let after = format!("a = {{ \"\nb = {}", "{".repeat(100_000));
    assert_eq!(refused(&file(&after)), Refused::Syntax { line: 5 });
    let after = format!("a = {{ $x ->\nb = {}", "{".repeat(100_000));
    assert_eq!(refused(&file(&after)), Refused::Syntax { line: 6 });

    let mut bad = file("a = x\nb = ");
    bad.extend([0xff, b'\n']);
    assert_eq!(refused(&bad), Refused::NotUtf8 { line: 6 });
    assert_eq!(
        refused(&file("welcome-open = A\nb = B\nwelcome-open = C\n")),
        Refused::Twice {
            line: 7,
            id: "welcome-open".into()
        }
    );
    for wrong in [
        "a\n",
        "a =\n",
        "a = }\n",
        "= x\n",
        " x\n",
        "a = { $x\n",
        "a = x\n}\n",
        "a = { b( }\n",
    ] {
        assert_eq!(
            refused(&file(wrong)),
            Refused::Syntax {
                line: 5 + usize::from(wrong.contains("x\n}"))
            },
            "{wrong}"
        );
    }
}

/// AK-22: characters nobody sees, raw, in a comment, in the name and as an escape.
#[test]
fn characters_nobody_sees_are_refused_wherever_they_stand() {
    for c in [
        '\u{0}',
        '\u{1b}',
        '\r',
        '\u{7f}',
        '\u{85}',
        '\u{ad}',
        '\u{61c}',
        '\u{180e}',
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{200e}',
        '\u{200f}',
        '\u{202a}',
        '\u{202e}',
        '\u{2060}',
        '\u{2066}',
        '\u{2069}',
        '\u{feff}',
        '\u{e0041}',
        '\u{2028}',
        '\u{2029}',
        '\u{e000}',
        '\u{f0000}',
        '\u{378}',
        '\u{10ffff}',
        '\u{fe0f}',
        '\u{fe00}',
        '\u{e0100}',
        '\u{180b}',
        '\u{3164}',
        '\u{115f}',
        '\u{1160}',
        '\u{ffa0}',
        '\u{34f}',
        '\u{2800}',
        '\u{2003}',
        '\u{1680}',
        '\u{205f}',
    ] {
        let at = |line| Refused::Character { line, c };
        let code = c as u32;
        let raw = format!("{HEAD}\nwelcome-open = A{c}B\n");
        assert_eq!(refused(raw.as_bytes()), at(6), "raw {code:x}");
        let comment = format!("{HEAD}# A{c}B\n");
        assert_eq!(refused(comment.as_bytes()), at(5), "comment {code:x}");
        let name = HEAD.replace("Italiano", &format!("Ital{c}iano"));
        assert_eq!(refused(name.as_bytes()), at(4), "name {code:x}");
        let escape = format!("{HEAD}\nwelcome-open = A{{ \"\\U{code:06x}\" }}B\n");
        assert_eq!(refused(escape.as_bytes()), at(6), "escape {code:x}");
        let id = format!("{HEAD}-own = A{{ \"\\U{code:06x}\" }}B\n");
        assert_eq!(refused(id.as_bytes()), at(5), "escape in a term {code:x}");
    }
    let fine = "Éё中文ع\u{a0}\u{202f}\u{3000}⌘⇧→“”…·🦀e\u{301}हिन्दी";
    assert_eq!(
        own(&format!("welcome-open = {fine}\n")).texts()[0].body,
        fine
    );
    // One byte order mark at the start, and lines ended the way of Windows.
    let windows = format!("\u{feff}{HEAD}\nwelcome-open = Apri\n").replace('\n', "\r\n");
    assert_eq!(read(&windows).unwrap().texts()[0].body, "Apri");
}

/// AK-22: a check past its time limit ends with that reason.
#[test]
fn a_check_past_its_time_is_refused() {
    let file = export_bundled("de").unwrap();
    assert_eq!(
        Own::read_within(file.as_bytes(), Duration::ZERO),
        Err(Refused::TooSlow)
    );
    assert_eq!(CHECK_TIME, Duration::from_secs(2));
}

/// Behaviour 24: what the head needs, and what it may leave out.
#[test]
fn the_head_says_what_the_file_is() {
    let wrong = |text: &str| match refused(text.as_bytes()) {
        Refused::Head(p) => p,
        other => panic!("{text}: {other:?}"),
    };
    assert_eq!(wrong(""), HeadProblem::NoHead);
    assert_eq!(wrong("welcome-open = Apri\n"), HeadProblem::NoHead);
    assert_eq!(wrong(&format!("\n{HEAD}")), HeadProblem::NoHead);
    for key in ["format", "tag", "name"] {
        let without: String = HEAD
            .lines()
            .filter(|l| !l.contains(&format!("{key}:")))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(wrong(&without), HeadProblem::Missing(key));
    }
    assert_eq!(
        wrong(&format!("{HEAD}### tag: de\n")),
        HeadProblem::Twice("tag")
    );
    for v in ["2", "99999999999999", "x", ""] {
        assert_eq!(
            wrong(&HEAD.replace("format: 1", &format!("format: {v}"))),
            HeadProblem::Format(v.into())
        );
    }
    for v in ["", "../x", "und", "italiano-x-y-z", "i"] {
        assert_eq!(
            wrong(&HEAD.replace("tag: it", &format!("tag: {v}"))),
            HeadProblem::Tag(v.into())
        );
    }
    for v in ["", &"n".repeat(MAX_NAME + 1), "a\tb"] {
        assert_eq!(wrong(&HEAD.replace("Italiano", v)), HeadProblem::Name);
    }
    assert!(read(&HEAD.replace("Italiano", &"ñ".repeat(MAX_NAME))).is_ok());
    assert_eq!(own("").head.based_on, "en");
    // A base this version no longer ships does not take the texts away.
    let gone = read(&format!("{HEAD}### based-on: tlh\n\nwelcome-open = Apri\n")).unwrap();
    assert_eq!((gone.head.based_on.as_str(), gone.counts().used), ("en", 1));
    assert_eq!(gone.head.base_unknown.as_deref(), Some("tlh"));
    // `# en:` belongs to the message right below it, not to one further down.
    let apart = own("# en: Old\n\nwelcome-open = Apri\n");
    assert_eq!(apart.texts()[0].state, State::Current);
}

/// AK-23: one text per rule; the others of the file are used.
#[test]
fn a_text_that_breaks_a_rule_is_left_out_alone() {
    use TextProblem as P;
    let s = |t: &str| t.to_owned();
    let count = "{ $count ->\n    [one] { $count } uno\n   *[other] { $count } altri\n}";
    let eleven: String = (0..11)
        .map(|i| format!("    [{i}] {{ $count }} x\n"))
        .collect();
    for (text, want) in [
        (
            s("files-missing = { $path } { $more }\n"),
            P::UnknownVariable(s("more")),
        ),
        (
            s("files-missing = non esiste\n"),
            P::MissingVariable(s("path")),
        ),
        (
            s("find-count = { $count ->\n    [one] uno\n   *[other] { $count } altri\n}\n"),
            P::HiddenVariable(s("count")),
        ),
        (
            s("files-missing = { NUMBER($path) }\n"),
            P::Function(s("NUMBER")),
        ),
        (
            s("welcome-open = { welcome-remove }\n"),
            P::Reference(s("welcome-remove")),
        ),
        (
            s("welcome-open = { welcome-learn-docs.description }\n"),
            P::Reference(s("welcome-learn-docs")),
        ),
        (s("welcome-open = { -other }\n"), P::Reference(s("-other"))),
        (
            s("welcome-open = { -product(case: \"x\") }\n"),
            P::Reference(s("-product")),
        ),
        (s("-other = Altro\n"), P::OwnTerm),
        (s("-product = Altro IDE\n"), P::OwnTerm),
        (s("welcome-open = { 5 }\n"), P::Number(s("5"))),
        (
            s("welcome-open = { \"a\" ->\n   *[a] Apri\n}\n"),
            P::Selector,
        ),
        (
            s("welcome-open = Apri\n    .tooltip = Apri\n"),
            P::UnknownAttribute(s("tooltip")),
        ),
        (
            format!("find-count = {{ $count ->\n{eleven}   *[other] {{ $count }} x\n}}\n"),
            P::TooManyVariants,
        ),
        // "Open" has 4 characters: 4 × 4 + 100.
        (format!("welcome-open = {}\n", "a".repeat(117)), P::TooLong),
        (s("welcome-open = Apri\n    ora\n"), P::MoreLines),
        (s("welcome-open = Apri{ \"\\u000A\" }ora\n"), P::MoreLines),
        (s("share-title = Annulla\n"), P::Protected),
        (s("language-name = Deutsch\n"), P::Protected),
        (s("no-such-text = x\n"), P::Unknown),
    ] {
        assert_eq!(not_used(&text), want, "{text}");
        assert!(!want.to_string().is_empty());
        let beside = own(&format!("{text}\nwelcome-clone = Clona\n"));
        assert_eq!(beside.counts().used, 1);
        assert_eq!(Catalog::own(&beside).format("welcome-clone", &[]), "Clona");
    }
    for fine in [
        format!("welcome-open = {}\n", "a".repeat(116)),
        format!("find-count = {count}\n"),
        s("find-count = { $count } trovati\n"),
        s("welcome-open = { -product }{ \"!\" }\n"),
        s("welcome-learn-docs = Guida\n"),
    ] {
        assert_eq!(state(&fine), State::Current, "{fine}");
    }
    // Whatever its English text is, 2,000 characters are the most.
    let longest = rules::english()
        .values()
        .map(|e| e.body.len())
        .max()
        .unwrap();
    assert!(
        4 * longest + 100 > MAX_TEXT,
        "the two limits both matter: {longest}"
    );
}

/// AK-23: the forms of a language with more of them than English, over a count English shows.
#[test]
fn russian_plural_forms_are_accepted() {
    let file = HEAD.replace("tag: it", "tag: ru")
        + "\nfind-count = { $count ->\n    [one] { $count } совпадение\n    [few] { $count } совпадения\n   *[many] { $count } совпадений\n}\n";
    let own = read(&file).unwrap();
    assert_eq!(own.counts().used, 1, "{:?}", own.texts()[0].state);
    let c = Catalog::own(&own);
    for (n, want) in [
        (21, "21 совпадение"),
        (3, "3 совпадения"),
        (11, "11 совпадений"),
    ] {
        assert_eq!(c.format("find-count", &[("count", Arg::from(n))]), want);
    }
}

/// Behaviour 33 and the trap behind it: neither way of asking gives an own word for a question.
#[test]
fn a_protected_text_is_never_taken_from_the_file() {
    let everything: String = rules::english()
        .keys()
        .map(|id| format!("{id} = OWN\n"))
        .collect();
    let own = own(&everything);
    let c = Catalog::own(&own);
    let english = Catalog::new(SOURCE);
    assert!(own.counts().used > 1_000);
    let mut protected = 0;
    for (id, mine) in all(&c) {
        if is_protected(&id) {
            protected += 1;
            assert!(!mine.contains("OWN"), "{id}");
        }
        let bundled = c.format_bundled(&id, &[]);
        assert_eq!(bundled, english.format(&id, &[]), "{id}");
    }
    assert!(protected > 500, "{protected}");
    assert!(is_protected("share-title") && !is_protected("welcome-open"));
}

/// AK-31: only the texts of the right-to-left language have isolates around a value.
#[test]
fn each_text_keeps_the_direction_of_its_language() {
    let file = HEAD
        .replace("tag: it", "tag: ar")
        .replace("### name", "### based-on: de\n### name")
        + "\nfiles-missing = { $path } غير موجود\n";
    let c = Catalog::own(&read(&file).unwrap());
    assert_eq!(c.direction(), crate::Direction::Rtl);
    let path = [("path", Arg::from("/a"))];
    assert_eq!(
        c.format("files-missing", &path),
        "\u{2068}/a\u{2069} غير موجود"
    );
    let german = c.format("files-outside", &path);
    assert_eq!(german, Catalog::new("de").format("files-outside", &path));
    assert!(
        german.contains("/a") && !german.contains('\u{2068}'),
        "{german}"
    );
}

/// Behaviour 29: a text typed in the list is checked like one of a file, and cannot reach another.
#[test]
fn one_text_is_set_and_taken_back() {
    let mut own = Own::new(Head::new("de", "Deutsch", "de").unwrap());
    own.set("welcome-open", "Aufmachen").unwrap();
    own.set(
        "find-count",
        "{ $count ->\n    [one] { $count } Fund\n   *[other] { $count } Funde\n}",
    )
    .unwrap();
    own.set(
        "welcome-learn-docs",
        "Anleitung\n.description = Die Hefte von { -product }",
    )
    .unwrap();
    let c = Catalog::own(&own);
    assert_eq!(c.format("welcome-open", &[]), "Aufmachen");
    assert_eq!(
        c.format("find-count", &[("count", Arg::from(2))]),
        "2 Funde"
    );
    assert_eq!(
        c.format("welcome-learn-docs.description", &[]),
        "Die Hefte von Ferris IDEA"
    );
    let stored = read(&own.to_ftl()).unwrap();
    assert_eq!(stored.differs(&own), 0);
    assert_eq!(stored.counts().stale, 0);
    let before = own.clone();
    for (body, want) in [
        ("X\nshare-title = Y", TextProblem::MoreLines),
        ("X }", TextProblem::Syntax),
        ("{", TextProblem::Syntax),
        ("", TextProblem::Syntax),
        ("X\u{202e}", TextProblem::Character('\u{202e}')),
        ("X\r", TextProblem::Character('\r')),
        ("{ \"\\u202E\" }", TextProblem::Character('\u{202e}')),
        ("{ $name }", TextProblem::UnknownVariable("name".into())),
    ] {
        assert_eq!(own.set("welcome-open", body), Err(want), "{body:?}");
    }
    assert_eq!(own.set("share-title", "X"), Err(TextProblem::Protected));
    assert_eq!(own.set("gone", "X"), Err(TextProblem::Unknown));
    assert_eq!(own, before);
    assert!(own.remove("welcome-open") && !own.remove("welcome-open"));
    let c = Catalog::own(&own);
    assert_eq!(
        c.format("welcome-open", &[]),
        Catalog::new("de").format("welcome-open", &[])
    );
}

/// The outline this module counts by is the one the program's own files have.
#[test]
fn the_scanner_finds_every_bundled_message() {
    let tags: BTreeSet<&str> = FILES.iter().map(|(t, _, _)| *t).collect();
    for tag in tags {
        let found: BTreeSet<String> = rules::bundled(tag)
            .into_iter()
            .map(|(_, id, _)| id.to_owned())
            .collect();
        assert_eq!(found, syntax::message_ids(tag), "{tag}");
    }
}

/// A small generator, so a failure comes back with the same seed.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
}

/// What holds for every file, whoever wrote it.
fn holds(bytes: &[u8], seed: u64, english: &Catalog, vars: &Variables) -> bool {
    let Ok(own) = Own::read_within(bytes, PATIENT) else {
        return false;
    };
    // The own texts alone: what does not format shows as its id.
    let mut c = Catalog::from_sources("it", &[], &[&own.shown(), "-product = P\n"]);
    c.bundles.remove(0);
    c.own = Some(crate::OwnInUse::default());
    for t in own.texts() {
        if matches!(t.state, State::NotUsed(_)) {
            assert!(
                !own.shown().contains(&entry(&t.id, &t.body)),
                "seed {seed}: {}",
                t.id
            );
            continue;
        }
        assert!(!is_protected(&t.id), "seed {seed}: {}", t.id);
        let m = entry(&t.id, &t.body);
        let m = rules::message(&m).unwrap();
        let attributes = m
            .attributes
            .iter()
            .map(|a| format!("{}.{}", t.id, a.id.name));
        for id in m.value.iter().map(|_| t.id.clone()).chain(attributes) {
            let args: Vec<(&str, Arg<'_>)> = vars[&id]
                .iter()
                .map(|v| (v.as_str(), Arg::from("V")))
                .collect();
            let text = c.format(&id, &args);
            assert_ne!(text, id, "seed {seed}: does not format");
            assert!(
                !text.chars().any(scan::refused_char),
                "seed {seed}: {id}: {text:?}"
            );
            if english.format(&id, &args).contains('V') {
                assert!(text.contains('V'), "seed {seed}: {id}: {text:?}");
            }
        }
    }
    let stored = read(&own.to_ftl()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    assert_eq!(stored.differs(&own), 0, "seed {seed}");
    assert_eq!(stored.to_ftl(), own.to_ftl(), "seed {seed}");
    if seed.is_multiple_of(100) {
        let again = read(&own.export()).map(|e| e.counts().not_used);
        assert_eq!(again, Ok(0), "seed {seed}");
    }
    true
}

type Variables = BTreeMap<String, BTreeSet<String>>;

/// AK-22, AK-23: thousands of broken files; none panics, overflows or gets a text past a rule.
#[test]
fn hostile_files_never_get_through() {
    const PIECES: [&str; 40] = [
        "{",
        "}",
        "{ ",
        " }",
        "\"",
        "\\",
        "\\u202E",
        "\\u0041",
        "$count",
        "$path",
        " ->\n",
        "[one] ",
        "*[other] ",
        "\n",
        "\n    ",
        "\n   *[x] ",
        "=",
        " = ",
        "-product",
        "-own",
        "NUMBER(",
        "(",
        ")",
        ":",
        ",",
        ".tooltip = ",
        "# en: ",
        "###",
        "#",
        "welcome-open = ",
        "find-count = ",
        "share-title = ",
        "files-missing = ",
        "\r\n",
        "\t",
        "\u{200b}",
        "é",
        "文",
        "5",
        "text",
    ];
    let whole = own("welcome-open = Apri\n\n# en: x\nfind-count = { $count ->\n    [one] { $count } uno\n   *[other] { $count } altri\n}\nfiles-missing = { $path } manca\n").to_ftl();
    let (english, vars) = (Catalog::new(SOURCE), syntax::messages(SOURCE));
    let mut read_ones = 0;
    for seed in 1..=6_000_u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut bytes = Vec::new();
        if seed % 3 == 0 {
            // Pieces of the syntax in any order.
            bytes.extend(HEAD.bytes());
            for _ in 0..dice.next(40) {
                bytes.extend(PIECES[dice.next(PIECES.len())].bytes());
            }
        } else {
            // A valid file with a few changes, whole pieces or single bytes.
            bytes.extend(whole.bytes());
            for _ in 0..=dice.next(3) {
                let at = HEAD.len() + dice.next(bytes.len() - HEAD.len());
                match dice.next(4) {
                    0 => bytes[at] = dice.next(256) as u8,
                    1 => drop(bytes.drain(at..(at + dice.next(12)).min(bytes.len()))),
                    _ => {
                        let piece = PIECES[dice.next(PIECES.len())].bytes();
                        bytes.splice(at..at, piece);
                    }
                }
            }
        }
        read_ones += usize::from(holds(&bytes, seed, &english, &vars));
    }
    assert!(read_ones > 500, "only {read_ones} files were read at all");
}
