//! Languages of a person's own (`SPEC-0369` behaviours 23, 24, 28, 31 to 33): one Fluent file with
//! a whole language or with a few texts changed in a bundled one. This module reads such a file,
//! checks it, writes it, and exports a language as one. It opens no file itself; what it is given
//! comes from nobody the program trusts, so every limit holds at every reading.
//!
//! Whoever wrote the file, three things stay true: a protected message is never taken from it, no
//! text holds a character nobody sees, and a text that is used shows every value its English
//! message shows.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    time::{Duration, Instant},
};

use unic_langid::LanguageIdentifier;

use crate::{Catalog, NAME_ID, SOURCE, shipped, shipped_tag};

mod rules;
mod scan;

use scan::{Clock, refused_char};

/// The largest file, in bytes.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// The most messages in one file.
pub const MAX_MESSAGES: usize = 10_000;
/// The longest name of a language, in characters.
pub const MAX_NAME: usize = 60;
/// How long the check of one file may take.
pub const CHECK_TIME: Duration = Duration::from_secs(2);
/// How deep braces, and brackets within them, may nest.
const MAX_DEPTH: usize = 4;
/// The longest text in characters, whatever its English one is.
const MAX_TEXT: usize = 2_000;
/// The most variants of one selector, when the English text has no more.
const MAX_VARIANTS: usize = 10;
/// The form of the file this program writes, and the newest it reads.
const FORMAT: u32 = 1;
/// The first line of every file.
const FIRST: &str = "### ferris-idea: language";

/// Why a whole file is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Larger than [`MAX_BYTES`].
    TooLarge,
    /// Not UTF-8.
    NotUtf8 {
        /// Where, from 1.
        line: usize,
    },
    /// A character nobody sees, or one that changes the order of letters.
    Character {
        /// Where, from 1.
        line: usize,
        /// Which.
        c: char,
    },
    /// Braces or brackets nested too deep.
    TooDeep {
        /// Where, from 1.
        line: usize,
    },
    /// Not Fluent.
    Syntax {
        /// Where, from 1.
        line: usize,
    },
    /// More than [`MAX_MESSAGES`].
    TooManyMessages,
    /// An id for the second time.
    Twice {
        /// Where, from 1.
        line: usize,
        /// Which.
        id: String,
    },
    /// The head is missing or wrong.
    Head(HeadProblem),
    /// The check took longer than [`CHECK_TIME`].
    TooSlow,
}

/// What is wrong with the head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeadProblem {
    /// The file does not begin with the line that says what it is.
    NoHead,
    /// A line of it is missing.
    Missing(&'static str),
    /// A line stands there twice.
    Twice(&'static str),
    /// The form is newer than this program knows, or no number.
    Format(String),
    /// No language tag.
    Tag(String),
    /// The name is empty or longer than [`MAX_NAME`].
    Name,
}

/// Why a single text is not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextProblem {
    /// Ferris IDEA always shows its own words here.
    Protected,
    /// English has no message of this id.
    Unknown,
    /// The id begins with `-`: a term.
    OwnTerm,
    /// An attribute English does not have; empty for a text where English has only attributes.
    UnknownAttribute(String),
    /// A value English does not pass.
    UnknownVariable(String),
    /// A value of English that is not there.
    MissingVariable(String),
    /// A value English shows that one form of the text does not.
    HiddenVariable(String),
    /// A call of a function.
    Function(String),
    /// A reference to another message or term.
    Reference(String),
    /// A number written as a placeable.
    Number(String),
    /// A selector over something else than a value of the message.
    Selector,
    /// More than 10 variants in one selector, and more than English has.
    TooManyVariants,
    /// Too long beside the English text.
    TooLong,
    /// More lines than the English text.
    MoreLines,
    /// Not Fluent (only for a text typed in the list).
    Syntax,
    /// A refused character (only for a text typed in the list).
    Character(char),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::TooLarge => write!(f, "the file is larger than 2 MiB"),
            Refused::NotUtf8 { line } => write!(f, "line {line}: the file is not UTF-8"),
            Refused::Character { line, c } => {
                write!(
                    f,
                    "line {line}: the character U+{:04X} is not allowed",
                    *c as u32
                )
            }
            Refused::TooDeep { line } => {
                write!(f, "line {line}: braces are nested deeper than {MAX_DEPTH}")
            }
            Refused::Syntax { line } => write!(f, "line {line}: this is not Fluent"),
            Refused::TooManyMessages => write!(f, "the file has more than {MAX_MESSAGES} messages"),
            Refused::Twice { line, id } => write!(f, "line {line}: `{id}` stands there twice"),
            Refused::Head(p) => write!(f, "the head of the file: {p}"),
            Refused::TooSlow => write!(f, "checking the file took too long"),
        }
    }
}

