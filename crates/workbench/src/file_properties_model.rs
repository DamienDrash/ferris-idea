//! What the file property actions offer, ask and say (`SPEC-0336`), without a window: the rows
//! of the File Encoding list, the questions before a reload or a conversion, and the status bar
//! lines. The properties themselves are in [`ferris_idea_core::file_properties`].

use ferris_idea_core::file_properties::{
    Charset, EncodingWhy, FileEncoding, LineSeparator, MAX_BYTES, Refusal, Reload, Safety,
    Unrepresentable,
};
use ferris_idea_i18n::protected;
use ferris_idea_i18n::t;

use crate::dialogs::DrawnQuestion;

/// Title of the list of encodings (behaviour 12).
pub fn encoding_title() -> String {
    t!("e3-encoding-title")
}

/// Title of the list of line separators the status bar opens (behaviour 21).
pub fn separators_title() -> String {
    t!("e3-separators-title")
}

/// Said when an action has no file to act on (behaviour 1).
pub fn no_file() -> String {
    t!("e3-no-file")
}

/// Said for a file of a remote project (behaviour 4).
pub fn remote() -> String {
    t!("e3-properties-remote")
}

/// Why the file was refused, in the window's language. What the system says is shown as it comes.
pub fn why(refusal: &Refusal) -> String {
    match refusal {
        Refusal::OutsideProject => t!("e3-why-outside"),
        Refusal::Missing(e) => t!("e3-why-missing", why = e),
        Refusal::Directory => t!("e3-why-folder"),
        Refusal::TooLarge => t!("e3-why-large", size = MAX_BYTES >> 20),
        Refusal::Binary => t!("e3-why-binary"),
        Refusal::ReadOnly => t!("e3-why-read-only"),
        Refusal::Lossy(u, charset) => lost(u, *charset),
        Refusal::CannotReload(said) | Refusal::Bom(said) => encoding_why(said),
        other => other.to_string(),
    }
}

/// The core's sentence about an encoding in the window's language.
fn encoding_why(said: &str) -> String {
    let Some(why) = EncodingWhy::of(said) else {
        return said.to_owned();
    };
    match why {
        EncodingWhy::Marked(c) => t!("e4-enc-marked", charset = c.name()),
        EncodingWhy::NeedsMark(c) => t!("e4-enc-needs-mark", charset = c.name()),
        EncodingWhy::NotValid(c) => t!("e4-enc-not-valid", charset = c.name()),
        EncodingWhy::NoMark(c) => t!("e4-enc-no-mark", charset = c.name()),
        EncodingWhy::AlwaysMark(c) => t!("e4-enc-always-mark", charset = c.name()),
        EncodingWhy::HasMark => t!("e4-enc-has-mark"),
        EncodingWhy::LacksMark => t!("e4-enc-lacks-mark"),
    }
}

/// Which characters `to` cannot hold.
fn lost(u: &Unrepresentable, to: Charset) -> String {
    protected!(
        "e3-ask-lost",
        n = u.count,
        to = to.name(),
        first = u.first.to_string(),
        code = format!("U+{:04X}", u.first as u32)
    )
    .to_string()
}

/// A row of the File Encoding list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingRow {
    /// Add the byte order mark (`AddBom`).
    AddBom,
    /// Remove the byte order mark (`RemoveBom`).
    RemoveBom,
    /// Change to this encoding.
    Charset(Charset),
}

impl EncodingRow {
    /// The row's text.
    pub fn label(self) -> String {
        match self {
            EncodingRow::AddBom => t!("e3-bom-add"),
            EncodingRow::RemoveBom => t!("e3-bom-remove"),
            EncodingRow::Charset(c) => c.name().into(),
        }
    }
}

/// The rows for a file in `current` (behaviour 12): the byte order mark action that applies,
/// then every encoding; and the row of the current encoding.
pub fn encoding_rows(current: FileEncoding) -> (Vec<EncodingRow>, usize) {
    let mut rows = Vec::new();
    if current.charset == Charset::Utf8 {
        rows.push(if current.bom {
            EncodingRow::RemoveBom
        } else {
            EncodingRow::AddBom
        });
    }
    rows.extend(Charset::ALL.map(EncodingRow::Charset));
    let selected = rows
        .iter()
        .position(|r| *r == EncodingRow::Charset(current.charset))
        .unwrap_or(0);
    (rows, selected)
}

