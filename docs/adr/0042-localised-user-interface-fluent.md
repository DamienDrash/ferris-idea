# ADR-0042: Message format and library for the localised user interface

- **Status:** accepted · **Version:** 2 · **Date:** 2026-12-26 (v2: amendment on own languages, at
  the end; it changes decision 3) · 2026-12-06 (v1) · the Project Owner asked for a
  localised user interface with German, Bulgarian and Simplified Chinese first on 2026-12-04, then
  Italian, Spanish, Russian, French, Turkish and Arabic; decided under the wave 2 authority
- **Related:** [SPEC-0369](../specifications/SPEC-0369-localised-user-interface.md),
  [ADR-0003](0003-ui-toolkit.md) (GPUI), [ADR-0007](0007-no-restrictions.md) (no telemetry),
  [ADR-0009](0009-look-and-feel.md), [ADR-0035](0035-tool-registry-and-number-reservations.md)
  (shared lists), [ADR-0021](0021-ferris-idea-file-formats.md) (file formats),
  [ADR-0031](0031-project-files-never-grant-agents.md) (project files never grant), `deny.toml`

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

## Amendment 2026-12-26: own languages are read from the person's settings folder

**Why.** Decision 3 reads no message file at run time, so that a damaged or planted file cannot change
a label. On 2026-12-26 the Project Owner asked that a person can import languages of their own and
change existing ones. That needs a file read at run time. The danger behind decision 3 stays real: a
label that lies ("Cancel" on the button that allows) turns the person against themselves. So the
decision is opened for one place and one kind of text, not dropped.

**What changes**

1. The bundled languages stay embedded and are never read from disk. In addition the program reads
   the person's own languages: `languages/*.ftl` in the settings folder, owner-only, bounded and
   checked at every reading (SPEC-0369 behaviours 25 and 32).
2. **Only the person in the window** puts a file there: never a project, a workspace, a plugin, a
   host, an exchange file or an agent through MCP or the UI driver. A file that changed without the
   window is not used until the person confirms it.
3. **Texts about security stay embedded:** a message in a file marked as protected is never taken from
   an own language. The type of the text, a check script and a window test with a hostile language
   keep the list complete.
4. **A fixed way back:** a shortcut that cannot be rebound, a menu entry and a start option.
5. **File form:** Fluent as it is, one file per own language, its head in comments. ADR-0021 asks for
   TOML with an envelope for files people share; it leaves formats owned by other tools as they are,
   and Fluent is one: translation tools read `.ftl`, and TOML around Fluent texts would mean two
   syntaxes with two sets of escapes in every line. An extension of its own would also bring the
   general import of exchange files, which opens by double click and through MCP. That is what rule 2
   forbids.
6. The checks (`problems`, exact placeables) move from tests into the crate's code, because they now
   judge files nobody reviewed. The parser is recursive, so nesting is counted before it runs.

**Considered and rejected**

| Option | Why not |
|---|---|
| Keep decision 3; own languages only through a pull request | does not give what was ordered |
| Watch the file and reload it when it changes | any program that can write the file changes the window's words unseen |
| A folder per language as in the repository | several files to move, check and confirm for one thing |
| All texts may be changed, with a warning at import | the warning is read once, the trust question months later |
| Signed languages from a catalogue | no publisher, no review and no need yet |
| A right that lets agents change texts | the person judges agents by these texts |

**Consequences.** A person cannot reword a security question; the program says so where it happens. A
program that runs with the person's rights can still write both the file and its recorded digest; the
limits, the protected texts and the way back hold against it, the confirmation does not. Every new
question about security needs its messages in a protected file.