impl fmt::Display for HeadProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HeadProblem::NoHead => write!(f, "the first line is not `{FIRST}`"),
            HeadProblem::Missing(key) => write!(f, "`{key}` is missing"),
            HeadProblem::Twice(key) => write!(f, "`{key}` stands there twice"),
            HeadProblem::Format(v) => write!(
                f,
                "format `{v}` is not known, this version reads format {FORMAT}"
            ),
            HeadProblem::Tag(v) => write!(f, "`{v}` is no language tag"),
            HeadProblem::Name => write!(f, "the name has 1 to {MAX_NAME} characters"),
        }
    }
}

impl fmt::Display for TextProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TextProblem::Protected => write!(f, "always shown in Ferris IDEA's own words"),
            TextProblem::Unknown => write!(f, "this version has no such text"),
            TextProblem::OwnTerm => write!(f, "terms of its own are not allowed"),
            TextProblem::UnknownAttribute(a) if a.is_empty() => {
                write!(f, "the English text has attributes only")
            }
            TextProblem::UnknownAttribute(a) => write!(f, "the English text has no `.{a}`"),
            TextProblem::UnknownVariable(v) => write!(f, "the English text has no `${v}`"),
            TextProblem::MissingVariable(v) => write!(f, "`${v}` is missing"),
            TextProblem::HiddenVariable(v) => {
                write!(f, "`${v}` is not shown in every form, as it is in English")
            }
            TextProblem::Function(n) => write!(f, "the function `{n}` is not allowed"),
            TextProblem::Reference(n) => write!(f, "the reference to `{n}` is not allowed"),
            TextProblem::Number(n) => write!(f, "write {n} without braces"),
            TextProblem::Selector => write!(f, "a selector needs a value of the message"),
            TextProblem::TooManyVariants => write!(f, "more than {MAX_VARIANTS} variants"),
            TextProblem::TooLong => write!(f, "much longer than the English text"),
            TextProblem::MoreLines => write!(f, "more lines than the English text"),
            TextProblem::Syntax => write!(f, "this is not Fluent"),
            TextProblem::Character(c) => {
                write!(f, "the character U+{:04X} is not allowed", *c as u32)
            }
        }
    }
}

/// What the head of the file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    /// The language tag: plural rules and writing direction.
    pub tag: String,
    /// The name the person gave it. Shown only with the mark that it is theirs (behaviour 36).
    pub name: String,
    /// The bundled language behind it.
    pub based_on: String,
    /// A language `based-on` names that this version does not ship; English stands in.
    pub base_unknown: Option<String>,
}

impl Head {
    /// A head, when tag and name are allowed.
    pub fn new(tag: &str, name: &str, based_on: &str) -> Result<Head, HeadProblem> {
        let id = tag
            .parse::<LanguageIdentifier>()
            .ok()
            .filter(|id| !id.language.is_empty())
            .map(|id| id.to_string())
            .filter(|id| id.len() <= 35)
            .ok_or_else(|| HeadProblem::Tag(tag.chars().take(35).collect()))?;
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME
            || name
                .chars()
                .any(|c| matches!(c, '\n' | '\t') || refused_char(c))
        {
            return Err(HeadProblem::Name);
        }
        let base = shipped_tag(based_on);
        Ok(Head {
            tag: id,
            name: name.to_owned(),
            base_unknown: base.is_none().then(|| based_on.chars().take(35).collect()),
            based_on: base.unwrap_or_else(|| SOURCE.to_owned()),
        })
    }

