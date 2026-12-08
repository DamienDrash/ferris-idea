#!/usr/bin/env python3
"""Translations of English documents, and whether their English source changed since
(docs/TRANSLATIONS.md). English is canonical; a translation follows it.

    python3 -I scripts/check-translations.py check      one WARNING line per translation whose
                                                        source changed or is gone; exit 0 (check-docs.sh)
    python3 -I scripts/check-translations.py check --strict   the same, but a warning fails (exit 1)
    python3 -I scripts/check-translations.py list       every translation with its state, and for a
                                                        stale one the command that shows what changed
    python3 -I scripts/check-translations.py switcher [--write]   checks (or writes) the language
                                                        switcher at the top of every README
    python3 -I scripts/check-translations.py status [--write]     the status table of the languages
                                                        (written into docs/TRANSLATIONS.md)
    python3 -I scripts/check-translations.py new <tag> [--label <name>] [--rtl]
                                                        the files of a new language, still in English
                                                        (scripts/new-locale.sh)
    python3 -I scripts/check-translations.py selftest   checks the rules on made-up files

A translation names its source in one of its first ten lines, as an HTML comment in Markdown or a
YAML comment in the front matter of an MDX page:

    <!-- translation-of: README.md blob: <40 hex digits> -->
    # translation-of: docs/site/src/content/docs/faq.mdx blob: <40 hex digits>

The path is relative to the repository root; the blob is the Git blob id of the source as it was
translated (`git hash-object <source>`). The id is computed from the file's content, so the check
needs no Git history and works the same in the public repository, whose history differs.

A marker that does not parse, or names a source outside the repository, is an error (exit 1): only a
change of the translation itself causes it. A changed or missing source is a warning, so a change
of an English document is never blocked by its translations.

Every README language version (README.md and README.<tag>.md) carries the same generated language
switcher between `<!-- language-switcher -->` and `<!-- /language-switcher -->`; `check` reports a
missing or outdated one as an error, `switcher --write` writes them all. A switcher change is not a
change of the English text: `switcher --write` moves the marker of each README translation that was
current before to the new blob of README.md, so adding a language makes no translation stale. The
name of each language comes from its file of the website, docs/site/src/locales/<locale>.json.

The status table between `<!-- translation-status -->` and `<!-- /translation-status -->` in
docs/TRANSLATIONS.md lists each language: its README, how many website pages it translates and
whether a native speaker reviewed it. It changes only when a translation is added, removed or
reviewed, never when English changes; `check` fails while it is outdated, `status --write` writes it.

Python standard library only.
"""
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
MARKER = re.compile(r'translation-of:\s*(\S+)\s+blob:\s*(\S+)')
BLOB = re.compile(r'^[0-9a-f]{40}$')
HEAD_LINES = 10
SWITCH_OPEN = '<!-- language-switcher -->'
SWITCH_CLOSE = '<!-- /language-switcher -->'
SWITCHER = re.compile(re.escape(SWITCH_OPEN) + r'.*?' + re.escape(SWITCH_CLOSE), re.S)
README_TAG = re.compile(r'^README\.([A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*)\.md$')
STATUS_OPEN = '<!-- translation-status -->'
STATUS_CLOSE = '<!-- /translation-status -->'
STATUS_BLOCK = re.compile(re.escape(STATUS_OPEN) + r'.*?' + re.escape(STATUS_CLOSE), re.S)
STATUS_FILE = 'docs/TRANSLATIONS.md'
SITE = 'docs/site'
LOCALES_DIR = SITE + '/src/locales'
PAGES_DIR = SITE + '/src/content/docs'
# The pages a new language of the website starts with (docs/site/src/content/docs/translate.mdx).
KEY_PAGES = ['index.mdx', 'faq.mdx', 'start/install.mdx', 'start/connect-an-agent.mdx']
LANG_TAG = re.compile(r'^[a-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$')
SKIP = {'.git', 'target', 'node_modules', 'vendor', 'dist', '.astro', '.cache'}


def blob_id(data: bytes) -> str:
    """The id `git hash-object` gives a file with this content (SHA-1 object format)."""
    return hashlib.sha1(b'blob %d\0' % len(data) + data).hexdigest()


