//! The localised user interface (SPEC-0369, ADR-0042): the message catalogue of the window, the
//! language choice, the fallback to English and the pseudo-locale.
//!
//! Views ask for a message by id ([`t!`], [`message`], [`message_with`]); the catalogue answers
//! in the current language and falls back to English per message. Every process speaks English
//! until it chooses a language ([`apply`] or [`set_language`]), so tests and tools that read
//! labels never depend on the machine's language. The message files are embedded at build time
//! from `crates/i18n/locales/<language tag>/<area>.ftl`.

use std::{
    borrow::Cow,
    collections::BTreeSet,
    sync::{Arc, OnceLock, RwLock},
};

use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use unic_langid::LanguageIdentifier;

mod protected;
mod pseudo;
pub mod syntax;

pub use protected::{MARK, Protected};

include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// The source language: every message exists in it, every other language falls back to it.
pub const SOURCE: &str = "en";

/// The pseudo-locale for testing (behaviour 14): English with accented letters, about a third
/// longer and in brackets, so cut-off labels and strings that bypass the catalogue show.
pub const PSEUDO: &str = "en-XA";

/// The setting value that follows the system's languages (behaviour 8).
pub const SYSTEM: &str = "system";

/// The environment variable that overrides the setting for one process (behaviour 10).
pub const ENV: &str = "FERRIS_IDEA_LANG";

/// Whether the window mirrors its layout for right-to-left languages (behaviour 17). Until it
/// does, right-to-left languages are not offered in the settings; [`ENV`] still selects them for
/// testing.
pub const RTL_LAYOUT: bool = false;

/// The message that names a language in its own words (behaviour 6).
const NAME_ID: &str = "language-name";

/// Writing direction of a language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Left to right.
    Ltr,
    /// Right to left (Arabic, Hebrew, Persian, Urdu …).
    Rtl,
}

/// The direction of `tag` by its language subtag (behaviour 16).
pub fn direction_of(tag: &str) -> Direction {
    let lang = tag
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match lang.as_str() {
        "ar" | "he" | "fa" | "ur" | "ps" | "yi" | "ckb" | "dv" | "sd" | "ug" => Direction::Rtl,
        _ => Direction::Ltr,
    }
}

/// A language the build ships, with how much of it is translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// Language tag, as the folder under `locales/` names it (`de`, `zh-CN`).
    pub tag: String,
    /// The language's own name for itself (`Deutsch`, `中文（简体）`).
    pub name: String,
    /// Writing direction.
    pub direction: Direction,
    /// English messages this language translates.
    pub translated: usize,
    /// Messages of English.
    pub total: usize,
    /// Its files say `### needs native review`: drafted, not yet read by a native speaker.
    pub needs_review: bool,
}

/// A value for a message's placeable (`{ $name }`).
#[derive(Clone, Debug)]
pub enum Arg<'a> {
    /// Text, inserted as it is.
    Text(Cow<'a, str>),
    /// A number; it also chooses the plural form.
    Number(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(v: &'a str) -> Self {
        Arg::Text(Cow::Borrowed(v))
    }
}
impl<'a> From<&'a String> for Arg<'a> {
    fn from(v: &'a String) -> Self {
        Arg::Text(Cow::Borrowed(v))
    }
}
impl From<String> for Arg<'_> {
    fn from(v: String) -> Self {
        Arg::Text(Cow::Owned(v))
    }
}
impl<'a> From<&'a Protected> for Arg<'a> {
    fn from(v: &'a Protected) -> Self {
        Arg::Text(Cow::Borrowed(v.as_str()))
    }
}
impl<'a> From<Cow<'a, str>> for Arg<'a> {
    fn from(v: Cow<'a, str>) -> Self {
        Arg::Text(v)
    }
}
macro_rules! number_arg {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg<'_> {
            #[allow(clippy::cast_precision_loss, clippy::cast_lossless)]
            fn from(v: $t) -> Self {
                Arg::Number(v as f64)
            }
        }
    )*};
}
number_arg!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64);

/// A message by id in the current language: `t!("welcome-open")`, or with arguments
/// `t!("welcome-removed", name = project)`. An id `message.attribute` reads an attribute.
#[macro_export]
macro_rules! t {
    ($id:expr $(,)?) => {
        $crate::message($id)
    };
    ($id:expr, $($key:ident = $value:expr),+ $(,)?) => {
        $crate::message_with($id, &[$((stringify!($key), $crate::Arg::from($value))),+])
    };
}

type Bundle = FluentBundle<FluentResource>;

/// The messages of one language with English behind it.
pub struct Catalog {
    tag: String,
    direction: Direction,
    pseudo: bool,
    /// The chosen language first, English last (just English for English).
    bundles: Vec<Bundle>,
}

impl Catalog {
    /// The catalogue of `tag`: a shipped language or [`PSEUDO`]; anything else gives English.
    pub fn new(tag: &str) -> Catalog {
        let pseudo = tag == PSEUDO;
        let tag = if pseudo || shipped(tag) { tag } else { SOURCE };
        let mut bundles = Vec::new();
        if tag != SOURCE && !pseudo {
            bundles.push(bundle(tag, direction_of(tag) == Direction::Rtl, false));
        }
        bundles.push(bundle(SOURCE, false, pseudo));
        Catalog {
            tag: tag.to_owned(),
            direction: direction_of(tag),
            pseudo,
            bundles,
        }
    }

