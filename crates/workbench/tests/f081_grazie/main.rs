//! F-081 window tests that depend on the spelling and grammar state of `ferris_idea_languages::grazie`,
//! which is global to the process: the chosen dictionary and the grammar scope. Any window test
//! that saves IDE settings resets both, so in the shared `it` binary a parallel test could turn a
//! language back on while one of these waited for its marks to go (#1162, #1169, #1181). Here they
//! run in their own process and one after another.

mod f081_grammar_gaps;
mod f081_properties_grammar;
mod f081_spelling_variants;

/// Held for the whole of each test in this binary, so no two of them change the global state at
/// once. A test that panicked leaves the lock poisoned; the next one takes it anyway. The tests are
/// macOS window tests, so the lock is too.
#[cfg(target_os = "macos")]
pub(crate) fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}