def documents(root: pathlib.Path):
    for path in sorted(root.rglob('*')):
        rel = path.relative_to(root)
        if any(part in SKIP for part in rel.parts[:-1]):
            continue
        if path.suffix in ('.md', '.mdx') and path.is_file():
            yield path


def scan(root: pathlib.Path):
    """Yields (translation, source, recorded blob, state, detail) for each marked document."""
    for path in documents(root):
        rel = path.relative_to(root).as_posix()
        with path.open(encoding='utf-8', errors='replace') as f:
            head = [next(f, '') for _ in range(HEAD_LINES)]
        for line in head:
            if 'translation-of:' not in line:
                continue
            m = MARKER.search(line)
            if not m or not BLOB.match(m.group(2)):
                yield rel, None, None, 'error', 'marker does not parse: ' + line.strip()
                break
            source, recorded = m.group(1), m.group(2)
            target = (root / source).resolve()
            if root.resolve() not in target.parents:
                yield rel, source, recorded, 'error', 'source lies outside the repository'
            elif source == rel:
                yield rel, source, recorded, 'error', 'a translation cannot be its own source'
            elif not target.is_file():
                yield rel, source, recorded, 'missing', 'source not found (moved or deleted?)'
            else:
                now = blob_id(target.read_bytes())
                yield rel, source, recorded, ('current' if now == recorded else 'stale'), now
            break


def site_locales(root: pathlib.Path):
    """{locale folder: data} of every docs/site/src/locales/<locale>.json."""
    found = {}
    folder = root / LOCALES_DIR
    if folder.is_dir():
        for path in sorted(folder.glob('*.json')):
            found[path.stem] = json.loads(path.read_text(encoding='utf-8'))
    return found


def language_names(root: pathlib.Path):
    """The name of each language in itself, by language tag: English, and every site locale."""
    names = {'en': 'English'}
    for data in site_locales(root).values():
        if data.get('lang') and data.get('label'):
            names[data['lang']] = data['label']
    return names


def readmes(root: pathlib.Path):
    """(tag, path) of README.md and every README.<tag>.md beside it: English first, then by tag."""
    found = [('en', root / 'README.md')] if (root / 'README.md').is_file() else []
    for path in sorted(root.glob('README.*.md')):
        m = README_TAG.match(path.name)
        if m:
            found.append((m.group(1), path))
    return found


def switcher_html(langs, current: str, names) -> str:
    items = []
    for tag, path in langs:
        name = names.get(tag, tag)
        items.append(f'<b>{name}</b>' if tag == current else f'<a href="{path.name}" lang="{tag}">{name}</a>')
    body = ' ·\n  '.join(items)
    return f'{SWITCH_OPEN}\n<p align="center">\n  {body}\n</p>\n{SWITCH_CLOSE}'


def switcher_problems(root: pathlib.Path):
    """(path, problem) for each README whose switcher is missing, doubled or not the generated one."""
    langs = readmes(root)
    if len(langs) < 2:
        return
    names = language_names(root)
    for tag, path in langs:
        rel = path.relative_to(root).as_posix()
        if tag not in names:
            yield rel, (f'no name for language tag {tag!r}: no {LOCALES_DIR}/<locale>.json has '
                        f'"lang": "{tag}" (scripts/new-locale.sh creates it)')
            continue
        text = path.read_text(encoding='utf-8')
        blocks = SWITCHER.findall(text)
        if len(blocks) != 1:
            yield rel, (f'{len(blocks)} language switchers (want exactly one between {SWITCH_OPEN} '
                        f'and {SWITCH_CLOSE}); scripts/check-translations.py switcher --write')
        elif blocks[0] != switcher_html(langs, tag, names):
            yield rel, 'language switcher outdated; scripts/check-translations.py switcher --write'


