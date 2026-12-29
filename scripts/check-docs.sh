#!/bin/sh
# Checks public documentation: relative links resolve, banned claims are absent,
# the README keeps its independence notice. Usage: scripts/check-docs.sh
# Its parts do not depend on each other, so they run at the same time; what they print appears in
# their order here, and one failed part fails the whole check.
set -eu
cd "$(dirname "$0")/.."
links_and_claims() {
python3 -I - <<'PY'
import pathlib, re, sys
root = pathlib.Path('.')
files = [p for p in root.rglob('*.md') if not any(part in ('target', '.git', 'node_modules') for part in p.parts)
         and p.relative_to(root).parts[:1] != ('vendor',)  # third-party texts, kept as published
         # written from CHANGELOG.md by the website's build, whose own check follows its links
         and p.relative_to(root).parts[:6] != ('docs', 'site', 'src', 'content', 'docs', 'changelog')]
errors = []
link = re.compile(r'\]\(([^)\s]+)\)|(?:src|href)="([^"]+)"')
for f in files:
    # A public replacement docs/public/overrides/<path> is read from the place it takes in the
    # public tree, so its links are written for that place.
    rel = f.relative_to(root).parts
    here = root.joinpath(*rel[3:]).parent if rel[:3] == ('docs', 'public', 'overrides') else f.parent
    text = f.read_text(encoding='utf-8')
    # Links quoted as code (fenced blocks and inline `…` spans) are examples, not links.
    text = re.sub(r'```.*?```', '', text, flags=re.S)
    text = re.sub(r'`[^`\n]*`', '', text)
    for m in link.finditer(text):
        target = m.group(1) or m.group(2)
        if re.match(r'^(https?:|mailto:|#)', target):
            continue
        path = target.split('#')[0]
        if not path:
            continue
        if not (here / path).exists():
            errors.append(f'{f}: broken link {target}')
banned = ['world\'s fastest', 'blazing', 'revolutionary', 'perfect replacement', '100% compatible', 'production-ready', 'production ready']
public = [root / 'README.md', root / 'CHANGELOG.md', root / 'CONTRIBUTING.md'] + list((root / 'docs' / 'design').glob('*.md'))
for f in public:
    text = f.read_text(encoding='utf-8').lower()
    for word in banned:
        for m in re.finditer(re.escape(word), text):
            line = text[:m.start()].count('\n') + 1
            context = text.splitlines()[line - 1]
            if 'banned' in context or 'avoid' in context or 'not used' in context or '"' in context or 'bad:' in context:
                continue
            errors.append(f'{f}:{line}: banned claim "{word}"')
readme = (root / 'README.md').read_text(encoding='utf-8')
if 'not affiliated with, endorsed by, or' not in readme:
    errors.append('README.md: independence notice missing')
# The changelog keeps `## Unreleased` above the versions, and its newest version is the one in
# Cargo.toml (CONTENT_STYLE_GUIDE.md §7).
changelog = (root / 'CHANGELOG.md').read_text(encoding='utf-8')
cargo = re.search(r'\[workspace\.package\]\s*\nversion = "([^"]+)"', (root / 'Cargo.toml').read_text(encoding='utf-8'))
# Versions released before the rename keep the former name in their heading (SPEC-0356).
headings = re.findall(r'^(## (?:Ferris IDEA|IDECraft) v(\S+)) — \d{4}-\d{2}-\d{2}$', changelog, flags=re.M)  # rebrand:keep
releases = [v for _, v in headings]
if '\n## Unreleased\n' not in changelog:
    errors.append('CHANGELOG.md: "## Unreleased" section missing')
elif releases and changelog.index('\n## Unreleased\n') > changelog.index(headings[0][0] + ' '):
    errors.append('CHANGELOG.md: "## Unreleased" must come before the versions')
if not cargo or not releases or releases[0] != cargo.group(1):
    errors.append(f'CHANGELOG.md: newest version {releases[0] if releases else None} differs from Cargo.toml {cargo.group(1) if cargo else None}')
# A spec's behaviours are numbered items `N. **…**` at the start of a line in its Behaviour
# section; each number is used once, so "behaviour N" names one item (#891/#878: SPEC-0072 had
# behaviour 52 twice). Lettered additions (`2a.`) and items inside fenced blocks do not count.
for f in sorted((root / 'docs' / 'specifications').glob('SPEC-*.md')):
    section, seen = None, {}
    in_fence = False
    for n, line in enumerate(f.read_text(encoding='utf-8').splitlines(), 1):
        if line.startswith('```'):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if line.startswith('## '):
            section = line[3:].strip().lower()
            continue
        if not section or not section.startswith('behavio'):
            continue
        m = re.match(r'(\d+)\. \*\*', line)
        if not m:
            continue
        number = int(m.group(1))
        if number in seen:
            errors.append(f'{f}:{n}: behaviour {number} is numbered twice (first at line {seen[number]})')
        else:
            seen[number] = n
for e in errors:
    print(e)
print(f'checked {len(files)} files, {len(errors)} problem(s)')
sys.exit(1 if errors else 0)
PY
}
changelog() {
# Changelog fragments keep the format of CONTENT_STYLE_GUIDE.md §7, and the script that merges
# them into CHANGELOG.md passes its own tests.
scripts/changelog.sh check
scripts/changelog.sh selftest >/dev/null || { scripts/changelog.sh selftest; exit 1; }
}
traceability() {
# Traceability fragments are rows of TRACEABILITY.md, each key once (ADR-0035 decision 5); the
# scripts of the fragments and of the number reservations pass their own tests.
scripts/traceability.sh check
scripts/traceability.sh selftest >/dev/null || { scripts/traceability.sh selftest; exit 1; }
}
roadmap() {
# Roadmap fragments name known items, each once per fragment (AGENTS.md rules 4 and 13); their
# script passes its own tests.
scripts/roadmap.sh check
scripts/roadmap.sh selftest >/dev/null || { scripts/roadmap.sh selftest; exit 1; }
}
spec_number() {
scripts/spec-number.sh selftest >/dev/null || { scripts/spec-number.sh selftest; exit 1; }
}
translations() {
# Translations follow their English source (docs/TRANSLATIONS.md): a translation whose source changed
# since it was translated is a WARNING line, never a failure, so English changes are not blocked.
python3 -I scripts/check-translations.py selftest >/dev/null 2>&1 || { python3 -I scripts/check-translations.py selftest; exit 1; }
python3 -I scripts/check-translations.py check
}
locales() {
# The window's message files (SPEC-0369 behaviour 19): ids the code asks for exist in English, English
# ids are used, translations name no unknown id and no unknown variable.
python3 -I scripts/check-locales.py selftest >/dev/null 2>&1 || { python3 -I scripts/check-locales.py selftest; exit 1; }
python3 -I scripts/check-locales.py check
}
version() {
# The version and the tool counts that server.json, the README, llms-install.md and the MCP bundle
# repeat follow Cargo.toml and the source (AGENTS.md rule 11: `scripts/version.py set` at the cut).
python3 -I scripts/version.py selftest >/dev/null || { python3 -I scripts/version.py selftest; exit 1; }
python3 -I scripts/version.py check
}
launcher() {
# The MCP Bundle's launcher answers MCP without an installed IDE instead of exiting before the
# handshake (registry monitors start it that way); the built bundle passes the conformance checks.
python3 -I scripts/mcpb/launcher_test.py >/dev/null 2>&1 || { python3 -I scripts/mcpb/launcher_test.py; exit 1; }
# The result of the bundle's check on the release Mac counts only when green and for the same bytes.
python3 -I scripts/mcpb/mac_check_test.py >/dev/null 2>&1 || { python3 -I scripts/mcpb/mac_check_test.py; exit 1; }
}
selftests() {
# The server CI gate's selection of affected crates (scripts/ci-affected.py) on its own examples.
python3 -I scripts/ci-affected.py selftest >/dev/null || { python3 -I scripts/ci-affected.py selftest; exit 1; }
# The gate's check of what the page in the browser is built from (scripts/ci-web-try.py) on its own examples.
python3 -I scripts/ci-web-try.py selftest >/dev/null || { python3 -I scripts/ci-web-try.py selftest; exit 1; }
# The mobile apps' result file: a failed step fails, a missing mode is never a pass (SPEC-0378).
python3 -I scripts/mobile-selftest.py selftest >/dev/null || { python3 -I scripts/mobile-selftest.py selftest; exit 1; }
}
crates() {
# The crate diagram in ARCHITECTURE.md matches the workspace.
scripts/crate-graph.sh --check >/dev/null
# Every feature-matrix row must be rated in docs/research/PARITY.md.
scripts/parity.sh >/dev/null
}
duplicate_keys() {
# No key is given twice: a TRACEABILITY row's spec/AK cell, an AK number within one spec, an IMP
# number (2026-11-16: parallel merges brought duplicate rows back after #922 removed them). A row
# with its own qualifier, such as "SPEC-0116/AK-1 (v2)", is a key of its own; AK-6a differs from AK-6.
dups=$(
  awk -F'|' '/^\| *SPEC-/ {
      k = $2; gsub(/^ +| +$/, "", k); gsub(/  +/, " ", k)
      if (k in seen) printf "%s:%d: duplicate row %s (first at line %d)\n", FILENAME, FNR, k, seen[k]
      else seen[k] = FNR
    }' docs/specifications/TRACEABILITY.md
  awk 'match($0, /^- \*\*AK-[0-9]+[a-z]?/) {
      k = substr($0, 5, RLENGTH - 4)
      if ((FILENAME, k) in seen) printf "%s:%d: duplicate %s (first at line %d)\n", FILENAME, FNR, k, seen[FILENAME, k]
      else seen[FILENAME, k] = FNR
    }' docs/specifications/SPEC-*.md
  awk -F'|' '/^\| *IMP-[0-9]/ {
      k = $2; gsub(/ /, "", k)
      if (k in seen) printf "%s:%d: duplicate %s (first at line %d)\n", FILENAME, FNR, k, seen[k]
      else seen[k] = FNR
    }' docs/specifications/IMPROVEMENTS.md
)
if [ -n "$dups" ]; then
  echo "error: duplicate keys in the specifications:" >&2
  echo "$dups" >&2
  exit 1
