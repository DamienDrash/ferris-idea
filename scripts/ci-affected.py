#!/usr/bin/env python3
"""Which tests the gate of the server CI runs for a change (CI rebuild of 2026-12-02,
docs/ops/CI_SERVER.md): the changed workspace crates as a nextest filter, `rdeps(=a) | rdeps(=b)`.

    ci-affected.py METADATA FILES      print the plan for the changed paths in FILES
    ci-affected.py selftest            check this script on a made-up workspace

METADATA is `cargo metadata --format-version 1 --no-deps` of the tree under test, FILES the paths
of `git diff --name-only <main's tip> <merge result>`, one per line. The plan:

    mode=all|rdeps|lint|docs
    filter=<nextest filter of the affected tests; empty unless mode=rdeps>
    changed=<the changed crates, space-separated>
    why=<why the whole workspace is tested, or nothing>

nextest's `rdeps()` adds every crate that depends on a changed one (normal, build and dev
dependencies), so this script only places files. A file belongs to the crate whose folder is its
longest prefix. The whole workspace (mode all, still with the gate's profile) is tested when the
change touches the root Cargo.toml or Cargo.lock, the toolchain, .cargo/, .config/, vendor/, the
shared tests/ folder, a CI script (scripts/ci*), a build script, a file in crates/ but in no crate, a
file this script cannot place, or a crate that at least CORE_SHARE (80 %) of the workspace depends
on. Documents only (docs/, changelog.d/, roadmap.d/, reports/, Markdown in the root): mode docs, no
build. Files no crate builds from or reads (other scripts, .github/, …): mode lint, no tests.
Whenever tests run, the listed tests that read the sources of other crates run too (SOURCE_TESTS); a
file such a test reads turns mode lint into rdeps with these tests alone.
Files outside crates/ that a crate compiles in or its tests read are listed in INPUTS.
"""
import json
import os
import re
import sys

CORE_SHARE = 0.8
# Outside crates/, read by a crate: (path or folder prefix, crates, `rdeps` or `package`). With
# `rdeps` the file is compiled into the crate and its dependents see it; with `package` only the
# crate's own tests read it.
INPUTS = [
    ('packaging/', ('ferris-idea-ui',), 'rdeps'),             # icons and desktop entry, built into ui
    ('docs/formats/', ('ferris-idea-core', 'ferris-idea-ui'), 'package'),  # schemas compared by tests
    ('docs/design/assets/', ('ferris-idea-ui',), 'package'),  # brand marks, include_str! in ui
    ('CHANGELOG.md', ('ferris-idea-core',), 'package'),       # include_str! in core's release test
    ('scripts/bundle-macos.sh', ('ferris-idea-formats',), 'package'),  # read by a formats test
]
WHOLE = ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'rust-toolchain', 'clippy.toml',
         '.clippy.toml', 'rustfmt.toml', '.rustfmt.toml')
WHOLE_DIRS = ('.cargo/', '.config/', 'tests/', 'vendor/', 'scripts/ci')
DOC_DIRS = ('docs/', 'changelog.d/', 'roadmap.d/', 'reports/')
NO_CRATE_DIRS = ('scripts/', '.github/', '.claude/', 'fuzz/', 'mobile/', 'packaging-notes/',
                 'web-try/')  # web-try/: outside the workspace, scripts/ci-web-try.py checks it in the gate
NO_CRATE = ('.gitattributes', '.gitignore', 'deny.toml', 'NOTICE')
# Tests that read files of crates they do not depend on (scans of the sources), kept complete by the
# test `source_reading_tests::the_list_is_complete` in the same folder.
SOURCE_TESTS = 'crates/uidriver/tests/source_reading_tests.txt'


def source_tests(root):
    """[(crate, target, test, patterns)] of SOURCE_TESTS in the tree under test; nothing in a tree
    from before the list. A line that cannot be read is an error, never a test left out."""
    try:
        lines = open(os.path.join(root, SOURCE_TESTS), encoding='utf-8').read().splitlines()
    except FileNotFoundError:
        return []
    out = []
    for line in lines:
        words = line.split()
        if not words or words[0].startswith('#') or words[0] == 'skip':
            continue
        if words[0] != 'run' or len(words) < 5:
            raise ValueError(f'{SOURCE_TESTS}: not understood: {line}')
        out.append((words[1], words[2], words[3], words[4:]))
    return out