def write_switchers(root: pathlib.Path) -> int:
    """Writes the switcher into every README (replacing the block, or a bare SWITCH_OPEN line), then
    moves the markers of README translations that were current to README.md's new blob."""
    was_current = {rel for rel, source, _, state, _ in scan(root)
                   if source == 'README.md' and state == 'current'}
    langs = readmes(root)
    names = language_names(root)
    changed = 0
    for tag, path in langs:
        if tag not in names:
            print(f'error: {path.name}: no name for language tag {tag!r}: no {LOCALES_DIR}/<locale>.json '
                  f'has "lang": "{tag}"', file=sys.stderr)
            return 1
        text = path.read_text(encoding='utf-8')
        block = switcher_html(langs, tag, names)
        if SWITCHER.search(text):
            new = SWITCHER.sub(lambda _: block, text, count=1)
        elif re.search(r'^' + re.escape(SWITCH_OPEN) + r'$', text, re.M):
            new = re.sub(r'^' + re.escape(SWITCH_OPEN) + r'$', lambda _: block, text, count=1, flags=re.M)
        else:
            print(f'error: {path.name}: no {SWITCH_OPEN} line to put the switcher on', file=sys.stderr)
            return 1
        if new != text:
            path.write_text(new, encoding='utf-8')
            changed += 1
    now = blob_id((root / 'README.md').read_bytes()) if (root / 'README.md').is_file() else None
    for rel in sorted(was_current):
        path = root / rel
        text = path.read_text(encoding='utf-8')
        new = MARKER.sub(lambda m: f'translation-of: {m.group(1)} blob: {now}', text, count=1)
        if new != text:
            path.write_text(new, encoding='utf-8')
            changed += 1
    print(f'language switcher: {len(langs)} README(s), {changed} file(s) written')
    return 0


def status_table(root: pathlib.Path) -> str:
    """The status table: one row per language of the README or the website."""
    marked = list(scan(root))
    review_needed = {}
    for rel, source, _, state, _ in marked:
        path = root / rel
        with path.open(encoding='utf-8', errors='replace') as f:
            head = ''.join(next(f, '') for _ in range(HEAD_LINES))
        m = re.search(r'translation-of:[^\n]*\breview:\s*needed', head)
        review_needed[rel] = bool(m)
    readme_by_tag = {tag: path.name for tag, path in readmes(root) if tag != 'en'}
    locales = site_locales(root)
    rows = []
    tags = sorted(set(readme_by_tag) | {d.get('lang', k) for k, d in locales.items()})
    for tag in tags:
        locale = next((k for k, d in locales.items() if d.get('lang') == tag), None)
        data = locales.get(locale, {})
        name = data.get('label', tag)
        readme = readme_by_tag.get(tag)
        prefix = f'{PAGES_DIR}/{locale}/' if locale else None
        pages = sorted(rel for rel, *_ in marked if prefix and rel.startswith(prefix))
        files = pages + ([readme] if readme else [])
        unreviewed = [f for f in files if review_needed.get(f)]
        if not files:
            review = '—'
        elif unreviewed or data.get('review') == 'needed':
            review = 'needed'
        else:
            review = 'done'
        rows.append(f'| {name} | `{tag}` | {"[" + readme + "](../" + readme + ")" if readme else "—"} '
                    f'| {len(pages) if locale else "—"} | {"rtl" if data.get("dir") == "rtl" else "ltr"} '
                    f'| {review} |')
    head = ('| Language | Tag | README | Website pages | Direction | Native review |\n'
            '|---|---|---|---|---|---|')
    return '\n'.join([STATUS_OPEN, head] + rows + [STATUS_CLOSE])


def status_problem(root: pathlib.Path):
    """A problem with the status table in docs/TRANSLATIONS.md, or None."""
    path = root / STATUS_FILE
    if not path.is_file():
        return None
    blocks = STATUS_BLOCK.findall(path.read_text(encoding='utf-8'))
    if len(blocks) != 1:
        return f'{len(blocks)} status tables (want one between {STATUS_OPEN} and {STATUS_CLOSE})'
    if blocks[0] != status_table(root):
        return 'translation status table outdated; scripts/check-translations.py status --write'
    return None


