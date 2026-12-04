# Translations

English is the canonical language of Ferris IDEA's documentation. A translation follows its English
source and may lag behind it; where the two differ, the English text applies. This page says how a
translation is made, marked and kept current.

## What is translated

`python3 -I scripts/check-translations.py list` lists every translation and its English source. A
README in another language sits beside `README.md` as `README.<language tag>.md`; a page of the
website sits under `docs/site/src/content/docs/<locale>/` at the path of its English page.

The documentation website (Astro Starlight, [ADR-0039](adr/0039-documentation-website.md)) shows a
page that has no translation in English, with Starlight's notice that it is not translated yet.

## Rules for a translation

1. **Mark the source.** One of the first ten lines names the English source and the Git blob id of
   the version you translated (`git hash-object <source>`), as an HTML comment in Markdown or a YAML
   comment in the front matter of an MDX page. The path is relative to the repository root. The
   examples below are indented so that this page is not taken for a translation:

       <!-- translation-of: README.md blob: <40 hex digits> -->

       ---
       # translation-of: docs/site/src/content/docs/faq.mdx blob: <40 hex digits>
       title: …
       ---

   The blob id comes from the file's content, so the check needs no history and gives the same
   answer in the public repository, whose history differs.
2. **Change no command, code, path, setting, tool name or API parameter.** Code blocks and program
   output stay as they are, in English. Status words (Works, Experimental, In progress, Planned,
   Not planned) stay in English; the translation explains them once.
3. **Same facts, no new claims.** A translation may leave out detail and link to the English text for
   it; it never adds a feature, a number or a promise the English source does not have. Licence text
   is not translated: a translation summarizes it, says the summary is not binding and links
   [LICENSE.md](../LICENSE.md).
4. **Links work from the translation's place.** Relative links, images and anchors are checked by
   `scripts/check-docs.sh` (Markdown) and `npm run check` (the website).
5. **Language switcher.** Every README language version links all the others at its top.

## When the English source changes

`scripts/check-docs.sh` runs `python3 -I scripts/check-translations.py check`. A translation whose
source changed since the recorded blob, or whose source is gone, is reported as a `WARNING` line;
the check still passes, so a change of an English document is never blocked by its translations.
A marker that does not parse is an error.

To update a translation:

1. `python3 -I scripts/check-translations.py list` lists every translation with its state
   (`current`, `stale`, `missing`, `error`), the command that shows what changed in the source, and
   the blob id to record.
2. Translate the changed parts, then set the marker to the new blob id. Updating only the marker
   without the text hides the change; do not.
3. `python3 -I scripts/check-translations.py check --strict` passes when every translation is
   current.

A pull request that changes an English source does not have to update its translations. Whoever
maintains a language updates it later, with the listing as the to-do list.

## Adding a language

1. README: add `README.<language tag>.md` with the marker, add it to the switcher of every README
   version, and to the list of top-level files of the public export (a new top-level file is placed
   on purpose).
2. Website: add the locale to `locales` in `docs/site/astro.config.mjs`, the interface strings to
   `docs/site/src/content/i18n/<language tag>.json`, and the pages under
   `docs/site/src/content/docs/<locale>/`, each with the marker. Translate the labels of the sidebar
   groups in `docs/site/src/sidebar.mjs`.
