#!/usr/bin/env python3
"""Reads the quarantine list (ADR-0030 decision 11): .config/quarantine.toml, or the former
scripts/ci-quarantine.txt (four tab-separated fields), which serves the old server CI until the
switch-over to the lanes (docs/ops/CI_SERVER.md).

    ci-quarantine.py check [LIST]            exit 1 with the faulty entries
    ci-quarantine.py filter [LIST]           print the entries as one nextest filter, `(a) | (b)`, or nothing
    ci-quarantine.py count [LIST]            print the number of entries
    ci-quarantine.py expired [LIST] [--today YYYY-MM-DD]
                                             print the entries whose `expires` is today or earlier;
                                             exit 1 when there are any (the nightly run fails on them)
    ci-quarantine.py selftest                check this script on its own examples

LIST defaults to .config/quarantine.toml of the repository this script lies in. A LIST ending in
.txt is read in the former format (no expiry). The server CI passes the list of the tree under test
to its own installed copy of this script.

An entry of the TOML file is a `[[quarantine]]` table with the string fields filter, reason, issue
(#N), entered and expires (YYYY-MM-DD, at most 14 days after entered). Only that subset of TOML is
read (comments, the table header, `key = 'value'` or `key = "value"` on one line); anything else is
an error, so a typo never empties the quarantine silently.
"""
import datetime
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
DEFAULT = HERE.parent / '.config' / 'quarantine.toml'
FIELDS = ('filter', 'reason', 'issue', 'entered', 'expires')
MAX_DAYS = 14


def parse_toml(text, name):
    """The entries of the quarantine TOML subset as dicts with their line, and the errors."""
    entries, errors, cur = [], [], None
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith('#'):
            continue
        if line == '[[quarantine]]':
            cur = {'_line': n}
            entries.append(cur)
            continue
        m = re.fullmatch(r"([a-z]+)\s*=\s*('([^'\n]*)'|\"([^\"\\\n]*)\")\s*(#.*)?", line)
        if not m:
            errors.append(f'{name}:{n}: not a `key = \'value\'` line or a [[quarantine]] header')
            continue
        if cur is None:
            errors.append(f'{name}:{n}: a field before the first [[quarantine]]')
            continue
        key = m.group(1)
        value = m.group(3) if m.group(3) is not None else m.group(4)
        if key not in FIELDS:
            errors.append(f'{name}:{n}: unknown field {key}')
        elif key in cur:
            errors.append(f'{name}:{n}: {key} given twice')
        else:
            cur[key] = value
    return entries, errors


def date(s):
    try:
        return datetime.date.fromisoformat(s) if re.fullmatch(r'\d{4}-\d{2}-\d{2}', s) else None
    except ValueError:
        return None


def problems_of(e):
    out = [f'no {k}' for k in FIELDS if k not in e]
    if out:
        return out
    if not e['filter'].strip():
        out.append('empty filter')
    if any(c in e['filter'] for c in '\'"`$'):
        out.append('filter has a quote, backquote or $')
    if len(e['reason'].strip()) < 10:
        out.append('no reason (at least a few words)')
    if not re.fullmatch(r'#\d+', e['issue']):
        out.append('issue is not #N')
    entered, expires = date(e['entered']), date(e['expires'])
    if entered is None:
        out.append('entered is not a date YYYY-MM-DD')
    if expires is None:
        out.append('expires is not a date YYYY-MM-DD')
    if entered and expires and not 0 < (expires - entered).days <= MAX_DAYS:
        out.append(f'expires must be 1 to {MAX_DAYS} days after entered')
    return out


def read_txt(path):
    entries, errors = [], []
    for n, line in enumerate(path.read_text(encoding='utf-8').splitlines(), 1):
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        f = [x.strip() for x in line.split('\t')]
        if len(f) != 4:
            errors.append(f'{path.name}:{n}: {len(f)} tab-separated fields instead of 4')
            continue
        e = {'_line': n, 'filter': f[0], 'reason': f[1], 'entered': f[2], 'issue': f[3]}
        bad = [p for p in problems_of({**e, 'expires': '9999-12-31'}) if not p.startswith('expires')]
        if bad:
            errors.append(f'{path.name}:{n}: ' + '; '.join(bad))
        else:
            entries.append(e)
    return entries, errors