fi
}
merge_markers() {
# No tracked file keeps the markers of an unfinished merge (2026-11-16: a spec reached main with them).
if git grep -n -I -E '^(<<<<<<< |>>>>>>> )' -- . ':!scripts/check-docs.sh' >/dev/null 2>&1; then
  echo "error: conflict markers left in tracked files:" >&2
  git grep -n -I -E '^(<<<<<<< |>>>>>>> )' -- . ':!scripts/check-docs.sh' >&2
  exit 1
fi
}
quarantine() {
# Every test in quarantine has its reason, owner issue, date and expiry (ADR-0030, decision 11).
python3 -I scripts/ci-quarantine.py selftest >/dev/null || { python3 -I scripts/ci-quarantine.py selftest; exit 1; }
python3 -I scripts/ci-quarantine.py check || { echo "error: .config/quarantine.toml has entries without filter, reason, issue, date or expiry (at most 14 days)" >&2; exit 1; }
# The former list serves the old server CI until the switch-over.
if [ -e scripts/ci-quarantine.txt ]; then
  python3 -I scripts/ci-quarantine.py check scripts/ci-quarantine.txt || { echo "error: scripts/ci-quarantine.txt has entries without reason, date or owner issue" >&2; exit 1; }
fi
}

parts="links_and_claims changelog traceability roadmap spec_number translations
  locales version launcher selftests crates duplicate_keys merge_markers quarantine"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
trap 'exit 130' INT TERM
for part in $parts; do
  # Its own result file: a part that ends without one, however it ends, has failed. Not joined with
  # `&&`: the shell would then go on after a failed command inside the part.
  (
    "$part"
    : >"$out/$part.ok"
  ) >"$out/$part.txt" 2>&1 &
done
wait
failed=
for part in $parts; do
  cat "$out/$part.txt"
  [ -e "$out/$part.ok" ] || failed="$failed $part"
done
if [ -n "$failed" ]; then
  echo "error: failed parts of the documentation check:$failed" >&2
  exit 1
fi