def write_status(root: pathlib.Path) -> int:
    path = root / STATUS_FILE
    text = path.read_text(encoding='utf-8')
    if not STATUS_BLOCK.search(text):
        print(f'error: {STATUS_FILE}: no {STATUS_OPEN} … {STATUS_CLOSE} block', file=sys.stderr)
        return 1
    table = status_table(root)
    new = STATUS_BLOCK.sub(lambda _: table, text, count=1)
    if new != text:
        path.write_text(new, encoding='utf-8')
    print(table)
    return 0


def localise_page(text: str, source_rel: str, blob: str, locale: str) -> str:
    """An English page of the website as the starting point of its translation: the marker as the
    first line of the front matter, imports one folder deeper, site links under the locale."""
    if not text.startswith('---\n'):
        raise ValueError(f'{source_rel}: no front matter')
    marker = f'# translation-of: {source_rel} blob: {blob} review: needed\n'
    text = '---\n' + marker + text[len('---\n'):]
    text = re.sub(r"^(import .* from ')(\.\./)", lambda m: m.group(1) + '../' + m.group(2), text, flags=re.M)
    # Site-absolute links in Markdown and in HTML or component props: /x/ -> /<locale>/x/.
    text = re.sub(r'(\]\()/(?!/)', lambda m: f'{m.group(1)}/{locale}/', text)
    text = re.sub(r'((?:href|link)=["\'])/(?!/)', lambda m: f'{m.group(1)}/{locale}/', text)
    return text


def new_language(root: pathlib.Path, tag: str, label, rtl: bool) -> int:
    """Creates the files of a new language, still in English: README.<tag>.md, the site locale
    file and the key pages, and writes the language switcher of every README."""
    if not LANG_TAG.match(tag) or tag == 'en':
        print(f'error: {tag!r} is not a language tag such as de, pt-BR or zh-CN', file=sys.stderr)
        return 2
    locale = tag.lower()
    readme = root / f'README.{tag}.md'
    locale_file = root / LOCALES_DIR / f'{locale}.json'
    pages_dir = root / PAGES_DIR / locale
    taken = [p.relative_to(root).as_posix() for p in (readme, locale_file, pages_dir) if p.exists()]
    if taken:
        print(f'error: {tag} exists already: {", ".join(taken)}; improve it instead '
              '(docs/TRANSLATIONS.md)', file=sys.stderr)
        return 1
    template = next(iter(site_locales(root).values()), None)
    sidebar_labels = list(template['sidebar']) if template else []
    data = {
        'label': label or tag,
        'lang': tag,
        'dir': 'rtl' if rtl else 'ltr',
        'review': 'needed',
        'notice': ('Ferris IDEA is an independent research project. It is not affiliated with, '
                   'endorsed by, or sponsored by JetBrains or the ArtCraft team. JetBrains, IntelliJ '
                   'IDEA and DataGrip are trademarks of JetBrains s.r.o.; ArtCraft is a trademark of '
                   'the ArtCraft Team. These pages translate the English documentation; the English '
                   'text applies.'),
        'reviewNotice': ('This page was translated and has not been reviewed by a native speaker '
                         'yet; the English text applies. Corrections are welcome.'),
        'sidebar': {key: key for key in sidebar_labels},
    }
    locale_file.parent.mkdir(parents=True, exist_ok=True)
    locale_file.write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    written = [locale_file]
    for page in KEY_PAGES:
        source = root / PAGES_DIR / page
        if not source.is_file():
            continue
        source_rel = source.relative_to(root).as_posix()
        target = pages_dir / page
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(localise_page(source.read_text(encoding='utf-8'), source_rel,
                                        blob_id(source.read_bytes()), locale), encoding='utf-8')
        written.append(target)
    english = (root / 'README.md').read_text(encoding='utf-8')
    body = SWITCHER.sub(lambda _: SWITCH_OPEN, english, count=1)
    body = re.sub(r'^<!-- mcp-name:[^\n]*-->\n', '', body, count=1)
    readme.write_text(f'<!-- translation-of: README.md blob: {blob_id(english.encode("utf-8"))} '
                      f'review: needed -->\n' + body, encoding='utf-8')
    written.append(readme)
    if write_switchers(root):
        return 1
    for path in written:
        print(f'created {path.relative_to(root).as_posix()}')
    print(f'''
Next (docs/site/src/content/docs/translate.mdx):
  1. Translate the files above; keep the first line of each (the marker). In
     {LOCALES_DIR}/{locale}.json translate "notice", "reviewNotice" and the "sidebar" values{"" if label else ", and set" + chr(10) + "     " + chr(34) + "label" + chr(34) + " to the language's name in itself"}.
  2. If Starlight has no interface strings for {tag}: {SITE}/src/content/i18n/{tag}.json (see bg.json).
  3. python3 -I scripts/check-translations.py status --write
     python3 -I scripts/check-translations.py check && scripts/check-docs.sh
     (cd {SITE} && npm ci && sh scripts/check.sh)''')
    return 0