def reads(patterns, files):
    """Whether one of the files is among those a test reads (`*` stands for any text, `/` too)."""
    return any(re.fullmatch('.*'.join(map(re.escape, p.split('*'))), f) for p in patterns for f in files)


def source_filter(listed):
    """The listed tests as nextest terms, one for each test program."""
    programs = {}
    for crate, target, test, _ in listed:
        binary = {'lib': crate, 'bin': f'{crate}::bin/{crate}'}.get(target, f'{crate}::{target}')
        programs.setdefault(binary, []).append(f'test(={test})')
    return [f'(binary_id(={b}) & ({" | ".join(t)}))' for b, t in programs.items()]


def plan(meta, files, listed=()):
    root = os.path.realpath(meta['workspace_root'])
    folder = {p['name']: os.path.relpath(os.path.dirname(os.path.realpath(p['manifest_path'])), root)
              for p in meta['packages']}
    by_folder = {d: n for n, d in folder.items()}
    users = {n: set() for n in folder}  # users[x]: crates that depend on x (any kind)
    for p in meta['packages']:
        for d in p['dependencies']:
            target = None
            if d.get('path'):
                target = by_folder.get(os.path.relpath(os.path.realpath(d['path']), root))
            elif d['name'] in folder and d.get('source') is None:
                target = d['name']
            if target and target != p['name']:
                users[target].add(p['name'])

    def owner(path):
        best = None
        for d, n in by_folder.items():
            if d != '.' and (path == d or path.startswith(d + '/')):
                if best is None or len(d) > len(folder[best]):
                    best = n
        return best

    def reach(name):
        seen, todo = {name}, [name]
        while todo:
            for u in users[todo.pop()]:
                if u not in seen:
                    seen.add(u)
                    todo.append(u)
        return seen

    rdeps, package, whole, docs, lint = set(), set(), [], [], []
    for f in files:
        if f in WHOLE or f.startswith(WHOLE_DIRS):
            whole.append(f)
            continue
        crate = owner(f)
        if crate:
            if os.path.basename(f) == 'build.rs':
                whole.append(f + ' (build script)')
            else:
                rdeps.add(crate)
            continue
        if f.startswith('crates/'):
            whole.append(f + ' (in crates/, but in no crate)')
            continue
        hit = next((i for i in INPUTS if f == i[0] or (i[0].endswith('/') and f.startswith(i[0]))), None)
        if hit:
            for c in hit[1]:
                if c not in folder:
                    whole.append(f'{f} (read by {c}, not in the workspace)')
                else:
                    (rdeps if hit[2] == 'rdeps' else package).add(c)
        elif f.startswith(DOC_DIRS) or ('/' not in f and f.endswith('.md')):
            docs.append(f)
        elif f.startswith(NO_CRATE_DIRS) or f in NO_CRATE or os.path.basename(f).startswith('LICENSE'):
            lint.append(f)
        else:
            whole.append(f + ' (not known to this script)')
    for c in sorted(rdeps):
        if len(reach(c)) >= CORE_SHARE * len(folder):
            whole.append(f'{c} (a crate {len(reach(c))} of {len(folder)} crates depend on)')
    package -= rdeps
    changed = ' '.join(sorted(rdeps | package))
    if whole:
        why = ', '.join(whole[:4]) + (f' and {len(whole) - 4} more' if len(whole) > 4 else '')
        return {'mode': 'all', 'filter': '', 'changed': changed, 'why': why}
    listed = [t for t in listed if t[0] in folder]
    if rdeps or package:
        terms = [f'rdeps(={c})' for c in sorted(rdeps)] + [f'package(={c})' for c in sorted(package)]
        terms += source_filter(listed)  # all of them: the gate builds every test program anyway
        return {'mode': 'rdeps', 'filter': ' | '.join(terms), 'changed': changed, 'why': ''}
    readers = [t for t in listed if reads(t[3], lint)]
    if readers:
        return {'mode': 'rdeps', 'filter': ' | '.join(source_filter(readers)), 'changed': '', 'why': ''}
    return {'mode': 'lint' if lint else 'docs', 'filter': '', 'changed': '', 'why': ''}


