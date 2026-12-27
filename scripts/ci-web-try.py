#!/usr/bin/env python3
"""Notices a change that breaks the page for trying the editor in the browser (web-try/, SPEC-0390).

    ci-web-try.py [--base REF]   check the tree; with --base the compiler runs only when the commits since REF
                                 change something the engine is compiled from
    ci-web-try.py inputs         print every path the page needs from outside or inside web-try/, one path or folder/ per line
    ci-web-try.py selftest       check this script on made-up trees

The page is built from files of the desktop's crates that no crate of the workspace gives away as such, so the
tests of the workspace pass while a change there breaks it. Two checks:

  1. Always, without a compiler: every file of the desktop the page needs is there, and web-try/README.md names each
     file of web-try/engine/taken.rs (the one list of them; it is read, not repeated here).
  2. `cargo check --locked --lib` in web-try/engine, for this machine: its build script takes the pieces out of the
     desktop's files and stops with a sentence when one has changed its shape, and the compiler checks the rest.

NOT noticed: what only the build for the browser shows (the target wasm32-unknown-unknown, code for it alone, the C
code of the grammars and of SQLite there, the size limit, the notices), and the page itself in a browser. That is
web-try/build.sh and web-try/test/try.mjs; they need the target, llvm-tools and a browser, which the gate has not.
"""
import os
import re
import subprocess
import sys
import tempfile

ENGINE = 'web-try/engine'
# Compiled into the engine besides the files of taken.rs. The root Cargo.toml gives crates/editor its version and the
# versions of its dependencies, which the engine's own lock file repeats.
COMPILED = ('web-try/', 'crates/editor/', 'crates/languages/queries/', 'Cargo.toml', 'rust-toolchain.toml',
            'scripts/ci-web-try.py')
# Copied by web-try/build.sh or read by web-try/notices.py: the compiler does not see them, so only that they exist.
COPIED = ('docs/site/public/favicon.svg', 'LICENSES/Apache-2.0.txt', 'crates/ui/themes/LICENSE-Nord.txt')


def taken(root):
    """The paths of web-try/engine/taken.rs, from the root of the repository."""
    with open(os.path.join(root, ENGINE, 'taken.rs'), encoding='utf-8') as f:
        code = re.sub(r'^\s*//.*$', '', f.read(), flags=re.M)
    rows = code.partition('= &[')[2]
    files = re.findall(r'\(\s*"([^"]+)"\s*,', rows)
    if not files or len(files) != len(re.findall(r'^\s*\(', rows, flags=re.M)):
        sys.exit(f'{ENGINE}/taken.rs: its list is not read by scripts/ci-web-try.py any more; adapt taken() there')
    return ['crates/' + f for f in files]


def problems(root):
    found = [f'{path}: missing, the page in the browser is built from it (web-try/README.md)'
             for path in [*taken(root), *COMPILED, *COPIED] if not os.path.exists(os.path.join(root, path))]
    with open(os.path.join(root, 'web-try/README.md'), encoding='utf-8') as f:
        readme = f.read()
    return found + [f'web-try/README.md: no row for `{path}`, which {ENGINE}/taken.rs names'
                    for path in taken(root) if f'\n| `{path}` |' not in readme]


def compiled_from(root, files):
    """Those of the changed files the engine is compiled from."""
    inputs = (*COMPILED, *taken(root))
    return [f for f in files if any(f == i or (i.endswith('/') and f.startswith(i)) for i in inputs)]


def check(root, base):
    found = problems(root)
    for line in found:
        print('error: ' + line)
    if found:
        return 1
    if base:
        diff = subprocess.run(['git', '-c', 'core.quotepath=off', 'diff', '--name-only', '--no-renames', base, 'HEAD'],
                              cwd=root, capture_output=True, text=True)
        if diff.returncode == 0:
            hit = compiled_from(root, diff.stdout.splitlines())
            if not hit:
                print('web-try: its files are there; nothing its engine is compiled from has changed')
                return 0
            print('web-try: compiled from ' + ', '.join(hit[:4]) + (f' and {len(hit) - 4} more' if len(hit) > 4 else ''))
        else:  # never a pass for want of an answer
            print(f'web-try: no comparison with {base} ({diff.stderr.strip()}): compiled')
    return subprocess.run(['cargo', 'check', '--locked', '--lib'], cwd=os.path.join(root, ENGINE)).returncode


def selftest():
    fails = []

    def expect(what, got, want):
        if got != want:
            fails.append(f'{what}: {got!r}, not {want!r}')

    with tempfile.TemporaryDirectory(prefix='ci-web-try.') as root:
        def write(path, text=''):
            full = os.path.join(root, path)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            if not path.endswith('/'):
                with open(full, 'w', encoding='utf-8') as f:
                    f.write(text)

        listing = '// A (comment).\nconst TAKEN: &[(&str, &str)] = &[\n    ("a/src/x.rs", "`X`"),\n' \
                  '    (\n        "b/src/y.rs",\n        "all",\n    ),\n];\n'
        write(f'{ENGINE}/taken.rs', listing)
        for path in (*COMPILED, *COPIED, 'crates/a/src/x.rs', 'crates/b/src/y.rs'):
            write(path)
        rows = '\n| `crates/a/src/x.rs` | X | r |\n| `crates/b/src/y.rs` | all | r |\n'
        write('web-try/README.md', rows)
        expect('list', taken(root), ['crates/a/src/x.rs', 'crates/b/src/y.rs'])
        expect('whole tree', problems(root), [])
        for path in ('crates/a/src/x.rs', 'crates/editor/src/lib.rs', 'crates/languages/queries/java.scm',
                     'web-try/page/app.js', 'Cargo.toml', 'rust-toolchain.toml'):
            expect(f'change of {path}', compiled_from(root, ['docs/x.md', path]), [path])
        expect('other changes', compiled_from(
            root, ['crates/a/src/x.rs.bak', 'crates/a/src/z.rs', 'crates/editorial/a.rs', 'Cargo.lock', *COPIED]), [])
        os.remove(os.path.join(root, 'crates/b/src/y.rs'))
        os.remove(os.path.join(root, COPIED[0]))
        expect('missing files', [p.split(':')[0] for p in problems(root)], ['crates/b/src/y.rs', COPIED[0]])
        write('crates/b/src/y.rs')
        write(COPIED[0])
        write('web-try/README.md', rows.splitlines()[1])
        expect('missing rows', len(problems(root)), 2)
        write(f'{ENGINE}/taken.rs', 'const TAKEN: &[(&str, &str)] = &[];\n')
        try:
            expect('empty list', taken(root), 'refused')
        except SystemExit:
            pass
    for f in fails:
        print('FAIL ' + f)
    print('ci-web-try.py selftest: ' + ('ok' if not fails else f'{len(fails)} failed'))
    return 1 if fails else 0


def main(argv):
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if argv == ['selftest']:
        return selftest()
    if argv == ['inputs']:
        print('\n'.join([*COMPILED, *taken(root), *COPIED]))
        return 0
    if argv and (len(argv) != 2 or argv[0] != '--base'):
        print(__doc__, file=sys.stderr)
        return 2
    return check(root, argv[1] if argv else None)


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