def have_object(root: pathlib.Path, blob: str) -> bool:
    try:
        return subprocess.run(['git', '-C', str(root), 'cat-file', '-e', blob],
                              capture_output=True).returncode == 0
    except OSError:
        return False


def check(root: pathlib.Path, strict: bool) -> int:
    errors = warnings = total = 0
    for rel, source, recorded, state, detail in scan(root):
        total += 1
        if state == 'error':
            errors += 1
            print(f'error: {rel}: {detail}', file=sys.stderr)
        elif state == 'missing':
            warnings += 1
            print(f'WARNING: {rel}: its source {source} was not found; move the marker to the new '
                  'source or remove the translation (docs/TRANSLATIONS.md)', file=sys.stderr)
        elif state == 'stale':
            warnings += 1
            print(f'WARNING: {rel}: {source} changed since it was translated; '
                  'scripts/check-translations.py list shows how to see the change', file=sys.stderr)
    for rel, problem in switcher_problems(root):
        errors += 1
        print(f'error: {rel}: {problem}', file=sys.stderr)
    problem = status_problem(root)
    if problem:
        errors += 1
        print(f'error: {STATUS_FILE}: {problem}', file=sys.stderr)
    print(f'translations: {total} checked, {warnings} stale or orphaned, {errors} error(s)')
    return 1 if errors or (strict and warnings) else 0


def listing(root: pathlib.Path) -> int:
    rows = list(scan(root))
    if not rows:
        print('no translations')
        return 0
    for rel, source, recorded, state, detail in rows:
        print(f'{state:8} {rel}  <-  {source or "?"}')
        if state == 'stale':
            if have_object(root, recorded):
                print(f'         what changed: git diff {recorded} {detail}')
            else:
                print(f'         what changed: git log -p -- {source}  (the translated version '
                      f'{recorded[:12]} is not in this repository\'s objects)')
            print(f'         when updated: set the marker to blob: {detail}')
        elif state in ('error', 'missing'):
            print(f'         {detail}')
    return 1 if any(r[3] == 'error' for r in rows) else 0


