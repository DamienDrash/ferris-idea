#!/usr/bin/env python3
"""Checks the message files of the window (SPEC-0369 behaviour 19) without a build.

  scripts/check-locales.py            check: ids the code asks for exist in English, every English
                                      id is asked for, translations name no id English lacks and
                                      use no variable their English message does not pass
  scripts/check-locales.py status     the share of English each language translates (Markdown)
  scripts/check-locales.py selftest   the script's own tests in a temporary folder
  --root DIR                          the repository (default: this script's parent folder)

The code asks for a message with `t!("id"…)`, `i18n::message("id")` or `i18n::message_with("id", …)`. An id
built at run time is named in a comment `// i18n-id: <id> <id> …` beside the code that builds it.
Syntax errors and terms are the crate's tests' (`cargo test -p ferris-idea-i18n`).
"""
import pathlib
import re
import sys
import tempfile

LOCALES = pathlib.Path('crates/i18n/locales')
SOURCE = 'en'
META_IDS = {'language-name'}
ID = r'[a-zA-Z][a-zA-Z0-9_-]*'
MESSAGE = re.compile(rf'^({ID})\s*=')
TERM = re.compile(rf'^-({ID})\s*=')
ATTRIBUTE = re.compile(rf'^\s+\.({ID})\s*=')
VARIABLE = re.compile(rf'\$({ID})')
USE = re.compile(r'(?:\bt!|i18n::message(?:_with)?)\(\s*"([a-z0-9][a-z0-9-]*(?:\.[a-z0-9-]+)?)"')
DECLARED = re.compile(r'//\s*i18n-id:\s*([a-z0-9 .\-]+)')


def parse(text):
    """{id or id.attribute: set of variables} of one file (messages only, not terms)."""
    out, current, attr = {}, None, None
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        m = MESSAGE.match(line)
        if m:
            current, attr = m.group(1), None
            out[current] = set(VARIABLE.findall(line[m.end():]))
            continue
        if TERM.match(line) or not line[:1].isspace():
            current = attr = None
            continue
        if current is None:
            continue
        a = ATTRIBUTE.match(line)
        if a:
            attr = f'{current}.{a.group(1)}'
            out[attr] = set(VARIABLE.findall(line[a.end():]))
            continue
        out[attr or current] |= set(VARIABLE.findall(line))
    return out


def catalogue(root):
    """{tag: {id: variables}} over every language folder."""
    out = {}
    base = root / LOCALES
    if not base.is_dir():
        return out
    for folder in sorted(p for p in base.iterdir() if p.is_dir()):
        msgs = {}
        for f in sorted(folder.glob('*.ftl')):
            msgs.update(parse(f.read_text(encoding='utf-8')))
        out[folder.name] = msgs
    return out


def uses(root):
    """{id: first file:line} of every id the code asks for."""
    out = {}
    for f in sorted((root / 'crates').rglob('*.rs')):
        if 'target' in f.parts or f.parts[-3:-1] == ('i18n', 'src'):
            continue
        text = f.read_text(encoding='utf-8', errors='replace')
        for pattern in (USE, DECLARED):
            for m in pattern.finditer(text):
                where = f'{f.relative_to(root)}:{text[:m.start()].count(chr(10)) + 1}'
                for ident in m.group(1).split():
                    out.setdefault(ident, where)
    return out


def check(root):
    cat = catalogue(root)
    errors = []
    english = cat.get(SOURCE)
    if english is None:
        return [f'{LOCALES}/{SOURCE}: the source language is missing']
    used = uses(root)
    for ident, where in sorted(used.items()):
        if ident not in english:
            errors.append(f'{where}: asks for `{ident}`, which {LOCALES}/{SOURCE}/ does not define')
    for ident in sorted(english):
        if ident in META_IDS or '.' in ident:
            continue
        if ident not in used and not any(u.startswith(ident + '.') for u in used):
            errors.append(f'{LOCALES}/{SOURCE}/: `{ident}` is not asked for by any code; remove it')
    for tag, msgs in sorted(cat.items()):
        if tag == SOURCE:
            continue
        for ident, variables in sorted(msgs.items()):
            if ident in META_IDS:
                continue
            if ident not in english:
                errors.append(f'{LOCALES}/{tag}/: `{ident}` is not an English message (renamed or removed?)')
                continue
            for v in sorted(variables - english[ident]):
                errors.append(f'{LOCALES}/{tag}/: `{ident}` uses `${v}`, which the English message does not have')
    return errors


