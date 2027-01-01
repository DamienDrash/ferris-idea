//! A language of the person's own in the window (`SPEC-0369` behaviours 30, 36 to 38): read before
//! the first window for at most [`AT_START`], switched to when it is ready, and left again. It is
//! read only from `languages/` of the settings folder and only as the person confirmed it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ferris_idea_core::own_languages::{Problem, Store, of_setting};
use ferris_idea_i18n::own::{Head, Own, Refused};
use ferris_idea_i18n::{self as i18n, Catalog, Protected, protected};
use gpui::{App, Global};

use super::reasons;
use crate::appearance::{ide_settings, ide_settings_file};

/// How long the first window waits for an own language (behaviour 38).
pub const AT_START: Duration = Duration::from_millis(200);

/// `--bundled-language`: no file of `languages/` is read in this process (behaviour 37).
static BUNDLED_ONLY: AtomicBool = AtomicBool::new(false);

/// Keeps this process to the bundled languages, whatever the setting names.
pub fn only_bundled() {
    BUNDLED_ONLY.store(true, Ordering::Release);
}

/// Whether the process was started with `--bundled-language`.
pub fn is_only_bundled() -> bool {
    BUNDLED_ONLY.load(Ordering::Acquire)
}

/// What stands in for [`i18n::ENV`] where a test sets it: the test programs all run with it.
pub struct Override(pub Option<String>);

impl Global for Override {}

/// The language the environment asks for, for this process.
pub(super) fn from_environment(cx: &App) -> Option<String> {
    let value = match cx.try_global::<Override>() {
        Some(set) => set.0.clone(),
        None => std::env::var(i18n::ENV).ok(),
    };
    value.filter(|v| !v.trim().is_empty())
}

/// The folder of the own languages, beside the settings file in use.
pub fn store(cx: &App) -> Option<Store> {
    ide_settings_file(cx)?.parent().map(Store::in_settings)
}

/// The own language the setting names, where this process may use one.
pub(super) fn wanted(cx: &App) -> Option<(Store, String)> {
    if is_only_bundled() || from_environment(cx).is_some() {
        return None;
    }
    let file = of_setting(&ide_settings(cx).appearance.language)?.to_owned();
    Some((store(cx)?, file))
}

/// Why an own language is not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The file may not be read, or is not what the person confirmed.
    Store(Problem),
    /// The file is refused as a whole.
    File(Refused),
}

impl Why {
    /// The reason in the bundled language.
    pub fn words(&self) -> Protected {
        match self {
            Why::Store(p) => reasons::stored(p),
            Why::File(r) => reasons::refused(r),
        }
    }
}

/// What is known about a file that is not used.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unused {
    name: String,
    /// The bundled language that stands in; none when the file did not say it.
    base: Option<String>,
    why: Why,
}

enum Step {
    /// The bundled language to show until the rest is checked.
    Base(String),
    Done(Result<Box<Catalog>, Unused>),
}

/// Reads and checks `file`, and says each step to `say`. Opens no window, so it runs anywhere.
fn read(store: &Store, file: &str, say: impl Fn(Step)) {
    let unused = |head: Option<Head>, why| Unused {
        name: head.as_ref().map_or(file, |h| &h.name).to_owned(),
        base: head.map(|h| h.based_on),
        why,
    };
    let done = match store.read(file) {
        Err(problem) => {
            // The head only chooses one of the bundled languages, no text is taken from it.
            let head = (problem == Problem::Changed)
                .then(|| store.unconfirmed(file).ok())
                .flatten();
            let head = head.and_then(|bytes| Head::of(&bytes));
            Err(unused(head, Why::Store(problem)))
        }
        Ok(bytes) => {
            let head = Head::of(&bytes);
            if let Some(head) = &head {
                say(Step::Base(head.based_on.clone()));
            }
            // The bundled language behind it takes as long as the check, so both run at once.
            let (own, base) = std::thread::scope(|threads| {
                let base = head.as_ref().map(|h| h.based_on.clone());
                let base = threads.spawn(move || base.map(|tag| Catalog::new(&tag)));
                (Own::read(&bytes), base.join().ok().flatten())
            });
            match (own, base) {
                (Ok(own), Some(base)) => Ok(Box::new(Catalog::own_over(&own, base))),
                (Ok(own), None) => Ok(Box::new(Catalog::own(&own))),
                (Err(refused), _) => Err(unused(head, Why::File(refused))),
            }
        }
    };
    say(Step::Done(done));
}

