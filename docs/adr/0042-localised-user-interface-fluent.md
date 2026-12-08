# ADR-0042: Message format and library for the localised user interface

- **Status:** accepted · **Version:** 1 · **Date:** 2026-12-06 · the Project Owner asked for a
  localised user interface with German, Bulgarian and Simplified Chinese first on 2026-12-04, then
  Italian, Spanish, Russian, French, Turkish and Arabic; decided under the wave 2 authority
- **Related:** [SPEC-0369](../specifications/SPEC-0369-localised-user-interface.md),
  [ADR-0003](0003-ui-toolkit.md) (GPUI), [ADR-0007](0007-no-restrictions.md) (no telemetry),
  [ADR-0009](0009-look-and-feel.md), [ADR-0035](0035-tool-registry-and-number-reservations.md)
  (shared lists), `deny.toml`

## Context

Every text of the desktop window is an English string literal in the view code. A translation
needs the strings out of the code, a format translators can edit without Rust, placeholders and
plural rules per language (Bulgarian and German have two plural forms, Russian three, Arabic six,
Chinese one), a fallback when a translation is missing, and a check that a translation does not
break the window. Contributors from outside should be able to add a language in a pull request
without touching code. GPUI has no localisation of its own.

## Options

| Option | Format | Plurals and selectors | Runtime switch | Dependencies (new crates) | Licence |
|---|---|---|---|---|---|
| **fluent-bundle 0.16** (Project Fluent, Mozilla) | `.ftl`: one message per id, placeables, selectors, attributes, comments | CLDR plural rules for every language through `intl_pluralrules`; selectors on any variable | yes: bundles are data, built at run time | 8 small crates: fluent-bundle, fluent-syntax, fluent-langneg, intl-memoizer, intl_pluralrules, type-map, unic-langid, unic-langid-impl (tinystr, smallvec, self_cell, rustc-hash, memchr, thiserror already in the tree) | Apache-2.0 OR MIT |
| rust-i18n 4 | YAML/JSON/TOML per locale, `t!` macro | no CLDR plural rules; plural keys by convention | yes | proc macros and a YAML parser that read the files at compile time | MIT |
| gettext (`gettext` crate, `.po`/`.mo`) | `.po` | per-file plural formula, written by the translator | yes | small, but the pure-Rust crate's last release is 0.4.0 of 2019; `gettext-rs` links the C library | MIT / LGPL (C library) |
| ICU4X (`icu` crates) | no message formatter of its own; plural rules and locale data | full CLDR | yes | a large data set and many crates for what the message format still has to add | Unicode-3.0 |
| Own table (key → string with `{name}`) | TOML | none, or hand-written rules per language | yes | none | — |

## Decision

1. **Fluent** through `fluent-bundle` (concurrent bundles, so the catalogue is shared by every
   thread), `fluent-syntax` for the checks that read the files' syntax, and `unic-langid` for
   language tags; the system's preferred languages come from `sys-locale`, already in the tree
   through GPUI. The system's languages are matched by the rules of SPEC-0369 behaviour 9
   (simplified against traditional Chinese included), a few lines of our own with tests of
   their own; `fluent-langneg`, which `fluent-bundle` brings along, is not used directly. All licences
   are on the allow list of `deny.toml`; none needs an exception.
2. **Why Fluent:** plural rules and selectors are the translator's, not the code's (a sentence
   with a count is one message in every language, Arabic's six forms included); attributes keep a
   label and its tooltip together; a missing message falls back per message, not per file; the
   format is plain text with comments, so a pull request diff shows exactly what a translator
   changed; the parser is pure Rust and reports syntax errors as values. rust-i18n has no CLDR
   plural rules, gettext puts a C-like formula in every file and its pure-Rust crate has not been
   released since 2019, ICU4X has plural rules but no message format, and an own table would
   re-implement plural rules for nine languages.
3. **One crate, `ferris-idea-i18n`,** free of GPUI, owns the catalogue: it embeds every message
   file at build time (no file is read at run time, so a damaged or planted file in the user's
   folders cannot change a label), resolves the language, formats messages and offers the
   pseudo-locale. Views call one function or macro with a message id.
4. **Message files** live in `crates/i18n/locales/<language tag>/<area>.ftl`, one file per area of
   the window, so parallel pull requests rarely touch the same file (ADR-0035). English (`en`) is
   the source; its files are written together with the code that uses them.
5. **Security:** messages are data, never markup or code; a placeable can only insert a value the
   code passes. Arguments are inserted as plain text. Unicode isolation marks keep a right-to-left
   label from reordering an embedded path or name in right-to-left languages.

## Consequences

- One pull request adds the new crate with its dependencies (`Cargo.lock`, AGENTS.md rule 14)
  before any view uses it.
- Translators edit `.ftl` files only; `scripts/check-locales.py` (run by `scripts/check-docs.sh`
  in every check) and the crate's tests find unknown ids, stale ids, broken placeholders and
  syntax errors.
- The strings of the window move to message ids area by area; until an area has moved, it shows
  English in every language. Tests and the UI driver keep finding elements by id; tests that read
  labels run in English, which is the language of every process that does not choose one.
- Should Fluent's crates stop being maintained, the message files stay valid input for any other
  Fluent implementation, and the crate's API hides the library from the views.