/// An answer to the question of behaviour 12.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingAnswer {
    /// Read the bytes again in the encoding.
    Reload,
    /// Write the text in the encoding.
    Convert,
    /// Do nothing.
    Cancel,
}

/// What choosing another encoding leads to (behaviour 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodingStep {
    /// Reload and convert both change nothing: the encoding is set at once.
    Set(FileEncoding),
    /// The question, with what each answer does.
    Ask(DrawnQuestion, Vec<EncodingAnswer>),
}

/// Judges the change of `name` to `to` from what reloading and converting would do
/// (behaviour 12). Reload is offered only when it is possible; Cancel is the default answer.
pub fn encoding_step(
    name: &str,
    to: Charset,
    reload: &Result<Reload, Refusal>,
    convert: (Safety, Option<Unrepresentable>),
) -> EncodingStep {
    if let (Ok(r), Safety::Same) = (reload, convert.0)
        && r.safety == Safety::Same
    {
        return EncodingStep::Set(r.encoding);
    }
    let mut detail = Vec::new();
    let mut buttons = Vec::new();
    let mut answers = Vec::new();
    match reload {
        Ok(r) => {
            detail.push(match r.safety {
                Safety::Same => protected!("e3-ask-reload-same", to = to.name()).to_string(),
                _ => protected!("e3-ask-reload-changes", to = to.name()).to_string(),
            });
            buttons.push(protected!("e3-ask-reload").to_string());
            answers.push(EncodingAnswer::Reload);
        }
        Err(refusal) => {
            detail.push(protected!("e3-ask-reload-not", why = why(refusal)).to_string())
        }
    }
    detail.push(match convert {
        (Safety::Lossy, Some(u)) => {
            protected!("e3-ask-convert-lossy", to = to.name(), why = lost(&u, to)).to_string()
        }
        (Safety::Same, _) => protected!("e3-ask-convert-same").to_string(),
        _ => protected!("e3-ask-convert", to = to.name()).to_string(),
    });
    buttons.push(protected!("e3-ask-convert-button").to_string());
    answers.push(EncodingAnswer::Convert);
    buttons.push(protected!("e3-ask-cancel").to_string());
    answers.push(EncodingAnswer::Cancel);
    let cancel = buttons.len() - 1;
    EncodingStep::Ask(
        DrawnQuestion {
            message: protected!("e3-ask-encoding", name = name, to = to.name()).to_string(),
            detail: detail.join("\n"),
            buttons,
            default: cancel,
            cancel: Some(cancel),
            keys: Default::default(),
        },
        answers,
    )
}

/// The question before a reload discards unsaved changes (behaviour 13): answer 0 reloads,
/// Cancel is the default.
pub fn reload_unsaved_question(name: &str, to: Charset) -> DrawnQuestion {
    DrawnQuestion {
        message: protected!("e3-ask-reload-unsaved", name = name, to = to.name()).to_string(),
        detail: protected!("e3-ask-reload-unsaved-detail").to_string(),
        buttons: vec![
            protected!("e3-ask-reload-discard").to_string(),
            protected!("e3-ask-cancel").to_string(),
        ],
        default: 1,
        cancel: Some(1),
        keys: Default::default(),
    }
}

/// The question before a conversion that loses characters (behaviour 14): answer 0 converts,
/// Cancel is the default.
pub fn lossy_question(name: &str, to: Charset, lost: Unrepresentable) -> DrawnQuestion {
    DrawnQuestion {
        message: protected!("e3-ask-lossy", name = name, to = to.name()).to_string(),
        detail: protected!("e3-ask-lossy-detail", why = self::lost(&lost, to)).to_string(),
        buttons: vec![
            protected!("e3-ask-convert-anyway").to_string(),
            protected!("e3-ask-cancel").to_string(),
        ],
        default: 1,
        cancel: Some(1),
        keys: Default::default(),
    }
}

/// What happened to one file: its name and the line breaks changed, or why it was refused.
pub type SeparatorResult = (String, Result<usize, String>);