    /// The head of a file that may be refused as a whole, to know which language stands in for it.
    /// It names bundled languages only, so it is safe to read from a file nobody confirmed.
    pub fn of(bytes: &[u8]) -> Option<Head> {
        if bytes.len() > MAX_BYTES {
            return None;
        }
        let clock = Clock(Instant::now().checked_add(CHECK_TIME));
        Head::read(&scan::text_of(bytes, clock).ok()?).ok()
    }

    /// Reads the `###` lines a file begins with. Lines it does not know are left alone.
    fn read(text: &str) -> Result<Head, HeadProblem> {
        let mut lines = text.lines();
        if lines.next().map(str::trim_end) != Some(FIRST) {
            return Err(HeadProblem::NoHead);
        }
        const KEYS: [&str; 4] = ["format", "tag", "name", "based-on"];
        let mut found: BTreeMap<&'static str, &str> = BTreeMap::new();
        for line in lines.map_while(|l| l.strip_prefix("###")) {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            if let Some(key) = KEYS.into_iter().find(|k| *k == key.trim())
                && found.insert(key, value.trim()).is_some()
            {
                return Err(HeadProblem::Twice(key));
            }
        }
        let need = |key| found.get(key).copied().ok_or(HeadProblem::Missing(key));
        let format = need("format")?;
        if format.parse() != Ok(FORMAT) {
            return Err(HeadProblem::Format(format.chars().take(20).collect()));
        }
        let based_on = found.get("based-on").copied().unwrap_or(SOURCE);
        Head::new(need("tag")?, need("name")?, based_on)
    }

    fn write(&self) -> String {
        format!(
            "{FIRST}\n### format: {FORMAT}\n### tag: {}\n### name: {}\n### based-on: {}\n\
             ### made-with: {}\n",
            self.tag,
            self.name,
            self.based_on,
            env!("CARGO_PKG_VERSION")
        )
    }
}

/// What becomes of one text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Shown.
    Current,
    /// Shown, but the English text has changed since it was written.
    Stale,
    /// Not shown; the language behind it stands in.
    NotUsed(TextProblem),
}

/// One text of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnText {
    /// The id of its message (of a term with its `-`).
    pub id: String,
    /// The line it stands in; 0 for one set since.
    pub line: usize,
    /// What stands after `id =`, as Fluent.
    pub body: String,
    /// The `# en:` lines: the English text it was written for.
    pub english: Option<String>,
    /// Whether it is shown.
    pub state: State,
    /// The other comment lines above it.
    comments: Vec<String>,
}

/// How many texts of a file are what (behaviour 31).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Shown, the stale ones among them.
    pub used: usize,
    /// English texts the file does not have; the protected ones are not counted.
    pub missing: usize,
    /// Written for an older English text.
    pub stale: usize,
    /// English no longer has the id.
    pub unknown: usize,
    /// Left out because they break a rule.
    pub not_used: usize,
}

/// A language of the person's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// Its head.
    pub head: Head,
    texts: Vec<OwnText>,
}

impl Own {
    /// An empty one, for the first text a person changes.
    pub fn new(head: Head) -> Own {
        let texts = Vec::new();
        Own { head, texts }
    }

    /// Reads and checks a file within [`CHECK_TIME`].
    pub fn read(bytes: &[u8]) -> Result<Own, Refused> {
        Own::read_within(bytes, CHECK_TIME)
    }

    /// [`Own::read`] with a time of its own.
    pub fn read_within(bytes: &[u8], time: Duration) -> Result<Own, Refused> {
        if bytes.len() > MAX_BYTES {
            return Err(Refused::TooLarge);
        }
        let clock = Clock(Instant::now().checked_add(time));
        let text = scan::text_of(bytes, clock)?;
        let head = Head::read(&text).map_err(Refused::Head)?;
        let mut ids = BTreeSet::new();
        let mut texts = Vec::new();
        for (i, raw) in scan::scan(&text, clock)?.into_iter().enumerate() {
            if i % 64 == 0 {
                clock.ask()?;
            }
            let line = raw.line;
            let id = id_of(raw.text);
            if !ids.insert(id) {
                let id = id.to_owned();
                return Err(Refused::Twice { line, id });
            }
            let checked = check(id, raw.text).map_err(|broken| match broken {
                Broken::Syntax => Refused::Syntax { line },
                Broken::Character(c) => Refused::Character { line, c },
            })?;
            let (english, comments) = split_comments(&raw.comments);
            let state = match checked {
                Err(problem) => State::NotUsed(problem),
                Ok(()) if english.as_deref().is_some_and(|e| is_stale(id, e)) => State::Stale,
                Ok(()) => State::Current,
            };
            texts.push(OwnText {
                id: id.to_owned(),
                line,
                body: body_of(raw.text),
                english,
                state,
                comments,
            });
        }
        clock.ask()?;
        Ok(Own { head, texts })
    }