def show(p):
    return ''.join(f'{k}={p[k]}\n' for k in ('mode', 'filter', 'changed', 'why'))


def selftest():
    # core <- a <- b, core <- c, d alone; core reaches 4 of 5 crates (80 %).
    def pkg(name, deps=(), kind=None):
        return {'name': name, 'manifest_path': f'/w/crates/{name}/Cargo.toml',
                'dependencies': [{'name': d, 'path': f'/w/crates/{d}', 'kind': kind} for d in deps]}
    meta = {'workspace_root': '/w', 'packages': [
        pkg('core'), pkg('a', ['core']), pkg('b', ['a']), pkg('c', ['core']), pkg('d'),
        pkg('ferris-idea-ui', ['a'])]}
    cases = [
        (['crates/a/src/lib.rs'], 'rdeps', 'rdeps(=a)'),
        (['crates/b/src/x.rs', 'crates/d/tests/t.rs'], 'rdeps', 'rdeps(=b) | rdeps(=d)'),
        (['crates/core/src/lib.rs'], 'all', ''),
        (['Cargo.lock'], 'all', ''),
        (['.config/nextest.toml'], 'all', ''),
        (['scripts/ci-server.sh'], 'all', ''),
        (['crates/d/build.rs'], 'all', ''),
        (['crates/zz/new.rs'], 'all', ''),
        (['weird/file'], 'all', ''),
        (['docs/x.md', 'README.md', 'roadmap.d/b.md'], 'docs', ''),
        (['scripts/janitor.sh', '.github/workflows/x.yml', 'docs/y.md'], 'lint', ''),
        (['web-try/page/app.js', 'web-try/engine/Cargo.lock', 'web-try/engine/build.rs'], 'lint', ''),
        (['web-try/README.md', 'crates/d/src/lib.rs'], 'rdeps', 'rdeps(=d)'),
        (['packaging/icons/a.svg'], 'rdeps', 'rdeps(=ferris-idea-ui)'),
        (['docs/design/assets/m.svg', 'crates/d/src/lib.rs'], 'rdeps', 'rdeps(=d) | package(=ferris-idea-ui)'),
        (['docs/formats/s.json'], 'all', ''),  # core is not in this workspace: placed nowhere
        ([], 'docs', ''),
    ]
    fails = []
    for files, mode, filt in cases:
        p = plan(meta, files)
        if p['mode'] != mode or p['filter'] != filt:
            fails.append(f'{files}: {p} (want mode={mode} filter={filt})')
    listed = [('d', 'it', 'scan::a', ['crates/*.rs']), ('d', 'it', 'scan::b', ['mobile/*.swift']),
              ('a', 'lib', 'tests::c', ['crates/b/*']), ('gone', 'it', 'x', ['crates/*'])]
    for files, mode, filt in [
        (['crates/b/src/x.rs'], 'rdeps', 'rdeps(=b) | (binary_id(=d::it) & (test(=scan::a) | '
                                         'test(=scan::b))) | (binary_id(=a) & (test(=tests::c)))'),
        (['mobile/ios/T.swift'], 'rdeps', '(binary_id(=d::it) & (test(=scan::b)))'),
        (['mobile/ios/T.md'], 'lint', ''),
        (['docs/x.md'], 'docs', ''),
    ]:
        p = plan(meta, files, listed)
        if p['mode'] != mode or p['filter'] != filt:
            fails.append(f'{files}: {p} (want mode={mode} filter={filt})')
    for f in fails:
        print('FAIL ' + f)
    print('ci-affected.py selftest: ' + ('ok' if not fails else f'{len(fails)} failed'))
    return 1 if fails else 0


def main(argv):
    if argv[:1] == ['selftest']:
        return selftest()
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    with open(argv[0], encoding='utf-8') as m:
        meta = json.load(m)
    with open(argv[1], encoding='utf-8') as f:
        files = [line.rstrip('\n') for line in f if line.strip()]
    sys.stdout.write(show(plan(meta, files, source_tests(meta['workspace_root']))))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
