#!/bin/sh
# The patched GPUI crates (docs/architecture/GPUI_UPSTREAM_MIGRATION.md section 4): each folder of
# vendor/gpui-0.3/ is the published crate, without its examples, tests and test fonts, plus the
# patches of vendor/gpui-patches/ in name order. Nothing in the folder is edited by hand.
#
# Usage:
#   scripts/gpui-vendor.sh            makes the folders anew
#   scripts/gpui-vendor.sh --verify   makes them in a temporary folder and compares; exit code 1 and
#                                     the differing files when the tree is not release plus patches
#
# The .crate files come from cargo's download cache, else from crates.io; either way their SHA-256
# must be the one written below.
set -eu
cd "$(dirname "$0")/.."
exec python3 -I - "$@" <<'PY'
import filecmp, hashlib, os, pathlib, re, shutil, subprocess, sys, tarfile, tempfile, urllib.request

VERSION = '0.3.0'
SUMS = {
    'gpui': '92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c',
    'gpui_platform_macos': 'c824aeadb7d718d6407c7cb61912844a89e948085419446b641af737657d3afd',
    'gpui_platform_apple': '40c66e5c761edd470af0006b280667165bc660767e4baf1f426eed6315ee7c52',
    'gpui_platform_linux': '661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51',
    'gpui_platform_windows': '95287a8a84146797f782a341fabb59650cb433cb24c5b02711406c3a5b30b700',
}
# Left out of every copy: not built for Ferris IDEA. Their manifest entries go with them.
LEFT_OUT = ('examples', 'tests', 'benches', 'test_fonts', '.cargo-ok', '.cargo_vcs_info.json',
            'Cargo.toml.orig', 'Cargo.lock')
ROOT = pathlib.Path('.').resolve()
DEST = ROOT / 'vendor/gpui-0.3'
PATCHES = sorted((ROOT / 'vendor/gpui-patches').glob('*.patch'))


def crate_file(name):
    home = pathlib.Path(os.environ.get('CARGO_HOME', pathlib.Path.home() / '.cargo'))
    for path in home.glob(f'registry/cache/*/{name}-{VERSION}.crate'):
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() == SUMS[name]:
            return data
    url = f'https://static.crates.io/crates/{name}/{name}-{VERSION}.crate'
    request = urllib.request.Request(url, headers={'User-Agent': 'gpui-vendor'})
    with urllib.request.urlopen(request, timeout=60) as answer:
        data = answer.read()
    found = hashlib.sha256(data).hexdigest()
    if found != SUMS[name]:
        sys.exit(f'gpui-vendor: {name} {VERSION} has the SHA-256 {found}, not {SUMS[name]}')
    return data


def make(dest):
    for name in SUMS:
        with tempfile.TemporaryDirectory() as tmp:
            archive = pathlib.Path(tmp) / 'crate'
            archive.write_bytes(crate_file(name))
            with tarfile.open(archive, 'r:gz') as tar:
                tar.extractall(tmp, filter='data')
            source = pathlib.Path(tmp) / f'{name}-{VERSION}'
            for left_out in LEFT_OUT:
                path = source / left_out
                shutil.rmtree(path) if path.is_dir() else path.unlink(missing_ok=True)
            manifest = source / 'Cargo.toml'
            text = re.sub(r'(?ms)^\[\[(example|test|bench)\]\]\n.*?(?=^\[)', '', manifest.read_text())
            manifest.write_text(text)
            shutil.copytree(source, dest / name)
    for patch in PATCHES:
        run = subprocess.run(['patch', '-p1', '--fuzz=0', '--no-backup-if-mismatch', '-i', str(patch)],
                             cwd=dest, capture_output=True, text=True)
        if run.returncode:
            sys.exit(f'gpui-vendor: {patch.name} does not apply\n{run.stdout}{run.stderr}')
    (dest / 'FERRIS_IDEA.md').write_text(notice())


def notice():
    sums = ''.join(f'| [`{n}`]({n}) | `{s}` |\n' for n, s in SUMS.items())
    changes = ''
    for patch in PATCHES:
        title = patch.read_text().split('\n', 1)[0].removeprefix('Subject: ')
        changes += f'- {title} ([`{patch.name}`](../gpui-patches/{patch.name}))\n'
    return f'''# gpui {VERSION}, vendored with changes

Made by `scripts/gpui-vendor.sh`; do not edit anything here by hand. Each folder is the crate as
published on crates.io (Apache-2.0, Zed Industries; the `LICENSE-APACHE` of each folder), checked
against the SHA-256 crates.io publishes, without its examples, tests and test fonts:

| Crate | SHA-256 of the `.crate` file |
|---|---|
{sums}
What differs from the published crates, and nothing else, each place marked with a comment
"Ferris IDEA change" and described at the head of its patch:

{changes}
`scripts/gpui-vendor.sh --verify` shows that the folders are the release plus these patches.
Why the crates are vendored: `docs/architecture/GPUI_UPSTREAM_MIGRATION.md`, sections 3 and 4.
'''


def files(folder):
    return {p.relative_to(folder) for p in folder.rglob('*') if p.is_file()}


def main(args):
    if args not in ([], ['--verify']):
        sys.exit('usage: scripts/gpui-vendor.sh [--verify]')
    with tempfile.TemporaryDirectory() as tmp:
        made = pathlib.Path(tmp) / 'made'
        made.mkdir()
        make(made)
        if args:
            here, there = files(DEST), files(made)
            wrong = sorted(here ^ there)
            wrong += sorted(f for f in here & there if not filecmp.cmp(DEST / f, made / f, shallow=False))
            for path in wrong:
                print(f'gpui-vendor: {path} is not release plus patches')
            print(f'gpui-vendor: {len(there)} files, {len(PATCHES)} patches, {len(wrong)} differ')
            sys.exit(1 if wrong else 0)
        if DEST.exists():
            shutil.rmtree(DEST)
        shutil.copytree(made, DEST)
        print(f'gpui-vendor: {len(files(DEST))} files, {len(PATCHES)} patches applied')


main(sys.argv[1:])
PY
