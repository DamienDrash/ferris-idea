"""Checks a release's MCP Bundle on a Mac and writes down what was checked, so that the Release
workflow's finalize step can refuse a release whose bundle no Mac has checked (docs/PACKAGING.md, "How
a release is made"). Python standard library only.

    python3 -I scripts/mcpb/mac_check.py draft <tag> [<owner/repository>]
        On the release Mac: downloads the bundle of the tag's draft release, runs the checks and puts
        the result file on the draft, also a red one, so that no older green one stays. Needs gh.
    python3 -I scripts/mcpb/mac_check.py run <file.mcpb> <version> <result.json>
        The same checks for a local file; sends nothing.
    python3 -I scripts/mcpb/mac_check.py verify <result.json> <file.mcpb> <version>
        In the finalize step, on any system: the result is green, complete, for exactly this file and
        version, and was made with the check files of this checkout.

The result file carries no signature. It shows a forgotten check, a red one, and one of another
bundle, version or state of the checks. It does not show a forged file: whoever may write to the
draft could write one, as they could replace the DMG and its checksum file.

Exit code 0 when every check passed, 1 otherwise.
"""
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import conformance  # noqa: E402

ROOT = HERE.parents[1]
REPO = 'DamienDrash/ferris-idea'
SYSTEM = 'Darwin arm64'
# What decides the outcome; their checksums tie a result to the tag, whichever checkout it ran in.
SOURCES = ('packaging/mcpb/ferris-idea-mcp', 'scripts/mcpb/build.py', 'scripts/mcpb/conformance.py',
           'scripts/mcpb/launcher_test.py', 'scripts/mcpb/mac_check.py', 'server.json')


def checks(bundle, version):
    """Name and command of every check."""
    return {
        'launcher tests': ['scripts/mcpb/launcher_test.py'],
        'bundle without Ferris IDEA': ['scripts/mcpb/conformance.py', 'bundle', str(bundle)],
        'server.json, bundle and version agree': ['scripts/mcpb/conformance.py', 'release', 'server.json',
                                                  str(bundle), version],
    }


def sha256(path):
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()


def expected(bundle, version):
    """What a green result for this bundle, version and checkout says."""
    return {
        'format': 1,
        'version': version,
        'bundle': f'ferris-idea-mcp-{version}.mcpb',
        'sha256': sha256(bundle),
        'system': SYSTEM,
        'sources': {name: sha256(ROOT / name) for name in SOURCES},
        'checks': {name: 'passed' for name in checks(bundle, version)},
    }


def passes(command):
    """A check passes only when it ran completely: a skipped part counts as failed."""
    r = subprocess.run([sys.executable, '-I', *command], cwd=ROOT, capture_output=True, text=True)
    out = r.stdout + r.stderr
    ok = r.returncode == 0 and not re.search(r'^skip |\bskipped\b', out, re.M)
    if not ok:
        print(out)
    return ok


def run(bundle, version, result):
    system = f'{platform.system()} {platform.machine()}'
    if system != SYSTEM:
        sys.exit(f'error: this check needs a Mac with Apple silicon, this is {system}')
    installed = [p for p in conformance.LAUNCHER_PLACES if os.access(p, os.X_OK)]
    if installed:
        sys.exit(f'error: {installed[0]} is installed, so the bundle cannot be checked without Ferris IDEA; '
                 'move it away for the check')
    with tempfile.TemporaryDirectory(prefix='ferris-mac-check-') as tmp:
        # A copy, so that the checksum is that of the bytes that were checked.
        copy = shutil.copy(bundle, pathlib.Path(tmp) / 'checked.mcpb')
        said = expected(copy, version)
        for name, command in checks(copy, version).items():
            said['checks'][name] = 'passed' if passes(command) else 'failed'
            print(f'{said["checks"][name]}  {name}')
    said.update(macos=platform.mac_ver()[0], checked_at=time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()))
    pathlib.Path(result).write_text(json.dumps(said, indent=2) + '\n')
    return 0 if set(said['checks'].values()) == {'passed'} else 1


def verify(result, bundle, version):
    try:
        said = json.loads(pathlib.Path(result).read_text())
        if not isinstance(said, dict):
            raise ValueError('not a JSON object')
    except (OSError, ValueError) as e:
        print(f'::error::no readable result of the MCP Bundle\'s check on a Mac: {e}')
        return 1
    wrong = [f'{key} is {json.dumps(said.get(key))}, expected {json.dumps(want)}'
             for key, want in expected(bundle, version).items() if said.get(key) != want]
    for w in wrong:
        print(f'::error::the MCP Bundle\'s check on a Mac does not count for this release: {w}')
    if not wrong:
        print(f'checked on a Mac: {said["bundle"]} (sha256 {said["sha256"]})')
    return 1 if wrong else 0


def gh(*args):
    r = subprocess.run(['gh', 'release', *args], capture_output=True, text=True)
    if r.returncode:
        sys.exit(f'error: gh release {args[0]}: {r.stderr.strip()}')
    return r.stdout.strip()


def draft(tag, repo=REPO):
    if not re.fullmatch(r'v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?', tag):
        sys.exit(f'error: unexpected tag {tag}')
    if gh('view', tag, '--repo', repo, '--json', 'isDraft', '--jq', '.isDraft') != 'true':
        sys.exit(f'error: release {tag} on {repo} is not a draft; published releases are immutable')
    version = tag[1:].split('-')[0]
    with tempfile.TemporaryDirectory(prefix='ferris-mac-check-') as tmp:
        bundle = pathlib.Path(tmp) / f'ferris-idea-mcp-{version}.mcpb'
        result = pathlib.Path(f'{bundle}.macos-check.json')
        gh('download', tag, '--repo', repo, '--pattern', bundle.name, '--dir', tmp)
        code = run(bundle, version, result)
        gh('upload', tag, str(result), '--repo', repo, '--clobber')
    print(f'{"green" if code == 0 else "RED"}: {result.name} is on the draft {tag}')
    return code


def main(argv):
    commands = {'draft': (draft, (1, 2)), 'run': (run, (3,)), 'verify': (verify, (3,))}
    command, counts = commands.get(argv[0] if argv else '', (None, ()))
    if len(argv) - 1 not in counts:
        sys.exit(__doc__)
    return command(*argv[1:])


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