/// The status bar line after converting line separators (behaviour 9); `folders` names the
/// selected folders, which are never converted.
pub fn separator_summary(
    target: LineSeparator,
    results: &[SeparatorResult],
    folders: &[String],
) -> String {
    let name = target.name();
    let mut said = match results {
        [] => String::new(),
        [(file, Ok(0))] => t!("e3-separators-already", file = file, name = name),
        [(file, Ok(n))] => t!("e3-separators-changed", name = name, n = *n, file = file),
        [(file, Err(why))] => t!("e3-separators-not-changed", file = file, why = why),
        many => {
            let changed = many
                .iter()
                .filter(|(_, r)| matches!(r, Ok(n) if *n > 0))
                .count();
            let already = many.iter().filter(|(_, r)| *r == Ok(0)).count();
            let refused: Vec<&SeparatorResult> = many.iter().filter(|(_, r)| r.is_err()).collect();
            let mut said = t!(
                "e3-separators-changed-many",
                name = name,
                changed = changed,
                all = many.len()
            );
            if already > 0 {
                said.push_str("; ");
                said.push_str(&t!("e3-separators-already-had", count = already));
            }
            if let Some((file, Err(why))) = refused.first() {
                said.push_str("; ");
                said.push_str(&t!(
                    "e3-refused",
                    count = refused.len(),
                    file = file,
                    why = why
                ));
            }
            said
        }
    };
    if let Some(first) = folders.first() {
        if !said.is_empty() {
            said.push_str("; ");
        }
        said.push_str(&t!("e3-folders-left-out", n = folders.len(), first = first));
    }
    said
}

/// What happened to one file's read-only state: its name and the new state, or why not.
pub type ReadOnlyResult = (String, Result<bool, String>);

