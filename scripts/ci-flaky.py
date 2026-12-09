#!/usr/bin/env python3
"""Flaky tests of a server CI run (ADR-0030, decision 16): read from nextest's JUnit report.

    ci-flaky.py JUNIT DB SHA REF [--now EPOCH] [--days 7] [--times 3] [--failed-out FILE]
                [--flaky-out FILE] [--quarantine LIST]

With `retries = 1` in the `ci` profile a test that fails and then passes on its retry does not fail
the run; nextest writes it to the JUnit report as a test case with a `flakyFailure` and without a
`failure`. A profile with `flaky-result = "fail"` (the lanes' `nightly`) fails the run for it: nextest
writes the test case with a `failure` of type `flaky failure` and its failed tries as `flakyFailure`.
Such a test is flaky and red at once: it is recorded and reported like every flaky test, and it still
counts in `failed=` and goes to --failed-out, so the run stays red. This script appends every flaky
test to DB (the running list beside the results, one line
per flaky run: `epoch<TAB>sha<TAB>ref<TAB>binary<TAB>test`; entries older than 30 days are dropped)
and prints two lines for the result line:

    flaky=<tests of this run, comma-separated, or nothing>
    candidates=<tests flaky at least TIMES times in the last DAYS days, as test:count, or nothing>
    failed=<number of red tests: failed on every try, or flaky in a profile where flaky fails>

followed by a readable report for the log. With --failed-out, the tests that failed on every try are
appended to FILE, one `binary<TAB>test` per line (the server CI's lanes rerun them for the revert). Names are reduced to the characters a result line may
carry, and each list is cut to about 300 characters (`+N` for the rest). A missing or unreadable
report prints two empty lists, `failed=` and the reason.

With --flaky-out, the output of every failed try of a flaky test (its message, standard output and
standard error as the JUnit report keeps them, each cut to its last 200,000 characters) is
appended to FILE; nothing is written when no test was flaky. The log shows only the passing retry
and the next run overwrites the report (the lanes keep a compressed copy per run beside the log), so
this is the readable trace of why the first try failed.

With --quarantine, LIST is the quarantine list (.config/quarantine.toml, read by ci-quarantine.py
beside this script). A test whose name an entry `filter = 'test(=<name>)'` names exactly is no
quarantine candidate: it is left out of `candidates=` and the report says
`already in quarantine until <expires>` instead. Other filters are not matched. A list that cannot be
read is reported in one line and every candidate stays one.
"""
import importlib.util
import os
import pathlib
import re
import sys
import time
import xml.etree.ElementTree as ET

args = sys.argv[1:]
if len(args) < 4:
    sys.exit(__doc__)
junit, db, sha, ref = args[:4]
opts = args[4:]


def opt(name, default):
    return int(opts[opts.index(name) + 1]) if name in opts else default


now = opt('--now', int(time.time()))
days = opt('--days', 7)
times = opt('--times', 3)
KEEP = 30 * 86400


def token(s):
    """A name as the result line may carry it (no spaces or shell characters)."""
    return re.sub(r'[^A-Za-z0-9._:/=+-]', '_', s)


def cut(names, limit=300):
    out, used = [], 0
    for i, n in enumerate(names):
        if used + len(n) + 1 > limit:
            return ','.join(out) + f',+{len(names) - i}'
        out.append(n)
        used += len(n) + 1
    return ','.join(out)


failed_out = opts[opts.index('--failed-out') + 1] if '--failed-out' in opts else None
flaky_out = opts[opts.index('--flaky-out') + 1] if '--flaky-out' in opts else None
quarantine_list = opts[opts.index('--quarantine') + 1] if '--quarantine' in opts else None
TAIL = 200_000
flaky = []
flaky_red = set()  # flaky tests that failed the run (flaky-result = "fail")
attempts = []  # (binary, test, [flakyFailure elements])
failed = 0
red = []
try:
    root = ET.parse(junit).getroot()
    for case in root.iter('testcase'):
        tags = {child.tag for child in case}
        key = (case.get('classname') or '?', case.get('name') or '?')
        # The last try passed: a flaky test, also when its profile lets it fail the run (then the
        # case carries a `failure` of type `flaky failure` beside its `flakyFailure` tries).
        # (A test red on every try has its other tries as `rerunFailure`, never as `flakyFailure`.)
        flaky_fail = 'flakyFailure' in tags and 'failure' in tags and 'error' not in tags
        if 'flakyFailure' in tags and 'error' not in tags:
            flaky.append(key)
            attempts.append((key[0], key[1], [c for c in case if c.tag == 'flakyFailure']))
        if flaky_fail:
            flaky_red.add(key)
        if tags & {'failure', 'error'}:
            failed += 1
            red.append(key)
