# Translations of the Ferris IDEA window

Every text of the desktop window comes from the files in this folder
([SPEC-0369](../../../docs/specifications/SPEC-0369-localised-user-interface.md),
[ADR-0042](../../../docs/adr/0042-localised-user-interface-fluent.md)).

- One folder per language, named by its language tag: `en`, `de`, `bg`, `zh-CN`.
- One file per area of the window: `meta.ftl`, `welcome.ftl`, `settings.ftl`, …
- The format is [Fluent](https://projectfluent.org/fluent/guide/): `id = Text`, values the
  program passes as `{ $name }`, plural forms with a selector on a number.
- English (`en`) is the source. A message missing in another language is shown in English.

## Improve a language

Edit its `.ftl` files and open a pull request. Keep each message a whole sentence, keep every
`{ $variable }` of the English message (you may move it), and do not translate `{ -product }`,
key names, file names or code.

## Add a language

1. Run `scripts/new-locale.sh <tag> --label "<its name in itself>"`, for example
   `scripts/new-locale.sh pt-BR --label "Português (Brasil)"`. It creates the folder with
   `meta.ftl` and every English message as a comment, and the files for the documentation
   ([Translations](../../../docs/TRANSLATIONS.md)).
2. Translate the messages you want; anything left out is shown in English.
3. A translation drafted by a machine or by someone who is not a native speaker keeps the line
   `### needs native review` at the top of its files until a native speaker has read it.

## Try it

Start the program with `FERRIS_IDEA_LANG=<tag>` (for example `FERRIS_IDEA_LANG=bg`) to see a
language without changing your settings, or choose it in Settings › Appearance › Language.
`FERRIS_IDEA_LANG=en-XA` shows the pseudo-locale: accented, longer English in `⟦ ⟧`, which shows
labels that are cut off and texts that do not come from these files yet.

## Check it

`cargo test -p ferris-idea-i18n` finds syntax errors, ids defined twice, ids English no longer
has and placeholders English does not pass.

`scripts/fixed-texts.py` counts the texts of the window that are still fixed English in the code. The
number per file stands in `scripts/fixed-texts.txt` and only falls: a new text is a message here. After
moving texts, `scripts/fixed-texts.py lower` writes the new numbers.

A file whose English head has the line `### protected: bundled texts only` holds the texts of questions
about security. Take special care with them: when a sentence is not certain, leave it out, and the
English one is shown.
