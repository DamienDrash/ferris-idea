#!/usr/bin/env python3
"""The window's part of scripts/new-locale.sh (SPEC-0369 behaviour 20).

  scripts/new-ui-locale.py <tag> [<its name in itself>]

Creates crates/i18n/locales/<tag>/ with meta.ftl and one file per English area in which every
English message is a comment to translate: remove the `# ` in front of a message and translate its
text. Messages left as comments are shown in English. The files start marked
`### needs native review`. A language that has its folder already is kept as it is.
"""
import os
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import pathlib, re, sys
tag = sys.argv[1]
label = sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] else tag
if not re.fullmatch(r'[a-z]{2,3}(-[A-Za-z0-9]{2,8})*', tag):
    sys.exit(f'error: {tag!r} is not a language tag such as it, es or pt-BR')
base = pathlib.Path('crates/i18n/locales')
en, new = base / 'en', base / tag
if new.exists():
    print(f'{new}: exists already, kept (edit its files to improve the translation)')
    sys.exit(0)
new.mkdir(parents=True)
head = f'### Ferris IDEA, {tag} (SPEC-0369).\n### needs native review\n\n'
(new / 'meta.ftl').write_text(
    head + f'language-name = {label}\n\n-product = Ferris IDEA\n', encoding='utf-8')
for f in sorted(en.glob('*.ftl')):
    if f.name == 'meta.ftl':
        continue
    out = [head.rstrip('\n'), '', '# Remove the "# " in front of a message to translate it.']
    for line in f.read_text(encoding='utf-8').splitlines():
        if line.startswith('###'):
            continue
        out.append(line if line.startswith('#') or not line.strip() else '# ' + line)
    (new / f.name).write_text('\n'.join(out).rstrip('\n') + '\n', encoding='utf-8')
print(f'{new}: {len(list(new.glob("*.ftl")))} file(s) of the window; check language-name in meta.ftl')