/// [`read`] on a thread of its own.
fn reading(store: Store, file: String) -> Receiver<Step> {
    let (to, from) = channel();
    let _ = std::thread::Builder::new()
        // not-shown: name of a thread
        .name("own-language".into())
        .spawn(move || {
            read(&store, &file, |step| {
                let _ = to.send(step);
            });
        });
    from
}

/// Uses the own language the setting names, if it names one: before the first window for at most
/// `time`, else as soon as it is ready. Until then, and instead of a file that is not used, the
/// bundled language behind it shows.
pub(super) fn start(time: Duration, cx: &mut App) {
    let Some((store, file)) = wanted(cx) else {
        return;
    };
    let from = reading(store, file.clone());
    let until = Instant::now() + time;
    while let Ok(step) = from.recv_timeout(until.saturating_duration_since(Instant::now())) {
        match step {
            Step::Base(tag) => {
                i18n::set_language(&tag);
            }
            Step::Done(done) => return put(&file, done, cx),
        }
    }
    finish(from, file, cx);
}

/// Switches to the own language the setting names now, when it is read. The window keeps the
/// language it has until then.
pub(super) fn follow(store: Store, file: String, cx: &mut App) {
    finish(reading(store, file.clone()), file, cx);
}

fn finish(from: Receiver<Step>, file: String, cx: &mut App) {
    let done = cx.background_executor().spawn(async move {
        from.into_iter().find_map(|step| match step {
            Step::Done(done) => Some(done),
            Step::Base(_) => None,
        })
    });
    cx.spawn(async move |cx| {
        if let Some(done) = done.await {
            cx.update(|cx| {
                // Another language was chosen meanwhile.
                if wanted(cx).is_some_and(|(_, now)| now == file) {
                    put(&file, done, cx);
                }
            });
        }
    })
    .detach();
}

fn put(file: &str, done: Result<Box<Catalog>, Unused>, cx: &mut App) {
    match done {
        Ok(catalog) => i18n::set_own(file, *catalog),
        Err(unused) => {
            let base = unused
                .base
                .unwrap_or_else(|| i18n::resolve(i18n::SYSTEM, None, &i18n::system_languages()));
            i18n::set_language(&base);
            let text = protected!(
                "own-lang-not-used",
                name = &unused.name,
                why = &unused.why.words()
            );
            crate::settings_outside::note_in_a_window(text.to_string(), cx);
        }
    }
    super::changed(cx);
}

/// The way back (behaviour 37): the bundled language the own one is based on, saved as the
/// person's choice. The own language stays where it is, and the answer says where it is chosen
/// again. Nothing happens while a bundled language is in use.
pub fn leave(cx: &mut App) {
    let Some(own) = i18n::own_in_use() else {
        return;
    };
    i18n::set_language(&own.based_on);
    super::changed(cx);
    let mut settings = ide_settings(cx);
    settings.appearance.language.clone_from(&own.based_on);
    let base = super::name_of(&own.based_on);
    let text = match crate::appearance::set_ide_settings(settings, cx) {
        Ok(()) => protected!("own-lang-left", base = base, name = &own.name),
        Err(e) => protected!("own-lang-left-unsaved", base = base, why = e.to_string()),
    };
    crate::settings_outside::note_in_a_window(text.to_string(), cx);
}

/// What an own language called `name` is shown as everywhere (behaviour 36).
pub fn marked(name: &str) -> Protected {
    protected!("own-lang-mark", name = name)
}

/// The name of the own language in `file` as far as it is known without reading the folder.
pub(super) fn shown(file: &str) -> String {
    let name = i18n::own_in_use().filter(|o| o.file == file);
    marked(name.as_ref().map_or(file, |o| &o.name)).into()
}