except (OSError, ET.ParseError) as e:
    print('flaky=')
    print('candidates=')
    print('failed=')
    print(f'no flaky report: {e}')
    sys.exit(0)

kept = []
try:
    with open(db, encoding='utf-8') as f:
        for line in f:
            parts = line.rstrip('\n').split('\t')
            if len(parts) == 5 and parts[0].isdigit() and now - int(parts[0]) < KEEP:
                kept.append(parts)
except OSError:
    pass
for binary, name in flaky:
    kept.append([str(now), sha, ref, binary.replace('\t', ' '), name.replace('\t', ' ')])
tmp = f'{db}.new.{os.getpid()}'
with open(tmp, 'w', encoding='utf-8') as f:
    for parts in kept:
        f.write('\t'.join(parts) + '\n')
os.replace(tmp, db)
if failed_out:
    with open(failed_out, 'a', encoding='utf-8') as f:
        for binary, name in red:
            f.write(f"{binary.replace(chr(9), ' ')}\t{name.replace(chr(9), ' ')}\n")


def tail(text):
    text = text or ''
    if len(text) <= TAIL:
        return text
    return f'[... first {len(text) - TAIL} characters left out ...]\n' + text[-TAIL:]


if flaky_out and attempts:
    with open(flaky_out, 'a', encoding='utf-8') as f:
        for binary, name, failures in attempts:
            how = 'flaky, failing the run,' if (binary, name) in flaky_red else 'flaky'
            f.write(f'===== {binary} {name} ({how} in {sha} {ref}): {len(failures)} failed try(s)\n')
            for i, failure in enumerate(failures, 1):
                f.write(f'--- failed try {i}: {failure.get("type") or ""} {failure.get("message") or ""}'.rstrip() + '\n')
                if (failure.text or '').strip():
                    f.write(tail(failure.text).rstrip('\n') + '\n')
                for part in failure:
                    f.write(f'--- {part.tag}\n')
                    f.write(tail(part.text).rstrip('\n') + '\n')
            f.write('\n')

counts = {}
for parts in kept:
    if now - int(parts[0]) < days * 86400:
        key = (parts[3], parts[4])
        counts[key] = counts.get(key, 0) + 1


def quarantined(path):
    """{test name: expires} of the list's `test(=<name>)` entries, and a problem or None."""
    try:
        spec = importlib.util.spec_from_file_location(
            'ci_quarantine', pathlib.Path(__file__).resolve().parent / 'ci-quarantine.py')
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        if not os.path.isfile(path):
            return {}, f'{path} not found'
        good, _ = mod.load(path)
    except Exception as e:  # the report never fails on the list
        return {}, f'{type(e).__name__}: {e}'
    names = {}
    for e in good:
        m = re.fullmatch(r'\s*test\(=(.+)\)\s*', e['filter'])
        if m:
            names[m.group(1)] = e.get('expires', '?')
    return names, None


held, q_problem = quarantined(quarantine_list) if quarantine_list else ({}, None)
over = sorted((k for k, c in counts.items() if c >= times), key=lambda k: (-counts[k], k))
candidates = [k for k in over if k[1] not in held]
in_quarantine = [k for k in over if k[1] in held]

print('flaky=' + cut([token(n) for _, n in flaky]))
print('candidates=' + cut([f'{token(n)}:{counts[(b, n)]}' for b, n in candidates]))
print(f'failed={failed}')
passing = [k for k in flaky if k not in flaky_red]
if passing:
    print(f'{len(passing)} test(s) passed only on the retry (flaky, not failing the run):')
    for b, n in passing:
        print(f'  {b} {n} (flaky {counts.get((b, n), 1)} time(s) in {days} days)')
if flaky_red:
    print(f'{len(flaky_red)} test(s) passed only on the retry and fail the run (flaky-result = fail):')
    for b, n in [k for k in flaky if k in flaky_red]:
        print(f'  {b} {n} (flaky {counts.get((b, n), 1)} time(s) in {days} days)')
if not flaky:
    print('no test passed only on its retry')
for b, n in candidates:
    print(f'quarantine candidate: {b} {n}, flaky {counts[(b, n)]} times in {days} days: '
          'file an issue and add it to .config/quarantine.toml with it, or fix it')
for b, n in in_quarantine:
    print(f'already in quarantine until {held[n]}: {b} {n}, flaky {counts[(b, n)]} times in {days} days')
if q_problem:
    print(f'quarantine list not read ({q_problem}): every candidate is reported')
