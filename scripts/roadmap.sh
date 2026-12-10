#!/bin/sh
# Roadmap fragments (AGENTS.md rules 4 and 13, decision of 2026-11-26): a pull request writes what it
# changes in ROADMAP.md as `roadmap.d/<branch>.md` (or `<PR number>.md`) instead of editing the
# line of its item, which nearly every pull request did: on 2026-11-26 16 of 17 open pull requests
# conflicted in ROADMAP.md after a few merges. A fragment holds at most one line per item:
#
#   - [x] M10.2 — Beleg: SPEC-0361 v1, 14 Tests in `crates/capabilities` (#PR)
#   - [~] M6.13 — in Arbeit: Debug-Adapter auf dem Host über das Backend (#PR)
#   - M17.2 — zweiter Ausschnitt: Suche und Git (#PR)
#
# `[x]` ticks the item, `[~]` marks it as in progress, a line without a box only adds its text. The
# text is appended to the item's line in ROADMAP.md after "; ". `(#PR)` stands for the number of a
# numbered fragment, or of the squash commit on main that added a branch fragment, as in
# scripts/changelog.sh. Several fragments may each add a line for the same item (two pull requests
# advancing M19.4 each write their own fragment, never into the other's): assemble appends them in
# the order their fragments were added on HEAD, oldest first, each with its own number, and a `[~]`
# never takes back a tick.
#
# Usage:
#   scripts/roadmap.sh check      checks every fragment (scripts/check-docs.sh runs it): line format,
#                                 an item id that ROADMAP.md knows, each item once per fragment,
#                                 no `[~]` for an item that is ticked already
#   scripts/roadmap.sh assemble   applies every fragment to ROADMAP.md and deletes it: sets the box,
#                                 appends the text, and raises a milestone's "erfüllt: N" where N is
#                                 a plain count (a whole number equal to its ticked items before, at
#                                 least one, weight not 0); weighted values stay the coordinator's. Run after merges and at the
#                                 daily version cut, next to changelog.sh and traceability.sh assemble
#   scripts/roadmap.sh selftest   runs the script's own tests in a temporary folder
set -eu
cd "$(dirname "$0")/.."
exec python3 -I - "$@" <<'PY'
import pathlib, re, shutil, subprocess, sys, tempfile

NAME = re.compile(r'^(?:[1-9][0-9]*|[a-z0-9][a-z0-9._-]*)$')
FRAGMENT_LINE = re.compile(r'^- (?:\[([x~])\] )?(M[0-9]+(?:\.[0-9]+)+) — (\S.*)$')
ITEM = re.compile(r'^- \[([ x~])\] (?:[^*\s]+ )*\*\*(M[0-9]+(?:\.[0-9]+)+)[ *]')
MILESTONE = re.compile(r'^## (M[0-9]+) .*· Gewicht ([0-9]+(?:,[0-9]+)?) · erfüllt: ([0-9]+(?:,[0-9]+)?)\s*$')
SQUASH = re.compile(r'\(#([1-9][0-9]*)\)\s*$')


def fragments(root):
    folder = root / 'roadmap.d'
    if not folder.is_dir():
        return []
    files = [p for p in folder.iterdir() if p.name != 'README.md']
    return sorted(files, key=lambda p: (not p.stem.isdigit(), int(p.stem) if p.stem.isdigit() else 0, p.name))


def items(lines):
    """{item id: [line indexes]} of ROADMAP.md."""
    found = {}
    for i, line in enumerate(lines):
        m = ITEM.match(line)
        if m:
            found.setdefault(m.group(2), []).append(i)
    return found


def parse(path):
    """The lines of a fragment as [(box or None, item, text, where)], and the problems."""
    if path.is_dir():
        return [], [f'{path}: roadmap.d holds files only']
    if path.suffix != '.md' or not NAME.match(path.stem):
        return [], [f'{path}: name it <branch>.md, or <PR number>.md']
    entries, problems = [], []
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        where = f'{path}:{n}'
        if not line.strip():
            continue
        m = FRAGMENT_LINE.match(line.rstrip())
        if not m:
            problems.append(f'{where}: a line is "- [x] M10.2 — <evidence>", "- [~] M10.2 — <text>" '
                            f'or "- M10.2 — <text>"')
            continue
        entries.append((m.group(1), m.group(2), m.group(3), where))
    if not entries and not problems:
        problems.append(f'{path}: no line in it')
    return entries, problems


