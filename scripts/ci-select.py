#!/usr/bin/env python3
"""Which crates a change has to test (ADR-0030): shared by scripts/check-pr.sh and the build server's CI.

    ci-select.py METADATA FILES PLAN [--full] [--changed-only] [--base REF --merge-base SHA]
                 [--locks OLD NEW] [--quiet]

METADATA is the output of `cargo metadata --format-version 1 --no-deps` of the tree under test,
FILES the changed paths (one per line), PLAN the file this writes:

    mode=full|crates|lint|docs
    crates=<affected crates, space-separated>
    doc_crates=<the affected crates that have a library, for the doctests>
    source_tests=<CRATE/TARGET/TEST of the listed tests that read a changed file, outside these crates>
    total=<number of workspace crates>
    why=<why the whole workspace is tested, or nothing>

A file belongs to the crate whose folder is its longest prefix; every workspace crate that depends
on a changed crate, directly or through others, is affected too (normal and build dependencies are
followed all the way; a crate that only has a dev-dependency on an affected crate is added itself).
The whole workspace is tested when the change touches the root Cargo.toml or Cargo.lock, the
toolchain, .cargo/, .config/ (the test runner's settings), vendor/, a build script, the shared
tests/ folder, or a file this script cannot place. Documents only (docs/, changelog.d/, roadmap.d/, Markdown in
the root): mode docs. Files no crate builds from or reads (scripts/, .github/, …): mode lint (format
and lints, no tests).

source_tests: tests that read the sources of crates they do not depend on (SOURCE_TESTS), so no
dependency selects them. Named are those with a changed file among the ones they read and whose crate
is not tested anyway; none for documents only and for the whole workspace.

With --locks OLD NEW (Cargo.lock of the base and of the tree under test), a change of Cargo.lock no
longer tests the whole workspace: the packages whose entry differs (added, removed, another version,
checksum or resolved dependency) are found, and every workspace crate that reaches one of them in
either lock file, through any dependency (normal, build or dev; Cargo.lock lists them all), counts as
changed. A lock file this script cannot read, or a dependency it cannot resolve, tests the whole
workspace. Like a change of a crate's own Cargo.toml, a different feature set that only feature
unification carries to a crate outside the closure is left to the full runs of main.
"""
import json
import os
import re
import sys

args = sys.argv[1:]
if len(args) < 3:
    sys.exit(__doc__)
meta_path, files_path, plan_path = args[:3]
opts = args[3:]
forced = '--full' in opts
changed_only = '--changed-only' in opts
quiet = '--quiet' in opts
base = opts[opts.index('--base') + 1] if '--base' in opts else 'origin/main'
merge_base = opts[opts.index('--merge-base') + 1] if '--merge-base' in opts else ''
locks = opts[opts.index('--locks') + 1:opts.index('--locks') + 3] if '--locks' in opts else []
if '--locks' in opts and len(locks) != 2:
    sys.exit('--locks needs two files: the Cargo.lock of the base and of the tree under test')

meta = json.load(open(meta_path, encoding='utf-8'))
files = [line.rstrip('\n') for line in open(files_path, encoding='utf-8') if line.strip()]
root = os.path.realpath(meta['workspace_root'])

# Workspace crates: name -> folder relative to the root; folder -> name.
folder = {p['name']: os.path.relpath(os.path.dirname(os.path.realpath(p['manifest_path'])), root)
          for p in meta['packages']}
by_folder = {d: n for n, d in folder.items()}
has_lib = {p['name'] for p in meta['packages']
           if any(k in ('lib', 'rlib', 'proc-macro') for t in p['targets'] for k in t['kind'])}
# users[x] = workspace crates that build against x (normal or build dependency); dev_users[x] =
# crates whose tests alone use x. A path dependency is matched by its folder (it may be renamed),
# anything else by its name.
users = {n: set() for n in folder}
dev_users = {n: set() for n in folder}
for p in meta['packages']:
    for d in p['dependencies']:
        target = None
        if d.get('path'):
            target = by_folder.get(os.path.relpath(os.path.realpath(d['path']), root))
        elif d['name'] in folder and d.get('source') is None:
            target = d['name']
        if target and target != p['name']:
            (dev_users if d.get('kind') == 'dev' else users)[target].add(p['name'])


def owner(path):
    """The crate whose folder is the longest prefix of the path, or None."""
    best = None
    for d, n in by_folder.items():
        if d != '.' and (path == d or path.startswith(d + '/')):
            if best is None or len(d) > len(folder[best]):
                best = n
    return best