def selftest() -> int:
    failures = []

    def expect(name, got, want):
        if got != want:
            failures.append(f'{name}: got {got!r}, want {want!r}')

    expect('blob of empty file', blob_id(b''), 'e69de29bb2d1d6434b8b29ae775ad8c2e48c5391')
    expect('blob of "hello\\n"', blob_id(b'hello\n'), 'ce013625030ba8dba906f756967f9e9ca394464a')
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / 'docs').mkdir()
        (root / 'node_modules').mkdir()
        (root / 'README.md').write_bytes(b'hello\n')
        (root / 'site.mdx').write_text('---\ntitle: X\n---\n', encoding='utf-8')
        good = 'ce013625030ba8dba906f756967f9e9ca394464a'
        (root / 'docs' / 'readme.zh.md').write_text(
            f'<!-- translation-of: README.md blob: {good} -->\n# x\n', encoding='utf-8')
        (root / 'docs' / 'old.md').write_text(
            f'<!-- translation-of: README.md blob: {"0" * 40} -->\n', encoding='utf-8')
        (root / 'docs' / 'site.zh.mdx').write_text(
            f'---\n# translation-of: site.mdx blob: {"1" * 40}\ntitle: X\n---\n', encoding='utf-8')
        (root / 'docs' / 'gone.md').write_text(
            f'<!-- translation-of: docs/nothing.md blob: {good} -->\n', encoding='utf-8')
        (root / 'docs' / 'late.md').write_text(
            '\n' * HEAD_LINES + f'<!-- translation-of: README.md blob: {"2" * 40} -->\n', encoding='utf-8')
        (root / 'node_modules' / 'x.md').write_text(
            '<!-- translation-of: README.md blob: bad -->\n', encoding='utf-8')
        states = {rel: state for rel, _, _, state, _ in scan(root)}
        expect('states', states, {
            'docs/readme.zh.md': 'current', 'docs/old.md': 'stale', 'docs/site.zh.mdx': 'stale',
            'docs/gone.md': 'missing'})
        expect('check passes with warnings', check(root, strict=False), 0)
        expect('check --strict fails on warnings', check(root, strict=True), 1)
        (root / 'docs' / 'bad.md').write_text('<!-- translation-of: README.md blob: abc -->\n',
                                              encoding='utf-8')
        (root / 'docs' / 'out.md').write_text(
            f'<!-- translation-of: ../outside.md blob: {good} -->\n', encoding='utf-8')
        states = {rel: state for rel, _, _, state, _ in scan(root)}
        expect('a bad marker is an error', states.get('docs/bad.md'), 'error')
        expect('a source outside is an error', states.get('docs/out.md'), 'error')
        expect('check fails on an error', check(root, strict=False), 1)
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / LOCALES_DIR).mkdir(parents=True)
        for locale, lang, label in (('de', 'de', 'Deutsch'), ('bg', 'bg', 'Български')):
            (root / LOCALES_DIR / f'{locale}.json').write_text(json.dumps(
                {'label': label, 'lang': lang, 'dir': 'ltr', 'review': 'needed', 'notice': '',
                 'reviewNotice': '', 'sidebar': {'Guides': label}}), encoding='utf-8')
        (root / 'README.md').write_text(f'<!-- mcp-name: x -->\n# x\n{SWITCH_OPEN}\ntext\n',
                                        encoding='utf-8')
        en = blob_id((root / 'README.md').read_bytes())
        (root / 'README.de.md').write_text(
            f'<!-- translation-of: README.md blob: {en} -->\n{SWITCH_OPEN}\nText\n', encoding='utf-8')
        (root / 'README.bg.md').write_text(
            f'<!-- translation-of: README.md blob: {"3" * 40} -->\n{SWITCH_OPEN}\nТекст\n', encoding='utf-8')
        expect('bare switcher lines are problems', len(list(switcher_problems(root))), 3)
        expect('switcher --write', write_switchers(root), 0)
        expect('no problem after writing', list(switcher_problems(root)), [])
        states = {rel: state for rel, _, _, state, _ in scan(root)}
        expect('a current translation stays current', states['README.de.md'], 'current')
        expect('a stale translation stays stale', states['README.bg.md'], 'stale')
        de = (root / 'README.de.md').read_text(encoding='utf-8')
        expect('own language bold, others linked',
               ('<b>Deutsch</b>' in de, '<a href="README.bg.md" lang="bg">Български</a>' in de,
                '<a href="README.md" lang="en">English</a>' in de), (True, True, True))
        expect('order: English first, then by tag',
               [t for t, _ in readmes(root)], ['en', 'bg', 'de'])
        expect('writing twice changes nothing', write_switchers(root), 0)
        (root / 'README.xx.md').write_text(f'{SWITCH_OPEN}\n', encoding='utf-8')
        expect('an unknown tag is a problem',
               [p for r, p in switcher_problems(root) if r == 'README.xx.md'][0][:7], 'no name')
        (root / 'README.xx.md').unlink()
        write_switchers(root)
        # The status table: one row per language, review from the markers and the locale file.
        (root / STATUS_FILE).write_text(f'# T\n{STATUS_OPEN}\n{STATUS_CLOSE}\n', encoding='utf-8')
        expect('an empty status table is outdated', status_problem(root) is not None, True)
        expect('status --write', write_status(root), 0)
        expect('a written status table is current', status_problem(root), None)
        table = status_table(root)
        expect('status rows', [line.split(' | ')[0] for line in table.splitlines()[3:-1]],
               ['| Български', '| Deutsch'])
        expect('status of German', '| Deutsch | `de` | [README.de.md](../README.de.md) | 0 | ltr | needed |'
               in table, True)
        # A new language: the files, still English, with markers; the switchers name it.
        (root / PAGES_DIR / 'start').mkdir(parents=True)
        (root / PAGES_DIR / 'faq.mdx').write_text(
            "---\ntitle: Q\n---\nimport S from '../../components/S.astro';\n"
            "See [the tools](/reference/mcp-tools/) and [GitHub](https://github.com/x).\n"
            '<a href="/start/install/">Install</a>\n', encoding='utf-8')
        expect('new language', new_language(root, 'pt-BR', 'Português (Brasil)', False), 0)
        page = (root / PAGES_DIR / 'pt-br' / 'faq.mdx').read_text(encoding='utf-8')
        faq_blob = blob_id((root / PAGES_DIR / 'faq.mdx').read_bytes())
        expect('new page: marker first in the front matter', page.splitlines()[1],
               f'# translation-of: {PAGES_DIR}/faq.mdx blob: {faq_blob} review: needed')
        expect('new page: import one folder deeper',
               "import S from '../../../components/S.astro';" in page, True)
        expect('new page: site links under the locale',
               ('(/pt-br/reference/mcp-tools/)' in page, 'href="/pt-br/start/install/"' in page,
                '(https://github.com/x)' in page), (True, True, True))
        readme = (root / 'README.pt-BR.md').read_text(encoding='utf-8')
        expect('new README: marker, no mcp-name', readme.splitlines()[0].startswith(
            '<!-- translation-of: README.md blob: '), True)
        expect('new README: own switcher', '<b>Português (Brasil)</b>' in readme, True)
        states = {rel: state for rel, _, _, state, _ in scan(root)}
        expect('new README is current', states['README.pt-BR.md'], 'current')
        expect('German README stays current after the switcher grew', states['README.de.md'], 'current')
        expect('a language exists only once', new_language(root, 'pt-BR', None, False), 1)
        expect('a bad tag is refused', new_language(root, 'Deutsch', None, False), 2)
        rtl = json.loads((root / LOCALES_DIR / 'pt-br.json').read_text(encoding='utf-8'))
        expect('new locale file', (rtl['lang'], rtl['dir'], rtl['review'], rtl['sidebar']),
               ('pt-BR', 'ltr', 'needed', {'Guides': 'Guides'}))
    for f in failures:
        print('selftest: ' + f, file=sys.stderr)
    print(f'selftest: {"ok" if not failures else str(len(failures)) + " failure(s)"}')
    return 1 if failures else 0


