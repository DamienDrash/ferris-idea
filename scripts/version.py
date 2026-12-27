#!/usr/bin/env python3
"""The version and the tool counts that files outside Cargo.toml repeat (AGENTS.md rule 11).

    python3 -I scripts/version.py set X.Y.Z    the daily version cut: writes the version into
                                               Cargo.toml and Cargo.lock, the lock file of the
                                               page in the browser, server.json (version,
                                               bundle URL and SHA-256 of scripts/mcpb/build.py)
                                               and the README's tool counts with their version
    python3 -I scripts/version.py check        fails when one of them is behind (check-docs.sh)
    python3 -I scripts/version.py count        prints the tool count and the count per domain
    python3 -I scripts/version.py selftest     checks the claim patterns on made-up texts

The tools are counted from the source of crates/mcp: one `#[tool]` attribute per tool (a test in
crates/mcp/src/tool_list.rs keeps that equal to the served list), the domain of each tool from the
`TOOL_GROUPS` of its module and `capabilities::domain`. `check` asks for:

- `server.json`: the version of `[workspace.package]`, the bundle URL of that version, a
  description of at most 100 characters (MCP Registry);
- `web-try/engine/Cargo.lock`, outside the workspace: that version for each crate of `crates/` in it
  (its build runs with `--locked` and refuses another one);
- rounded claims ("more than 400 …", "400+ …") in the README, llms-install.md, server.json, the
  bundle manifest (scripts/mcpb/build.py) and docs/COMPARISON.md: the count rounded down to a hundred, so they change only
  every hundred tools and no pull request that adds a tool has to touch them;
- the README's exact counts ("439 MCP tools", the table "Tools by area"): counted with the current
  version, as `set` writes them at the cut. Between two cuts they describe that version.

Python standard library only.
"""
import datetime
import json
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
DOMAIN = {
    'Files': 'workspace', 'Navigation': 'code', 'Editing': 'code', 'Inspections': 'code',
    'Run': 'execution', 'Debug': 'debug', 'Vcs': 'git', 'Database': 'database', 'Web': 'web',
    'Containers': 'containers', 'Remote': 'remote', 'Ide': 'ui',
}
TOOL_ATTRIBUTE = re.compile(r'^\s*#\[tool\b', re.M)
GROUPS = re.compile(r'const TOOL_GROUPS: &\[[^=]*=\s*&\[(.*?)\];', re.S)
GROUP_ROW = re.compile(r'\(\s*"([a-z0-9_]+)",\s*(?:crate::groups::)?Group::(\w+)\s*\)')
# Rounded claims: "more than 400 of its operations", "more than 400 tools", "400+ IDE operations".
ROUNDED = re.compile(
    r'more\s+than\s+(\d+)(?=\s+(?:of\s+(?:its|the\s+IDE\'s)\s+operations|(?:MCP\s+)?tools|IDE\s+operations))'
    r'|\b(\d+)\+(?=\s+(?:IDE\s+operations|(?:MCP\s+)?tools))')
EXACT = re.compile(r'\b(\d+) MCP tools\b')
COUNTED = re.compile(r'Counted with v(\d+\.\d+\.\d+) on (\d{4}-\d{2}-\d{2})\.')
DOMAIN_ROW = re.compile(r'^(\| `([a-z]+)` \|[^\n]*\| )(\d+)( \|)$', re.M)
ROUNDED_FILES = ['README.md', 'llms-install.md', 'server.json', 'scripts/mcpb/build.py',
                 'docs/COMPARISON.md']
SERVER = 'io.github.DamienDrash/ferris-idea'
# The page in the browser is built outside the workspace and has a lock file of its own (SPEC-0390).
PAGE_LOCK = 'web-try/engine/Cargo.lock'
LOCK_ENTRY = re.compile(r'(\[\[package\]\]\nname = "([^"]+)"\nversion = ")([^"]+)("\n(?!source = ))')
RELEASES = 'https://github.com/DamienDrash/ferris-idea/releases/download'


def read(path):
    return (ROOT / path).read_text(encoding='utf-8')


def cargo_version():
    m = re.search(r'\[workspace\.package\]\s*\nversion = "([^"]+)"', read('Cargo.toml'))
    if not m:
        sys.exit('Cargo.toml: no version under [workspace.package]')
    return m.group(1)