# Files outside the crates that crates read (include_bytes!/include_str! or tests that open them):
# (prefix, crates, dependents too?). Dependents are added when the file is compiled into the crate.
# Not followed: every Markdown file below docs/ is read by one test of ferris-idea-languages (the
# formatter keeps their text); a change of documents alone is checked by the documents check, and
# the full runs of main find a break there.
INPUTS = [
    ('packaging/', ('ferris-idea-ui',), True),                       # icons and desktop entry, built into ui
    ('docs/formats/', ('ferris-idea-core', 'ferris-idea-ui'), False),   # published schemas, compared by tests
    ('scripts/bundle-macos.sh', ('ferris-idea-formats',), False),    # read by a formats test
]
# Root files and folders that force the whole workspace.
WHOLE = ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'rust-toolchain', 'clippy.toml',
         '.clippy.toml', 'rustfmt.toml', '.rustfmt.toml')
WHOLE_DIRS = ('.cargo/', '.config/', 'tests/', 'vendor/')
# Paths no workspace crate builds from or reads (fuzz/, mobile/ and web-try/ are outside the
# workspace; what web-try/ is built from is checked in the gate by scripts/ci-web-try.py).
NO_CRATE_DIRS = ('scripts/', '.github/', '.claude/', 'fuzz/', 'mobile/', 'web-try/')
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


class LockError(Exception):
    pass


def read_lock(path):
    """The [[package]] entries of a Cargo.lock: {(name, version, source): (checksum, dependencies)},
    each dependency resolved to its key. Raises LockError for anything it cannot place."""
    entries, cur, in_deps, section = [], None, False, None
    for raw in open(path, encoding='utf-8'):
        line = raw.strip()
        if in_deps:
            if line == ']':
                in_deps = False
            elif line.startswith('"') and line.endswith('",'):
                cur['dependencies'].append(line[1:-2])
            elif line.startswith('"') and line.endswith('"'):
                cur['dependencies'].append(line[1:-1])
            else:
                raise LockError(f'{path}: unexpected line in dependencies: {line!r}')
            continue
        if line == '[[package]]':
            cur = {'dependencies': []}
            entries.append(cur)
            section = 'package'
        elif line in ('[[patch.unused]]', '[metadata]'):
            cur, section = None, 'other'  # not packages built
        elif line.startswith('['):
            raise LockError(f'{path}: unknown section {line!r}')
        elif not line or line.startswith('#') or section == 'other':
            continue
        elif section is None:
            if not (line.startswith('version = ') and line[len('version = '):].isdigit()):
                raise LockError(f'{path}: unexpected line before the packages: {line!r}')
        elif line.startswith('dependencies = ['):
            rest = line[len('dependencies = ['):].strip()
            if rest == ']':
                continue
            if rest:
                raise LockError(f'{path}: dependencies on one line: {line!r}')
            in_deps = True
        elif ' = "' in line and line.endswith('"'):
            k, v = line.split(' = "', 1)
            cur[k] = v[:-1]
        else:
            raise LockError(f'{path}: unexpected line: {line!r}')
    if in_deps:
        raise LockError(f'{path}: dependencies not closed')
    if not entries:
        raise LockError(f'{path}: no packages')
    by_name = {}
    for e in entries:
        if 'name' not in e or 'version' not in e:
            raise LockError(f'{path}: a package without name or version')
        e['key'] = (e['name'], e['version'], e.get('source'))
        by_name.setdefault(e['name'], []).append(e['key'])
    packages = {}
    for e in entries:
        deps = []
        for d in e['dependencies']:
            parts = d.split(' ', 2)
            cands = by_name.get(parts[0], [])
            if len(parts) > 1:
                cands = [k for k in cands if k[1] == parts[1]]
            if len(parts) > 2:
                cands = [k for k in cands if f'({k[2]})' == parts[2]]
            if len(cands) != 1:
                raise LockError(f'{path}: dependency {d!r} of {e["name"]} resolves to {len(cands)} packages')
            deps.append(cands[0])
        if e['key'] in packages:
            raise LockError(f'{path}: {e["name"]} {e["version"]} twice')
        packages[e['key']] = (e.get('checksum'), tuple(sorted(deps, key=str)))
    return packages


def lock_reach(old_path, new_path):
    """(packages whose entry differs, workspace crates that reach one of them in either lock)."""
    old, new = read_lock(old_path), read_lock(new_path)
    differ = {k for k in set(old) | set(new) if old.get(k) != new.get(k)}
    hit = set()
    for packages in (old, new):
        # Reverse search from the differing packages: everything that depends on one, transitively.
        users_of = {}
        for k, (_, deps) in packages.items():
            for d in deps:
                users_of.setdefault(d, set()).add(k)
        seen, todo = set(), [k for k in differ if k in packages]
        while todo:
            k = todo.pop()
            if k in seen:
                continue
            seen.add(k)
            todo.extend(users_of.get(k, ()))
        hit |= {k[0] for k in seen if k[2] is None and k[0] in folder}
    return differ, hit