    /// A catalogue of `tag` from the given sources instead of the shipped files, English
    /// `english` behind it (for tests of formatting, plurals and fallback).
    #[cfg(test)]
    fn from_sources(tag: &str, own: &[&str], english: &[&str]) -> Catalog {
        let rtl = direction_of(tag) == Direction::Rtl;
        Catalog {
            tag: tag.to_owned(),
            direction: direction_of(tag),
            pseudo: false,
            bundles: vec![
                bundle_from(tag, own.iter().copied(), rtl, false),
                bundle_from(SOURCE, english.iter().copied(), false, false),
            ],
        }
    }

    /// The language tag this catalogue speaks.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Its writing direction.
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Message `id` (or `id.attribute`) with `args`: from the first bundle that has it; the id
    /// itself when no bundle has it, so a missing message is visible, never empty.
    pub fn format(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        let (msg_id, attr) = match id.split_once('.') {
            Some((m, a)) => (m, Some(a)),
            None => (id, None),
        };
        let fluent_args = (!args.is_empty()).then(|| {
            let mut a = FluentArgs::new();
            for (k, v) in args {
                match v {
                    Arg::Text(s) => a.set(*k, FluentValue::from(s.as_ref())),
                    Arg::Number(n) => a.set(*k, FluentValue::from(*n)),
                }
            }
            a
        });
        for b in &self.bundles {
            let Some(msg) = b.get_message(msg_id) else {
                continue;
            };
            let pattern = match attr {
                Some(a) => msg.get_attribute(a).map(|a| a.value()),
                None => msg.value(),
            };
            let Some(pattern) = pattern else {
                continue;
            };
            let mut errors = Vec::new();
            let text = b.format_pattern(pattern, fluent_args.as_ref(), &mut errors);
            return if self.pseudo {
                format!("⟦{text}⟧")
            } else {
                text.into_owned()
            };
        }
        id.to_owned()
    }
}

fn shipped(tag: &str) -> bool {
    FILES.iter().any(|(t, _, _)| *t == tag)
}

/// The sources of `tag`'s files.
fn sources(tag: &str) -> impl Iterator<Item = &'static str> + '_ {
    FILES
        .iter()
        .filter(move |(t, _, _)| *t == tag)
        .map(|(_, _, src)| *src)
}

fn bundle(tag: &str, isolating: bool, pseudo: bool) -> Bundle {
    bundle_from(tag, sources(tag), isolating, pseudo)
}

/// A bundle of `srcs`; a file with syntax errors keeps the messages that parsed (the crate's
/// tests and `scripts/check-locales.py` make sure none has errors).
fn bundle_from<'s>(
    tag: &str,
    srcs: impl Iterator<Item = &'s str>,
    isolating: bool,
    pseudo: bool,
) -> Bundle {
    let lang: LanguageIdentifier = tag.parse().unwrap_or_default();
    let mut b = FluentBundle::new_concurrent(vec![lang]);
    // Isolation marks keep an embedded name or path in order inside right-to-left text; in
    // left-to-right languages they only add invisible characters (behaviour 16).
    b.set_use_isolating(isolating);
    if pseudo {
        b.set_transform(Some(pseudo::transform));
    }
    for src in srcs {
        let r = FluentResource::try_new(src.to_owned()).unwrap_or_else(|(r, _)| r);
        // A duplicate id keeps the first message; the tests reject duplicates.
        let _ = b.add_resource(r);
    }
    b
}

static CURRENT: RwLock<Option<Arc<Catalog>>> = RwLock::new(None);

fn english() -> Arc<Catalog> {
    static EN: OnceLock<Arc<Catalog>> = OnceLock::new();
    EN.get_or_init(|| Arc::new(Catalog::new(SOURCE))).clone()
}

thread_local! {
    static ENGLISH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What `make` gives while this thread reads English messages: for the texts agents and scripts
/// read, made by the same code as the ones the window shows.
pub fn in_english<T>(make: impl FnOnce() -> T) -> T {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            ENGLISH.set(self.0);
        }
    }
    let _back = Back(ENGLISH.replace(true));
    make()
}

/// The catalogue in use: English until a language is chosen.
pub fn current() -> Arc<Catalog> {
    if ENGLISH.get() {
        return english();
    }
    CURRENT
        .read()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_else(english)
}

/// The tag of the language in use.
pub fn current_language() -> String {
    current().tag().to_owned()
}

/// The writing direction of the language in use.
pub fn direction() -> Direction {
    current().direction()
}

/// Message `id` in the language in use.
pub fn message(id: &str) -> String {
    current().format(id, &[])
}