    /// Its texts in the order of the file.
    pub fn texts(&self) -> &[OwnText] {
        &self.texts
    }

    /// The text of `id`.
    pub fn text(&self, id: &str) -> Option<&OwnText> {
        self.texts.iter().find(|t| t.id == id)
    }

    /// The ids English has and this file does not, without the protected ones.
    pub fn missing(&self) -> Vec<&'static str> {
        let own: BTreeSet<&str> = self.texts.iter().map(|t| t.id.as_str()).collect();
        let mut out: Vec<&str> = rules::english()
            .iter()
            .filter(|(id, e)| !e.protected && !own.contains(*id))
            .map(|(id, _)| *id)
            .collect();
        out.sort_unstable();
        out
    }

    /// The numbers the window shows.
    pub fn counts(&self) -> Counts {
        let mut c = Counts {
            missing: self.missing().len(),
            ..Counts::default()
        };
        for t in &self.texts {
            match &t.state {
                State::Current => c.used += 1,
                State::Stale => {
                    c.used += 1;
                    c.stale += 1;
                }
                State::NotUsed(TextProblem::Unknown) => c.unknown += 1,
                State::NotUsed(_) => c.not_used += 1,
            }
        }
        c
    }

    /// Sets the text of `id` as a person typed it, written for today's English text. A text that
    /// breaks a rule is not taken.
    pub fn set(&mut self, id: &str, body: &str) -> Result<(), TextProblem> {
        if !rules::english().contains_key(id) {
            return Err(TextProblem::Unknown);
        }
        if let Some(c) = body.chars().find(|c| refused_char(*c)) {
            return Err(TextProblem::Character(c));
        }
        let text = entry(id, body.trim_end());
        match scan::scan(&text, Clock(None)).as_deref() {
            Ok([one]) if one.text == text => {}
            _ => return Err(TextProblem::Syntax),
        }
        check(id, &text).map_err(|broken| match broken {
            Broken::Syntax => TextProblem::Syntax,
            Broken::Character(c) => TextProblem::Character(c),
        })??;
        let new = OwnText {
            id: id.to_owned(),
            line: 0,
            body: body_of(&text),
            english: english_body(id).map(str::to_owned),
            state: State::Current,
            comments: Vec::new(),
        };
        match self.texts.iter_mut().find(|t| t.id == id) {
            Some(old) => *old = new,
            None => self.texts.push(new),
        }
        Ok(())
    }

    /// Takes the text of `id` back, so the language behind it shows. False when there was none.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.texts.len();
        self.texts.retain(|t| t.id != id);
        self.texts.len() < before
    }

    /// Removes the texts English no longer has, and says how many they were.
    pub fn remove_unknown(&mut self) -> usize {
        let before = self.texts.len();
        self.texts
            .retain(|t| t.state != State::NotUsed(TextProblem::Unknown));
        before - self.texts.len()
    }

    /// How many texts differ from those of `other`, added and removed ones among them.
    pub fn differs(&self, other: &Own) -> usize {
        let of = |o: &Own| -> BTreeMap<String, String> {
            o.texts
                .iter()
                .map(|t| (t.id.clone(), t.body.clone()))
                .collect()
        };
        let (a, b) = (of(self), of(other));
        let changed = a.iter().filter(|(id, body)| b.get(*id) != Some(body));
        changed.count() + b.keys().filter(|id| !a.contains_key(*id)).count()
    }

    /// The file as the program stores it: every text, also the ones it does not use.
    pub fn to_ftl(&self) -> String {
        let mut out = self.head.write();
        for t in &self.texts {
            out.push('\n');
            for c in &t.comments {
                out.push_str(c);
                out.push('\n');
            }
            if let Some(english) = &t.english {
                comment(&mut out, "# en:", english);
            }
            out.push_str(&entry(&t.id, &t.body));
            out.push('\n');
        }
        out
    }

    /// The file a person gives away or goes on translating (behaviour 28): the texts in use, and
    /// every other English text as a comment.
    pub fn export(&self) -> String {
        let used = self
            .texts
            .iter()
            .filter(|t| matches!(t.state, State::Current | State::Stale))
            .map(|t| (t.id.as_str(), (t.english.as_deref(), t.body.as_str())))
            .collect();
        let left_out = self.texts.len() - BTreeMap::len(&used);
        export_of(&self.head, &used, left_out)
    }

    /// The messages that are shown, as one Fluent file.
    fn shown(&self) -> String {
        let used = |t: &&OwnText| matches!(t.state, State::Current | State::Stale);
        self.texts
            .iter()
            .filter(used)
            .map(|t| entry(&t.id, &t.body) + "\n")
            .collect()
    }
}