changed, direct_only, whole, docs, no_crate = set(), set(), [], [], []
lock_note = ''
for f in files:
    name = os.path.basename(f)
    if f == 'Cargo.lock' and locks:
        try:
            differ, hit = lock_reach(*locks)
        except (OSError, UnicodeDecodeError, LockError) as e:
            whole.append(f'Cargo.lock (not read: {e})')
            continue
        changed |= hit
        if not hit:
            no_crate.append(f)  # format and lints at least, never the documents check alone
        lock_note = (f'Cargo.lock: {len(differ)} package(s) differ, reaching {len(hit)} workspace '
                     f'crate(s): {" ".join(sorted(hit)) or "(none)"}')
        continue
    if f in WHOLE or f.startswith(WHOLE_DIRS):
        whole.append(f)
        continue
    crate = owner(f)
    if crate:
        if name == 'build.rs':
            whole.append(f + ' (build script)')
        else:
            changed.add(crate)
        continue
    if f.startswith('crates/'):
        whole.append(f + ' (in crates/, but in no crate)')
        continue
    for prefix, crates, with_users in INPUTS:
        if f == prefix or (prefix.endswith('/') and f.startswith(prefix)):
            for crate in crates:
                if crate not in folder:
                    whole.append(f + f' (read by {crate}, which is not in the workspace)')
                elif with_users:
                    changed.add(crate)
                else:
                    direct_only.add(crate)
            break
    else:
        if f.startswith(('docs/', 'changelog.d/', 'roadmap.d/')) or ('/' not in f and f.endswith('.md')):
            docs.append(f)
        elif f.startswith(NO_CRATE_DIRS) or f in NO_CRATE or name.startswith('LICENSE'):
            no_crate.append(f)
        else:
            whole.append(f + ' (not known to this script)')

affected, todo = set(changed), list(changed)
while todo:
    for u in users[todo.pop()]:
        if u not in affected:
            affected.add(u)
            todo.append(u)
# A dev-dependency changes the tests of the crate that declares it, not what that crate gives to
# others: such a crate is tested, its own dependents are not added because of it.
for c in list(affected):
    affected |= dev_users[c]
affected |= direct_only

why = ''
if forced:
    mode, why = 'full', '--full'
elif changed_only:
    # The author's quick check: the changed crates alone; what depends on them, and a change this
    # script cannot place, is left to the server's check of the merge result.
    affected = set(changed) | direct_only
    mode = 'crates' if affected else ('lint' if (whole or no_crate) else 'docs')
elif whole:
    mode, why = 'full', ', '.join(whole[:4]) + (f' and {len(whole) - 4} more' if len(whole) > 4 else '')
elif affected:
    mode, why = ('full', 'every crate is affected') if affected == set(folder) else ('crates', '')
elif no_crate:
    mode = 'lint'
else:
    mode = 'docs'
shown = set(affected)
if mode == 'full':
    affected = set(folder)

readers = [] if mode in ('docs', 'full') else [
    '/'.join(t[:3]) for t in source_tests(root)
    if t[0] in folder and t[0] not in affected and reads(t[3], files)]


def names(s):
    return ' '.join(sorted(s)) if s else '(none)'


def some(paths):
    return ', '.join(paths[:4]) + (f' and {len(paths) - 4} more' if len(paths) > 4 else '')


if not quiet:
    print(f'base: {base} (merge base {merge_base[:9]}), {len(files)} changed file(s)')
    if lock_note:
        print(lock_note)
    print(f'changed crates: {names(changed)}')
    if direct_only - changed:
        print(f'crates that read a changed file outside crates/: {names(direct_only - changed)}')
    print(f'affected crates ({len(shown)} of {len(folder)}): {names(shown)}')
    print(f'whole workspace: yes ({why})' if mode == 'full' else 'whole workspace: no')
    if no_crate:
        print(f'files no crate is tested for: {some(no_crate)}')
    if readers:
        print(f'tests that read a changed file of another crate: {len(readers)}')
    if mode == 'docs':
        if not files:
            print('nothing differs from the merge base: documents check only')
        else:
            print('documents only: documents check only')
    elif mode == 'lint':
        print('no crate is affected: format, lints and documents check only')
with open(plan_path, 'w', encoding='utf-8') as out:
    out.write(f'mode={mode}\n')
    out.write('crates=' + ' '.join(sorted(affected)) + '\n')
    out.write('doc_crates=' + ' '.join(sorted(affected & has_lib)) + '\n')
    out.write('source_tests=' + ' '.join(readers) + '\n')
    out.write(f'total={len(folder)}\n')
    out.write(f'why={why}\n')