def status(root):
    cat = catalogue(root)
    english = {i for i in cat.get(SOURCE, {}) if i not in META_IDS}
    lines = ['| Language | Tag | Translated | Review |', '|---|---|---|---|']
    for tag, msgs in sorted(cat.items(), key=lambda kv: (kv[0] != SOURCE, kv[0])):
        folder = root / LOCALES / tag
        name = tag
        for f in folder.glob('*.ftl'):
            m = re.search(r'^language-name\s*=\s*(.+)$', f.read_text(encoding='utf-8'), re.M)
            if m:
                name = m.group(1).strip()
        review = any('### needs native review' in f.read_text(encoding='utf-8').lower()
                     for f in folder.glob('*.ftl'))
        done = len(english & set(msgs))
        share = 100 if not english else round(100 * done / len(english))
        lines.append(f'| {name} | `{tag}` | {share} % ({done}/{len(english)}) | '
                     f'{"needs native review" if review else "–"} |')
    return '\n'.join(lines)


def selftest():
    def tree(files):
        d = pathlib.Path(tempfile.mkdtemp(prefix='check-locales-'))
        for rel, text in files.items():
            p = d / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text, encoding='utf-8')
        return d

    good = {
        'crates/i18n/locales/en/meta.ftl': 'language-name = English\n-product = Ferris IDEA\n',
        'crates/i18n/locales/en/welcome.ftl':
            '# a comment with $nothing\nwelcome-open = Open\n    .tooltip = Open { $what }\n'
            'welcome-count = { $count ->\n    [one] one file\n   *[other] { $count } files\n}\n'
            'welcome-dyn-a = A\n',
        'crates/i18n/locales/de/meta.ftl': 'language-name = Deutsch\n',
        'crates/i18n/locales/de/welcome.ftl':
            'welcome-open = Öffnen\n    .tooltip = { $what } öffnen\n'
            'welcome-count = { $count ->\n   *[other] { $count } Dateien\n}\n',
        'crates/workbench/src/w.rs':
            'let a = t!("welcome-open");\nlet b = t!("welcome-open.tooltip", what = x);\n'
            'let c = ferris_idea_i18n::message_with("welcome-count", &[]);\n// i18n-id: welcome-dyn-a\n',
    }
    d = tree(good)
    assert check(d) == [], check(d)
    assert parse(good['crates/i18n/locales/en/welcome.ftl'])['welcome-count'] == {'count'}
    table = status(d)
    assert '| Deutsch | `de` | 75 % (3/4) | – |' in table, table

    def fails(change, needle):
        files = dict(good)
        files.update(change)
        errors = check(tree(files))
        assert any(needle in e for e in errors), (needle, errors)

    fails({'crates/workbench/src/x.rs': 't!("welcome-missing")'}, 'asks for `welcome-missing`')
    fails({'crates/workbench/src/w.rs': 'let a = t!("welcome-open");\n// i18n-id: welcome-dyn-a\n'},
          '`welcome-count` is not asked for')
    fails({'crates/i18n/locales/de/old.ftl': 'welcome-gone = Weg\n'}, '`welcome-gone` is not an English message')
    fails({'crates/i18n/locales/de/welcome.ftl': 'welcome-open = { $name } öffnen\n'},
          '`welcome-open` uses `$name`')
    fails({'crates/i18n/locales/de/welcome.ftl': 'welcome-open = Öffnen\n    .tooltip = { $wat }\n'},
          '`welcome-open.tooltip` uses `$wat`')
    print('check-locales selftest: ok')


def main(argv):
    root = pathlib.Path(__file__).resolve().parent.parent
    if '--root' in argv:
        i = argv.index('--root')
        root = pathlib.Path(argv[i + 1]).resolve()
        argv = argv[:i] + argv[i + 2:]
    cmd = argv[0] if argv else 'check'
    if cmd == 'selftest':
        selftest()
        return 0
    if cmd == 'status':
        print(status(root))
        return 0
    if cmd != 'check':
        print(__doc__, file=sys.stderr)
        return 2
    errors = check(root)
    for e in errors:
        print(f'ERROR: {e}')
    cat = catalogue(root)
    print(f'locales: {len(cat)} language(s), {len(cat.get(SOURCE, {}))} English message(s), '
          f'{len(errors)} error(s)')
    return 1 if errors else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