def load(path):
    """(good entries, error lines) of the list at `path`; a missing list has no entries."""
    path = pathlib.Path(path)
    if not path.exists():
        return [], []
    if path.suffix == '.txt':
        return read_txt(path)
    entries, errors = parse_toml(path.read_text(encoding='utf-8'), path.name)
    good = []
    for e in entries:
        bad = problems_of(e)
        if bad:
            errors.append(f'{path.name}:{e["_line"]}: ' + '; '.join(bad))
        else:
            good.append(e)
    return good, errors


def run(argv, out=sys.stdout, err=sys.stderr):
    what = argv[0] if argv else ''
    rest = [a for a in argv[1:] if not a.startswith('--')]
    today = datetime.date.today()
    if '--today' in argv:
        today = date(argv[argv.index('--today') + 1]) or today
        rest = [a for a in rest if a != argv[argv.index('--today') + 1]]
    path = rest[0] if rest else DEFAULT
    good, bad = load(path)
    for b in bad:
        print(b, file=err)
    if what == 'check':
        return 1 if bad else 0
    if what == 'filter':
        if bad:
            return 1
        print(' | '.join(f'({e["filter"]})' for e in good), file=out)
        return 0
    if what == 'count':
        print(len(good), file=out)
        return 1 if bad else 0
    if what == 'expired':
        gone = [e for e in good if 'expires' in e and date(e['expires']) <= today]
        for e in gone:
            print(f'expired {e["expires"]}: {e["filter"]} ({e["issue"]})', file=out)
        return 1 if gone or bad else 0
    print(__doc__, file=err)
    return 2


def selftest():
    import io
    import tempfile
    fails = []
    good = ("# c\n[[quarantine]]\nfilter = 'test(=a)'\nreason = 'fails under load twice'\n"
            "issue = '#1'\nentered = '2026-12-01'\nexpires = '2026-12-15'\n\n[[quarantine]]\n"
            "filter = \"test(=b)\"  # trailing\nreason = 'jdtls answers late on the server'\n"
            "issue = '#2'\nentered = '2026-12-01'\nexpires = '2026-12-05'\n")
    cases = [
        ('good file passes', good, ['check'], 0, ''),
        ('filter joins entries', good, ['filter'], 0, '(test(=a)) | (test(=b))\n'),
        ('count', good, ['count'], 0, '2\n'),
        ('nothing expired before', good, ['expired', '--today', '2026-12-04'], 0, ''),
        ('expired on its day', good, ['expired', '--today', '2026-12-05'], 1,
         'expired 2026-12-05: test(=b) (#2)\n'),
        ('more than 14 days', good.replace('2026-12-15', '2026-12-16'), ['check'], 1, ''),
        ('missing field', good.replace("issue = '#1'\n", ''), ['check'], 1, ''),
        ('unknown line', good + 'oops\n', ['check'], 1, ''),
        ('quote in filter', good.replace("test(=a)", 'test(=a"x)'), ['check'], 1, ''),
        ('empty list', '# nothing\n', ['filter'], 0, '\n'),
    ]
    with tempfile.TemporaryDirectory() as d:
        for name, text, args, rc, want in cases:
            p = pathlib.Path(d) / 'quarantine.toml'
            p.write_text(text, encoding='utf-8')
            o, e = io.StringIO(), io.StringIO()
            got = run([args[0], str(p)] + args[1:], o, e)
            if got != rc or (want and o.getvalue() != want):
                fails.append(f'{name}: exit {got} (want {rc}), out {o.getvalue()!r}, err {e.getvalue()!r}')
        txt = pathlib.Path(d) / 'ci-quarantine.txt'
        txt.write_text('# c\ntest(=x)\tfails under load twice\t2026-11-30\t#3\n', encoding='utf-8')
        o = io.StringIO()
        if run(['filter', str(txt)], o, io.StringIO()) != 0 or o.getvalue() != '(test(=x))\n':
            fails.append(f'former .txt list: {o.getvalue()!r}')
    for f in fails:
        print('FAIL ' + f)
    print('ci-quarantine.py selftest: ' + ('ok' if not fails else f'{len(fails)} failed'))
    return 1 if fails else 0


if __name__ == '__main__':
    if sys.argv[1:2] == ['selftest']:
        sys.exit(selftest())
    sys.exit(run(sys.argv[1:]))