/// The status bar line after toggling the read-only state (behaviour 16).
pub fn read_only_summary(results: &[ReadOnlyResult], folders: &[String]) -> String {
    let mut said = match results {
        [] => String::new(),
        [(file, Ok(true))] => t!("e3-now-read-only", file = file),
        [(file, Ok(false))] => t!("e3-now-writable", file = file),
        [(file, Err(why))] => t!("e3-not-changed", file = file, why = why),
        many => {
            let now = |on: bool| many.iter().filter(|(_, r)| *r == Ok(on)).count();
            let refused: Vec<&ReadOnlyResult> = many.iter().filter(|(_, r)| r.is_err()).collect();
            let mut parts = Vec::new();
            for on in [true, false] {
                if now(on) > 0 {
                    let count = now(on);
                    parts.push(if on {
                        t!("e3-count-read-only", count = count)
                    } else {
                        t!("e3-count-writable", count = count)
                    });
                }
            }
            if let Some((file, Err(why))) = refused.first() {
                parts.push(t!(
                    "e3-refused",
                    count = refused.len(),
                    file = file,
                    why = why
                ));
            }
            t!(
                "e3-read-only-many",
                all = many.len(),
                parts = parts.join(", ")
            )
        }
    };
    if let Some(first) = folders.first() {
        if !said.is_empty() {
            said.push_str("; ");
        }
        said.push_str(&t!("e3-folders-left-out", n = folders.len(), first = first));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::file_properties::{convert_safety, reload_safety};

    /// SPEC-0336 AK-8: the list has the byte order mark action that applies and every encoding,
    /// the current one selected.
    #[test]
    fn encoding_rows_and_the_current_one() {
        let (rows, selected) = encoding_rows(FileEncoding::UTF8);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0].label(), "Add BOM");
        assert_eq!(rows[selected], EncodingRow::Charset(Charset::Utf8));
        let (rows, _) = encoding_rows(FileEncoding::with_bom(Charset::Utf8, true));
        assert_eq!(rows[0], EncodingRow::RemoveBom);
        let (rows, selected) = encoding_rows(FileEncoding::of(Charset::Windows1252));
        let labels: Vec<String> = rows.iter().map(|r| r.label()).collect();
        assert_eq!(
            labels,
            [
                "UTF-8",
                "UTF-16LE",
                "UTF-16BE",
                "ISO-8859-1",
                "windows-1252",
                "US-ASCII"
            ]
        );
        assert_eq!(labels[selected], "windows-1252");
    }

    fn step(text: &str, bytes: &[u8], to: Charset) -> EncodingStep {
        encoding_step(
            "a.txt",
            to,
            &reload_safety(bytes, text, to),
            convert_safety(text, bytes, FileEncoding::of(to)),
        )
    }

    /// SPEC-0336 AK-8, behaviour 12: set at once, or a question whose default is Cancel and
    /// which offers Reload only when it is possible.
    #[test]
    fn the_encoding_question() {
        // ASCII reads and writes the same in ISO-8859-1.
        assert_eq!(
            step("abc", b"abc", Charset::Iso8859_1),
            EncodingStep::Set(FileEncoding::of(Charset::Iso8859_1))
        );
        // UTF-8 "é" to ISO-8859-1: both possible, both change something.
        let EncodingStep::Ask(q, answers) = step("é", "é".as_bytes(), Charset::Iso8859_1) else {
            panic!("a question");
        };
        assert_eq!(q.message, "Change the encoding of a.txt to ISO-8859-1?");
        assert_eq!(q.buttons, ["Reload", "Convert", "Cancel"]);
        assert_eq!(
            answers,
            [
                EncodingAnswer::Reload,
                EncodingAnswer::Convert,
                EncodingAnswer::Cancel
            ]
        );
        assert_eq!((q.default, q.cancel), (2, Some(2)));
        assert_eq!(q.answer_for_key("enter"), Some(2), "Return cancels");
        // To US-ASCII: the bytes are not ASCII, so no Reload; Convert would lose the é.
        let EncodingStep::Ask(q, answers) = step("é", "é".as_bytes(), Charset::UsAscii) else {
            panic!("a question");
        };
        assert_eq!(q.buttons, ["Convert", "Cancel"]);
        assert_eq!(answers, [EncodingAnswer::Convert, EncodingAnswer::Cancel]);
        assert_eq!(q.default, 1);
        assert!(
            q.detail
                .contains("Reload is not possible: its bytes are not valid US-ASCII.")
        );
        assert!(
            q.detail
                .contains("1 character cannot be written in US-ASCII")
        );
        // Unsaved text: converting writes it, so it is asked even for ASCII.
        assert!(matches!(
            step("abcd", b"abc", Charset::Iso8859_1),
            EncodingStep::Ask(..)
        ));
        for q in [
            reload_unsaved_question("a.txt", Charset::Utf8),
            lossy_question(
                "a.txt",
                Charset::UsAscii,
                Unrepresentable {
                    count: 2,
                    first: 'é',
                },
            ),
        ] {
            assert_eq!((q.buttons.len(), q.default, q.cancel), (2, 1, Some(1)));
            assert_eq!(q.answer_for_key("enter"), Some(1));
        }
    }

    /// SPEC-0336 behaviours 9 and 16: what the status bar says.
    #[test]
    fn summaries() {
        let one = |r| vec![("a.txt".to_owned(), r)];
        assert_eq!(
            separator_summary(LineSeparator::Lf, &one(Ok(12)), &[]),
            "Line separators changed to LF: 12 line breaks in a.txt"
        );
        assert_eq!(
            separator_summary(LineSeparator::CrLf, &one(Ok(1)), &[]),
            "Line separators changed to CRLF: 1 line break in a.txt"
        );
        assert_eq!(
            separator_summary(LineSeparator::Cr, &one(Ok(0)), &[]),
            "a.txt already has CR line separators"
        );
        assert_eq!(
            separator_summary(LineSeparator::Lf, &one(Err("it is read-only".into())), &[]),
            "Line separators of a.txt were not changed: it is read-only"
        );
        let many = [
            ("a".to_owned(), Ok(3)),
            ("b".to_owned(), Ok(0)),
            ("c".to_owned(), Err("it is not a text file".to_owned())),
            ("d".to_owned(), Ok(1)),
        ];
        assert_eq!(
            separator_summary(LineSeparator::Lf, &many, &["src".to_owned()]),
            "Line separators changed to LF in 2 of 4 files; 1 already had them; 1 refused (c: it is not a text file); the folder src was left out: select files"
        );
        assert_eq!(
            separator_summary(LineSeparator::Lf, &[], &["a".to_owned(), "b".to_owned()]),
            "2 folders were left out: select files"
        );
        assert_eq!(
            read_only_summary(&[("a.txt".to_owned(), Ok(true))], &[]),
            "a.txt is now read-only"
        );
        assert_eq!(
            read_only_summary(&[("a.txt".to_owned(), Ok(false))], &[]),
            "a.txt is now writable"
        );
        assert_eq!(
            read_only_summary(
                &[
                    ("a".to_owned(), Ok(true)),
                    ("b".to_owned(), Ok(false)),
                    ("c".to_owned(), Err("it is outside the project".to_owned())),
                ],
                &[]
            ),
            "3 files: 1 now read-only, 1 now writable, 1 refused (c: it is outside the project)"
        );
    }
}