def own_crates():
    """The crates of crates/ that take the workspace's version."""
    texts = [f.read_text(encoding='utf-8') for f in ROOT.glob('crates/*/Cargo.toml')]
    return {re.search(r'^name = "([^"]+)"', t, re.M).group(1) for t in texts if re.search(r'^version\.workspace = true', t, re.M)}


def lock_behind(lock, version, own):
    """The own crates of a lock file that have another version, as (name, version)."""
    return [(m.group(2), m.group(3)) for m in LOCK_ENTRY.finditer(lock) if m.group(2) in own and m.group(3) != version]


def write_lock(lock, version, own):
    return LOCK_ENTRY.sub(lambda m: m.group(1) + (version if m.group(2) in own else m.group(3)) + m.group(4), lock)


def count(src=None):
    """(number of tools, {domain: number}) from the source of crates/mcp."""
    src = src or ROOT / 'crates/mcp/src'
    total, domains, named = 0, {}, set()
    for f in sorted(src.rglob('*.rs')):
        text = f.read_text(encoding='utf-8')
        total += len(TOOL_ATTRIBUTE.findall(text))
        for block in GROUPS.findall(text):
            for name, group in GROUP_ROW.findall(block):
                if name in named:
                    continue
                named.add(name)
                d = DOMAIN[group]
                domains[d] = domains.get(d, 0) + 1
    if sum(domains.values()) != total:
        sys.exit(f'crates/mcp: {total} #[tool] attributes but {sum(domains.values())} tools with a '
                 'group; scripts/version.py no longer reads the source right')
    return total, domains


def rounded(total):
    return total // 100 * 100


def claims(text):
    """Every rounded claim of a text as (line, number)."""
    out = []
    for m in ROUNDED.finditer(text):
        out.append((text[:m.start()].count('\n') + 1, int(m.group(1) or m.group(2))))
    return out


def bundle_sha(version):
    with tempfile.TemporaryDirectory() as out:
        line = subprocess.run([sys.executable, '-I', str(ROOT / 'scripts/mcpb/build.py'), version, out],
                              check=True, capture_output=True, text=True).stdout.split()
        return line[-1]


def problems(version=None):
    version = version or cargo_version()
    total, domains = count()
    errors = []
    server = json.loads(read('server.json'))
    if server.get('version') != version:
        errors.append(f'server.json: version {server.get("version")}, Cargo.toml {version} '
                      f'(scripts/version.py set {version})')
    url = f'{RELEASES}/v{version}/ferris-idea-mcp-{version}.mcpb'
    if [p.get('identifier') for p in server.get('packages', [])] != [url]:
        errors.append(f'server.json: the package is not the bundle of v{version} ({url})')
    if len(server.get('description', '')) > 100:
        errors.append('server.json: the description has more than 100 characters (MCP Registry)')
    for name, old in lock_behind(read(PAGE_LOCK), version, own_crates()):
        errors.append(f'{PAGE_LOCK}: {name} {old}, Cargo.toml {version} (scripts/version.py set {version})')
    for f in ROUNDED_FILES:
        for line, n in claims(read(f)):
            if n != rounded(total):
                errors.append(f'{f}:{line}: says {n} tools rounded, the source has {total} '
                              f'(write {rounded(total)})')
    readme = read('README.md')
    counted = COUNTED.search(readme)
    if not counted:
        errors.append('README.md: "Counted with vX.Y.Z on YYYY-MM-DD." missing under "Tools by area"')
    elif counted.group(1) != version:
        errors.append(f'README.md: the tool counts are of v{counted.group(1)}, the version is '
                      f'{version} (scripts/version.py set {version})')
    return errors


def write_readme(text, version, total, domains, today):
    text = EXACT.sub(f'{total} MCP tools', text)
    text = COUNTED.sub(f'Counted with v{version} on {today}.', text)

    def row(m):
        return f'{m.group(1)}{domains.get(m.group(2), m.group(3))}{m.group(4)}' \
            if m.group(2) in domains else m.group(0)
    return DOMAIN_ROW.sub(row, text)