def check(root):
    lines = (root / 'ROADMAP.md').read_text(encoding='utf-8').splitlines()
    known = items(lines)
    problems = []
    for path in fragments(root):
        entries, p = parse(path)
        problems += p
        seen = {}
        for box, item, _text, where in entries:
            if item not in known:
                problems.append(f'{where}: ROADMAP.md has no item {item}')
                continue
            if len(known[item]) > 1:
                problems.append(f'{where}: ROADMAP.md has item {item} {len(known[item])} times')
            if item in seen:
                problems.append(f'{where}: item {item} again (first at {seen[item]}); one line per item and fragment')
            else:
                seen[item] = where
            if box == '~' and ITEM.match(lines[known[item][0]]).group(1) == 'x':
                problems.append(f'{where}: {item} is ticked already; "[~]" would take the tick back')
    return problems


def added(root):
    """{fragment name: (position, subject)} of the newest commit on HEAD that added the fragment;
    a higher position is a later commit. Empty outside a git repository."""
    try:
        out = subprocess.run(['git', 'log', '--topo-order', '--reverse', '--diff-filter=A', '--name-only',
                              '--format=%x00%s', 'HEAD', '--', 'roadmap.d'],
                             cwd=root, capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return {}
    found = {}
    for position, commit in enumerate(out.split('\0')[1:]):
        subject, _, names = commit.partition('\n')
        for name in names.split():
            if name.startswith('roadmap.d/'):
                found[name[len('roadmap.d/'):]] = (position, subject)
    return found


def merge_order(files, commits):
    """The fragments in the order their commits landed, oldest first; fragments no commit on HEAD
    added (not committed yet) follow in name order, numbered ones first."""
    late = len(commits) and max(position for position, _ in commits.values()) + 1
    return sorted(files, key=lambda p: commits.get(p.name, (late, ''))[0])


def apply(lines, box, item, text):
    """Sets the box of `item` and appends `text` to its line, in place."""
    i = items(lines)[item][0]
    line = lines[i]
    if box and not (box == '~' and line[3] == 'x'):
        line = line[:3] + box + line[4:]
    if text not in line:
        line = line.rstrip() + '; ' + text
    lines[i] = line


def ticked_per_milestone(lines):
    """{line index of a milestone heading: number of ticked items under it}."""
    counts, heading = {}, None
    for i, line in enumerate(lines):
        if line.startswith('## '):
            heading = i if MILESTONE.match(line) else None
            if heading is not None:
                counts[heading] = 0
        elif heading is not None and line.startswith('- [x] '):
            counts[heading] += 1
    return counts


def assemble(root):
    problems = check(root)
    if problems:
        return problems
    commits = added(root)
    files = merge_order(fragments(root), commits)
    numbers, missing = {}, []
    for p in files:
        squash = SQUASH.search(commits[p.name][1]) if p.name in commits else None
        numbers[p] = p.stem if p.stem.isdigit() else squash.group(1) if squash else None
        if numbers[p] is None and '#PR' in p.read_text(encoding='utf-8'):
            missing.append(f'{p}: writes "#PR" but no squash commit "… (#N)" on this branch added it')
    if missing:
        return missing
    target = root / 'ROADMAP.md'
    text = target.read_text(encoding='utf-8')
    lines = text.splitlines()
    before = ticked_per_milestone(lines)
    applied = 0
    for p in files:
        for box, item, line_text, _where in parse(p)[0]:
            if numbers[p] is not None:
                line_text = line_text.replace('#PR', f'#{numbers[p]}')
            apply(lines, box, item, line_text)
            applied += 1
    after = ticked_per_milestone(lines)
    for i, count in before.items():
        # A plain count: a whole number equal to the ticked items, at least one of them. Weight 0
        # means a weighted value (always 0, as in M8 with ticked items), and "erfüllt: 0" under no
        # ticked item cannot tell a count from a weight; both stay as they are.
        m = MILESTONE.match(lines[i])
        weight, value = m.group(2), m.group(3)
        plain = weight != '0' and ',' not in value and count > 0 and int(value) == count
        if plain and after[i] != count:
            lines[i] = lines[i][:m.start(3)] + str(after[i]) + lines[i][m.end(3):]
    target.write_text('\n'.join(lines) + ('\n' if text.endswith('\n') else ''), encoding='utf-8')
    for p in files:
        p.unlink()
    print(f'{applied} line(s) from {len(files)} fragment(s) applied to ROADMAP.md')
    return []


ROADMAP = """# ROADMAP

**Stand:** header stays

## M1 · Eins · Gewicht 2 · erfüllt: 1,8
- [x] **M1.1 Done** — Beleg: a
- [ ] **M1.2 Open** — geplant
## M2 · Zwei · Gewicht 3 · erfüllt: 1
- [x] **M2.1 Done** — Beleg: b
- [ ] ⚙ **M2.2 Open with mark** — geplant
- [~] **M2.3 Running** — in Arbeit
  - Stand: sub line
- [ ] **M2.10 Ten** — geplant
## M3 · Drei · Gewicht 0 · erfüllt: 1
- [x] **M3.1 Done** — Beleg: c
- [ ] **M3.2 Open** — geplant
## M4 · Vier · Gewicht 2 · erfüllt: 0
- [ ] **M4.2 Open** — geplant
## Bewusst nicht im Umfang
- [ ] **M9.9 Not a milestone section** — x
"""


def selftest():
    tmp = pathlib.Path(tempfile.mkdtemp())
    try:
        (tmp / 'ROADMAP.md').write_text(ROADMAP, encoding='utf-8')
        frag = tmp / 'roadmap.d'
        frag.mkdir()
        (frag / 'README.md').write_text('- [x] M77.1 — example, ignored\n')
        assert check(tmp) == [], check(tmp)
        (frag / '12.md').write_text('- [x] M2.2 — Beleg: 3 Tests (#PR)\n\n- M2.3 — zweiter Teil (#PR)\n')
        (frag / 'some-branch.md').write_text('- [x] M3.2 — Beleg: d\n- [x] M1.2 — Beleg: e\n- [x] M4.2 — f\n')
        assert check(tmp) == [], check(tmp)
        (frag / 'bad.md').write_text('- [x] M4.1 — no such item\n- M2.10 — x\n- [x] M2.10 — again\n'
                                     '- [~] M1.1 — back\n'
                                     'text\n- [y] M2.10 — box\n- [x] M2 — milestone\n- [x] M2.10 —\n')
        p = check(tmp)
        assert any('has no item M4.1' in x for x in p), p
        assert any('item M2.10 again' in x for x in p), p
        assert not any('M2.2' in x for x in p), 'a line of another fragment counted as a repeat'
        assert any('take the tick back' in x for x in p), p
        assert sum('a line is' in x for x in p) == 4, p
        (frag / 'bad.md').write_text('')
        assert any('no line in it' in x for x in check(tmp)), check(tmp)
        (frag / 'bad.md').unlink()
        # Another fragment may add its own line for an item one fragment names already.
        (frag / 'other-branch.md').write_text('- M2.2 — zweiter Beitrag\n')
        assert check(tmp) == [], check(tmp)
        (frag / 'other-branch.md').unlink()
        (frag / 'Bad Name.md').write_text('- M2.3 — x\n')
        assert any('name it' in x for x in check(tmp)), check(tmp)
        (frag / 'Bad Name.md').unlink()
        # A branch fragment with "#PR" and no squash commit (no git repository here) is refused.
        (frag / 'needs-number.md').write_text('- M2.10 — x (#PR)\n')
        assert any('no squash commit' in x for x in assemble(tmp)), 'missing number not refused'
        (frag / 'needs-number.md').unlink()
        assert assemble(tmp) == []
        got = (tmp / 'ROADMAP.md').read_text(encoding='utf-8').splitlines()
        assert '- [x] ⚙ **M2.2 Open with mark** — geplant; Beleg: 3 Tests (#12)' in got, got
        assert '- [~] **M2.3 Running** — in Arbeit; zweiter Teil (#12)' in got, got
        assert '- [x] **M3.2 Open** — geplant; Beleg: d' in got, got
        assert '- [x] **M1.2 Open** — geplant; Beleg: e' in got, got
        assert '- [ ] **M2.10 Ten** — geplant' in got, got
        assert '## M1 · Eins · Gewicht 2 · erfüllt: 1,8' in got, 'a weighted value changed'
        assert '## M2 · Zwei · Gewicht 3 · erfüllt: 2' in got, 'a plain count was not raised'
        assert '## M3 · Drei · Gewicht 0 · erfüllt: 1' in got, 'a value under weight 0 changed'
        assert '## M4 · Vier · Gewicht 2 · erfüllt: 0' in got, 'a zero under no ticked item changed'
        assert '**Stand:** header stays' in got
        assert sorted(p.name for p in frag.iterdir()) == ['README.md']
        # Applying the same text again does not repeat it.
        (frag / '13.md').write_text('- [x] M3.2 — Beleg: d\n')
        assert assemble(tmp) == []
        assert '- [x] **M3.2 Open** — geplant; Beleg: d' in (tmp / 'ROADMAP.md').read_text(encoding='utf-8')
    finally:
        shutil.rmtree(tmp)
    merge_order_selftest()
    print('selftest: ok')


def merge_order_selftest():
    """Several fragments for one item, in a git repository: appended in the order their commits
    landed, each with the number of its own squash commit."""
    tmp = pathlib.Path(tempfile.mkdtemp())
    env = {'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_CONFIG_NOSYSTEM': '1', 'HOME': str(tmp),
           'GIT_AUTHOR_NAME': 't', 'GIT_AUTHOR_EMAIL': 't@example.invalid',
           'GIT_COMMITTER_NAME': 't', 'GIT_COMMITTER_EMAIL': 't@example.invalid',
           'PATH': '/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin'}

    def git(*args):
        subprocess.run(['git', '-c', 'core.hooksPath=/dev/null', '-c', 'commit.gpgsign=false', *args],
                       cwd=tmp, env=env, capture_output=True, check=True)

    def commit(name, body, subject):
        (tmp / 'roadmap.d' / name).write_text(body, encoding='utf-8')
        git('add', '-A')
        git('commit', '-q', '-m', subject)

    try:
        (tmp / 'ROADMAP.md').write_text(ROADMAP, encoding='utf-8')
        (tmp / 'roadmap.d').mkdir()
        git('init', '-q')
        commit('README.md', 'x\n', 'start')
        # Names sort against the merge order, so name order would give the wrong result.
        commit('zz-first.md', '- [x] M2.10 — Beleg: eins (#PR)\n', 'first (#30)')
        commit('aa-second.md', '- [~] M2.10 — zwei (#PR)\n- M2.3 — drei (#PR)\n', 'second (#31)')
        commit('mm-third.md', '- M2.10 — fünf\n', 'third, no number')
        (tmp / 'roadmap.d' / '7.md').write_text('- M2.10 — vier (#PR)\n', encoding='utf-8')
        assert check(tmp) == [], check(tmp)
        assert assemble(tmp) == []
        got = (tmp / 'ROADMAP.md').read_text(encoding='utf-8').splitlines()
        want = '- [x] **M2.10 Ten** — geplant; Beleg: eins (#30); zwei (#31); fünf; vier (#7)'
        assert want in got, got
        assert '- [~] **M2.3 Running** — in Arbeit; drei (#31)' in got, got
        assert '## M2 · Zwei · Gewicht 3 · erfüllt: 2' in got, got
        assert sorted(p.name for p in (tmp / 'roadmap.d').iterdir()) == ['README.md']
    finally:
        shutil.rmtree(tmp)


cmd = sys.argv[1] if len(sys.argv) > 1 else ''
root = pathlib.Path('.')
if cmd == 'check':
    problems = check(root)
elif cmd == 'assemble':
    problems = assemble(root)
elif cmd == 'selftest':
    selftest()
    problems = []
else:
    print('usage: scripts/roadmap.sh check|assemble|selftest', file=sys.stderr)
    sys.exit(2)
for p in problems:
    print(p, file=sys.stderr)
if cmd == 'check' and not problems:
    print(f'roadmap fragments: ok ({len(fragments(root))} fragment(s))')
sys.exit(1 if problems else 0)
PY
