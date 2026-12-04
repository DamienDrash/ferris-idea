#!/usr/bin/env python3
"""Translations of English documents, and whether their English source changed since
(docs/TRANSLATIONS.md). English is canonical; a translation follows it.

    python3 -I scripts/check-translations.py check      one WARNING line per translation whose
                                                        source changed or is gone; exit 0 (check-docs.sh)
    python3 -I scripts/check-translations.py check --strict   the same, but a warning fails (exit 1)
    python3 -I scripts/check-translations.py list       every translation with its state, and for a
                                                        stale one the command that shows what changed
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

Python standard library only.
"""
import hashlib
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
MARKER = re.compile(r'translation-of:\s*(\S+)\s+blob:\s*(\S+)')
BLOB = re.compile(r'^[0-9a-f]{40}$')
HEAD_LINES = 10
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
        (root / 'README.zh-CN.md').write_text(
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
            'README.zh-CN.md': 'current', 'docs/old.md': 'stale', 'docs/site.zh.mdx': 'stale',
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
    for f in failures:
        print('selftest: ' + f, file=sys.stderr)
    print(f'selftest: {"ok" if not failures else str(len(failures)) + " failure(s)"}')
    return 1 if failures else 0


def main(argv) -> int:
    if argv[:1] == ['check'] and argv[1:] in ([], ['--strict']):
        return check(ROOT, strict=argv[1:] == ['--strict'])
    if argv == ['list']:
        return listing(ROOT)
    if argv == ['selftest']:
        return selftest()
    print(__doc__.split('\n\n')[1], file=sys.stderr)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