def set_version(version):
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        sys.exit('usage: version.py set X.Y.Z')
    cargo = read('Cargo.toml')
    cargo = re.sub(r'(\[workspace\.package\]\s*\nversion = ")[^"]+(")', rf'\g<1>{version}\g<2>', cargo, 1)
    (ROOT / 'Cargo.toml').write_text(cargo, encoding='utf-8')
    subprocess.run(['cargo', 'update', '--workspace', '--offline'], cwd=ROOT, check=True)
    (ROOT / PAGE_LOCK).write_text(write_lock(read(PAGE_LOCK), version, own_crates()), encoding='utf-8')
    server = json.loads(read('server.json'))
    server['version'] = version
    server['packages'] = [{
        'registryType': 'mcpb',
        'identifier': f'{RELEASES}/v{version}/ferris-idea-mcp-{version}.mcpb',
        'fileSha256': bundle_sha(version),
        'transport': {'type': 'stdio'},
    }]
    (ROOT / 'server.json').write_text(json.dumps(server, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
    total, domains = count()
    readme = write_readme(read('README.md'), version, total, domains, datetime.date.today().isoformat())
    (ROOT / 'README.md').write_text(readme, encoding='utf-8')
    errors = problems(version)
    for e in errors:
        print(e)
    print(f'v{version}: Cargo.toml, Cargo.lock, {PAGE_LOCK}, server.json, README ({total} tools)'
          + (f'; {len(errors)} problem(s) left to fix by hand' if errors else ''))
    return 1 if errors else 0


def selftest():
    text = ('serves more than 300 of the\nIDE\'s operations; 400+ IDE operations as MCP tools;\n'
            'more than 400 of its operations; 143 tools have a `dry_run`; more than 2 rights')
    assert claims(text) == [(1, 300), (2, 400), (3, 400)], claims(text)
    assert rounded(439) == 400 and rounded(400) == 400 and rounded(99) == 0
    readme = ('over 433 MCP tools\n| `git` | Git | 28 |\n| `ui` | the window | 112 |\n'
              'Counted with v1.5.1 on 2026-12-01. A\n| `nope` | x | 3 |\n')
    out = write_readme(readme, '1.6.0', 439, {'git': 30, 'ui': 117}, '2026-12-04')
    assert out == ('over 439 MCP tools\n| `git` | Git | 30 |\n| `ui` | the window | 117 |\n'
                   'Counted with v1.6.0 on 2026-12-04. A\n| `nope` | x | 3 |\n'), out
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d)
        (src / 'a.rs').write_text('    #[tool(description = "x")]\n    async fn one() {}\n'
                                  '#[tool]\nfn two() {}\n'
                                  'pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[\n'
                                  '    ("one", Group::Vcs),\n];\n'
                                  'const TOOL_GROUPS: &[(&str, crate::groups::Group)] =\n'
                                  '    &[("two", crate::groups::Group::Ide)];\n')
        assert count(src) == (2, {'git': 1, 'ui': 1}), count(src)
    lock = ('version = 4\n\n[[package]]\nname = "ferris-idea-editor"\nversion = "1.5.1"\ndependencies = [\n "ropey",\n]\n\n'
            '[[package]]\nname = "ferris-idea-try"\nversion = "0.0.0"\n\n'
            '[[package]]\nname = "ropey"\nversion = "1.5.1"\nsource = "registry+x"\n\n'
            '[[package]]\nname = "ferris-idea-ui"\nversion = "1.5.1"\nsource = "registry+x"\n')
    own = {'ferris-idea-editor', 'ferris-idea-ui', 'ferris-idea-core'}
    assert lock_behind(lock, '1.6.0', own) == [('ferris-idea-editor', '1.5.1')], lock_behind(lock, '1.6.0', own)
    raised = write_lock(lock, '1.6.0', own)
    assert raised == lock.replace('1.5.1', '1.6.0', 1), raised
    assert lock_behind(raised, '1.6.0', own) == []
    assert 'ferris-idea-editor' in own_crates() and 'ferris-idea-try' not in own_crates()
    print('selftest ok')


def main(argv):
    if argv[:1] == ['set'] and len(argv) == 2:
        return set_version(argv[1])
    if argv == ['check']:
        errors = problems()
        for e in errors:
            print(e)
        return 1 if errors else 0
    if argv == ['count']:
        total, domains = count()
        print(total, ' '.join(f'{d}={n}' for d, n in sorted(domains.items())))
        return 0
    if argv == ['selftest']:
        selftest()
        return 0
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