/// The export of the bundled language `tag` (behaviour 28), based on itself: imported again it
/// changes nothing.
pub fn export_bundled(tag: &str) -> Option<String> {
    let tag = shipped_tag(tag)?;
    let name = Catalog::new(&tag).format(NAME_ID, &[]);
    let head = Head::new(&tag, &name, &tag).ok()?;
    let texts = rules::bundled(&tag);
    let used = texts
        .iter()
        .map(|(_, id, body)| (*id, (None, body.as_str())))
        .collect();
    Some(export_of(&head, &used, 0))
}

/// One file with `used` (id, the English text it was written for when that is not today's, text)
/// and the rest of English as comments.
fn export_of(head: &Head, used: &BTreeMap<&str, (Option<&str>, &str)>, left_out: usize) -> String {
    let mut out = head.write();
    if left_out > 0 {
        out.push_str(&format!(
            "\n# Left out: {left_out} texts that Ferris IDEA does not use.\n"
        ));
    }
    let english = rules::english();
    let mut file = "";
    for (area, id, body) in rules::bundled(SOURCE) {
        let Some(e) = english.get(id) else { continue };
        if area != file {
            file = area;
            out.push_str(&format!("\n## {}\n", area.trim_end_matches(".ftl")));
            if e.protected && area != "meta.ftl" {
                out.push_str(
                    "## Left out: these texts are about security and always come from Ferris IDEA.\n",
                );
            }
        }
        if e.protected {
            continue;
        }
        let own = used.get(id);
        let text = entry(id, own.map_or(&body, |(_, b)| *b));
        if own.is_some() && !matches!(check(id, &text), Ok(Ok(()))) {
            out.push_str(&format!(
                "\n# Left out: {id} holds something only the bundled languages may.\n"
            ));
            continue;
        }
        out.push('\n');
        comment(
            &mut out,
            "# en:",
            own.and_then(|(e, _)| *e).unwrap_or(&body),
        );
        if own.is_some() {
            out.push_str(&text);
            out.push('\n');
        } else {
            comment(&mut out, "#", &text);
        }
    }
    out
}

/// Whether `id` always comes from the bundled files (behaviour 33).
pub fn is_protected(id: &str) -> bool {
    let id = id.split('.').next().unwrap_or(id);
    rules::english().get(id).is_some_and(|e| e.protected)
}

/// The English text of `id` as Fluent, without its id.
pub fn english_body(id: &str) -> Option<&'static str> {
    rules::english().get(id).map(|e| e.body.as_str())
}

/// The area of the window `id` belongs to: the name of its file.
pub fn area_of(id: &str) -> Option<&'static str> {
    let e = rules::english().get(id)?;
    Some(e.file.trim_end_matches(".ftl"))
}

impl Catalog {
    /// The catalogue of a person's own language: its texts, then the bundled language it is based
    /// on, then English (behaviour 23). Each keeps its own direction (behaviour 43).
    pub fn own(own: &Own) -> Catalog {
        Catalog::own_over(own, Catalog::new(&own.head.based_on))
    }