/// Message `id` with `args` in the language in use.
pub fn message_with(id: &str, args: &[(&str, Arg<'_>)]) -> String {
    current().format(id, args)
}

/// Makes `tag` the language of this process (a shipped language or [`PSEUDO`]; anything else
/// gives English) and returns the tag in use. Views read messages when they draw, so the
/// window shows the new language at its next frame.
pub fn set_language(tag: &str) -> String {
    let catalog = if tag == SOURCE {
        english()
    } else {
        Arc::new(Catalog::new(tag))
    };
    let used = catalog.tag().to_owned();
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(catalog);
    }
    used
}

/// Resolves the setting `choice` (behaviours 8–10) with the override `env` and the system's
/// preferred languages `system`, most preferred first. Pure, for tests; [`apply`] passes the
/// real values.
pub fn resolve(choice: &str, env: Option<&str>, system: &[String]) -> String {
    let wanted = env
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .unwrap_or(choice.trim());
    if wanted == PSEUDO {
        return PSEUDO.to_owned();
    }
    if !wanted.is_empty()
        && wanted != SYSTEM
        && let Some(tag) = shipped_tag(wanted)
    {
        return tag;
    }
    let tags: Vec<&str> = shipped_tags();
    match_system(system, &tags).unwrap_or_else(|| SOURCE.to_owned())
}

/// Chooses the language from the setting `choice`, [`ENV`] and the system, makes it current
/// and returns its tag.
pub fn apply(choice: &str) -> String {
    let env = std::env::var(ENV).ok();
    set_language(&resolve(choice, env.as_deref(), &system_languages()))
}

/// The system's preferred languages, most preferred first.
pub fn system_languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}

fn shipped_tags() -> Vec<&'static str> {
    let set: BTreeSet<&str> = FILES.iter().map(|(t, _, _)| *t).collect();
    set.into_iter().collect()
}

/// The shipped tag equal to `tag`, compared without case and with `_` read as `-`.
fn shipped_tag(tag: &str) -> Option<String> {
    let norm = tag.replace('_', "-");
    shipped_tags()
        .into_iter()
        .find(|t| t.eq_ignore_ascii_case(&norm))
        .map(str::to_owned)
}

/// The first of the system's languages that `available` serves (behaviour 9): the same tag;
/// else the tag of its language alone (`de-AT` → `de`); Chinese in simplified script
/// (`zh`, `zh-Hans…`, `zh-CN`, `zh-SG`) → `zh-CN`, traditional script (`zh-Hant…`, `zh-TW`,
/// `zh-HK`, `zh-MO`) only by its own tag. POSIX forms (`de_DE.UTF-8`) count as tags.
pub fn match_system(system: &[String], available: &[&str]) -> Option<String> {
    for raw in system {
        let s = raw.split(['.', '@']).next().unwrap_or("").replace('_', "-");
        if s.is_empty() || s.eq_ignore_ascii_case("C") || s.eq_ignore_ascii_case("POSIX") {
            continue;
        }
        if let Some(t) = available.iter().find(|t| t.eq_ignore_ascii_case(&s)) {
            return Some((*t).to_owned());
        }
        let parts: Vec<String> = s.split('-').map(str::to_ascii_lowercase).collect();
        let lang = parts[0].as_str();
        if lang == "zh" {
            let traditional = parts[1..]
                .iter()
                .any(|p| matches!(p.as_str(), "hant" | "tw" | "hk" | "mo"));
            if !traditional
                && let Some(t) = available.iter().find(|t| t.eq_ignore_ascii_case("zh-CN"))
            {
                return Some((*t).to_owned());
            }
            continue;
        }
        if let Some(t) = available.iter().find(|t| t.eq_ignore_ascii_case(lang)) {
            return Some((*t).to_owned());
        }
    }
    None
}

/// The languages this build ships, English first, then by tag. Right-to-left languages only
/// once [`RTL_LAYOUT`] holds (behaviour 17). The files are embedded, so the list is read once.
pub fn languages() -> Vec<Language> {
    static LANGUAGES: OnceLock<Vec<Language>> = OnceLock::new();
    LANGUAGES.get_or_init(read_languages).clone()
}

fn read_languages() -> Vec<Language> {
    let source_ids = syntax::message_ids(SOURCE);
    let total = source_ids.len();
    let mut out: Vec<Language> = shipped_tags()
        .into_iter()
        .filter(|t| RTL_LAYOUT || direction_of(t) == Direction::Ltr)
        .map(|tag| {
            let ids = syntax::message_ids(tag);
            let only = Catalog {
                tag: tag.to_owned(),
                direction: direction_of(tag),
                pseudo: false,
                bundles: vec![bundle(tag, false, false)],
            };
            Language {
                tag: tag.to_owned(),
                name: only.format(NAME_ID, &[]),
                direction: direction_of(tag),
                translated: ids.intersection(&source_ids).count(),
                total,
                needs_review: FILES
                    .iter()
                    .filter(|(t, _, _)| *t == tag)
                    .any(|(_, _, src)| syntax::needs_review(src)),
            }
        })
        .collect();
    out.sort_by_key(|l| (l.tag != SOURCE, l.tag.clone()));
    out
}

#[cfg(test)]
mod tests;
