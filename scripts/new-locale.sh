#!/bin/sh
# Creates the files of a new language, still in English, for a translator to translate: the window's
# messages (SPEC-0369 behaviour 20, crates/i18n/locales/<tag>/, by scripts/new-ui-locale.py) and the
# documentation (docs/TRANSLATIONS.md, docs/site/src/content/docs/translate.mdx):
#
#   scripts/new-locale.sh <language tag> [--label <its name in itself>] [--rtl]
#   scripts/new-locale.sh pt-BR --label "Português (Brasil)"
#   scripts/new-locale.sh fa --label "فارسی" --rtl
#
# The window: crates/i18n/locales/<tag>/ with meta.ftl and every English message as a comment to
# translate (kept as it is when the folder exists). The documentation: README.<tag>.md,
# docs/site/src/locales/<locale>.json and the key pages of the website under
# docs/site/src/content/docs/<locale>/, each marked with its English source; the language switcher of
# every README names the new language. The documentation part refuses a language that exists
# already.
set -eu
cd "$(dirname "$0")/.."
[ $# -ge 1 ] || { sed -n '6,8p' "$0" | sed 's/^# *//' >&2; exit 2; }
label=""
prev=""
for a in "$@"; do
  [ "$prev" = --label ] && label="$a"
  prev="$a"
done
python3 -I scripts/new-ui-locale.py "$1" "$label"
exec python3 -I scripts/check-translations.py new "$@"