    /// [`Catalog::own`] over the catalogue `c` of the language it is based on, which takes as long
    /// to make as the check of the file and can be made meanwhile.
    pub fn own_over(own: &Own, mut c: Catalog) -> Catalog {
        if c.tag != own.head.based_on || c.own.is_some() {
            c = Catalog::new(&own.head.based_on);
        }
        let rtl = crate::direction_of(&own.head.tag) == crate::Direction::Rtl;
        let texts = format!("{}-{} = Ferris IDEA\n", own.shown(), rules::PRODUCT);
        let bundle = crate::bundle_from(&own.head.tag, [texts.as_str()].into_iter(), rtl, false);
        debug_assert!(shipped(&own.head.based_on));
        c.bundles.insert(0, bundle);
        c.own = Some(crate::OwnInUse {
            file: String::new(),
            name: own.head.name.clone(),
            based_on: own.head.based_on.clone(),
        });
        c.direction = crate::direction_of(&own.head.tag);
        c.tag.clone_from(&own.head.tag);
        c
    }
}

/// What makes the whole file unusable when one message has it.
enum Broken {
    Syntax,
    Character(char),
}

/// Checks the message `text` of `id` against its English one.
fn check(id: &str, text: &str) -> Result<Result<(), TextProblem>, Broken> {
    // A term is read as a message, which has the same form, so its characters are looked at too.
    let term = text.strip_prefix('-');
    let m = rules::message(term.unwrap_or(text)).ok_or(Broken::Syntax)?;
    let shapes = rules::Shapes::of(&m);
    if let Some(c) = shapes.character() {
        return Err(Broken::Character(c));
    }
    if term.is_some() {
        return Ok(Err(TextProblem::OwnTerm));
    }
    Ok(match rules::english().get(id) {
        Some(english) => shapes.against(english),
        None => Err(TextProblem::Unknown),
    })
}

fn is_stale(id: &str, english: &str) -> bool {
    fn plain(text: &str) -> Vec<&str> {
        let lines = text.lines().map(str::trim);
        lines.filter(|l| !l.is_empty()).collect()
    }
    english_body(id).is_some_and(|today| plain(today) != plain(english))
}

/// The id an entry begins with, of a term with its `-`.
fn id_of(text: &str) -> &str {
    let end = text.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')));
    &text[..end.unwrap_or(text.len())]
}

/// What stands after `id =`; the lines below it without the indentation they share.
fn body_of(text: &str) -> String {
    let body = text.split_once('=').map_or("", |(_, b)| b);
    let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
    let indent = |l: &str| l.len() - l.trim_start_matches(' ').len();
    let shared = rest
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(indent)
        .min()
        .unwrap_or(0);
    let mut out = first.trim().to_owned();
    for line in rest.lines() {
        out.push('\n');
        out.push_str(line.get(shared..).unwrap_or("").trim_end());
    }
    out
}

/// `id = body`, the lines below the first indented, so none of them begins a message.
fn entry(id: &str, body: &str) -> String {
    let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
    let mut out = format!("{id} = {first}").trim_end().to_owned();
    for line in rest.lines() {
        out.push('\n');
        if !line.trim().is_empty() {
            out.push_str("    ");
            out.push_str(line);
        }
    }
    out
}

/// Writes `text` as comment lines that begin with `mark`.
fn comment(out: &mut String, mark: &str, text: &str) {
    for line in text.lines() {
        out.push_str(mark);
        if !line.is_empty() {
            out.push(' ');
            out.push_str(line);
        }
        out.push('\n');
    }
}

/// The English text in the comment lines above a message, and the other lines.
fn split_comments(lines: &[&str]) -> (Option<String>, Vec<String>) {
    let mut english: Option<String> = None;
    let mut other = Vec::new();
    for line in lines {
        match line.strip_prefix("# en:") {
            Some(text) => {
                let all = english.get_or_insert_default();
                if !all.is_empty() {
                    all.push('\n');
                }
                all.push_str(text.strip_prefix(' ').unwrap_or(text));
            }
            None => other.push((*line).to_owned()),
        }
    }
    (english, other)
}

#[cfg(test)]
mod tests;