def main(argv) -> int:
    if argv[:1] == ['check'] and argv[1:] in ([], ['--strict']):
        return check(ROOT, strict=argv[1:] == ['--strict'])
    if argv == ['list']:
        return listing(ROOT)
    if argv[:1] == ['switcher'] and argv[1:] in ([], ['--write']):
        if argv[1:] == ['--write']:
            return write_switchers(ROOT)
        problems = list(switcher_problems(ROOT))
        for rel, problem in problems:
            print(f'error: {rel}: {problem}', file=sys.stderr)
        print(f'language switcher: {len(readmes(ROOT))} README(s), {len(problems)} problem(s)')
        return 1 if problems else 0
    if argv[:1] == ['status'] and argv[1:] in ([], ['--write']):
        if argv[1:] == ['--write']:
            return write_status(ROOT)
        print(status_table(ROOT))
        return 0
    if argv[:1] == ['new'] and len(argv) >= 2:
        tag, rest, label, rtl = argv[1], argv[2:], None, False
        while rest:
            if rest[0] == '--rtl':
                rtl, rest = True, rest[1:]
            elif rest[0] == '--label' and len(rest) >= 2:
                label, rest = rest[1], rest[2:]
            else:
                print(f'error: unknown argument {rest[0]!r}', file=sys.stderr)
                return 2
        return new_language(ROOT, tag, label, rtl)
    if argv == ['selftest']:
        return selftest()
    print(__doc__.split('\n\n')[1], file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
