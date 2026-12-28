#!/bin/sh
# Checks the server archive of the Linux release (SPEC-0354 behaviour 10a): it unpacks it into a
# temporary folder, compares the files, runs `--version`, and lets `selfhost` load the sample
# configuration, which it must refuse only because the data folder has no project.
#
#   check-serve-archive.sh <ferris-idea-serve-<v>-linux-<arch>[-unsigned].tar.gz> <v>
set -eu
fail() { echo "error: server archive: $*" >&2; exit 1; }
[ $# = 2 ] || { echo "usage: $0 <archive> <version>" >&2; exit 2; }
archive=$1 version=$2
top=$(basename "$archive" .tar.gz)
top=${top%-unsigned}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
work=$(cd "$work" && pwd -P)
mkdir "$work/unpacked"
tar -xzf "$archive" -C "$work/unpacked" || fail "cannot unpack $archive"
[ "$(ls -A "$work/unpacked")" = "$top" ] || fail "the archive does not hold exactly the folder $top"
d="$work/unpacked/$top"
have=$(cd "$d" && find . ! -type d ! -path './LICENSES/*' | sed 's|^\./||' | LC_ALL=C sort | tr '\n' ' ')
want="LICENSE.md NOTICE README.md THIRD-PARTY-NOTICES.md bin/ferris-idea-sandbox-launch bin/ferris-idea-serve selfhost.toml "
[ "$have" = "$want" ] || fail "the files are '$have', expected '$want'"
[ -n "$(find "$d/LICENSES" -type f 2>/dev/null)" ] || fail "LICENSES/ is missing or empty"
[ -z "$(find "$d" -type l)" ] || fail "the archive holds a link"
bin="$d/bin/ferris-idea-serve"
[ -x "$bin" ] || fail "bin/ferris-idea-serve is not executable"

# A clean environment, with a home of its own: nothing of the caller's settings is read or moved.
run() { env -i PATH="$PATH" HOME="$work/home" FERRIS_IDEA_NO_TAKEOVER=1 "$bin" "$@"; }
mkdir "$work/home"
said=$(run --version) || fail "the binary does not start"
[ "${said%% (*}" = "ferris-idea $version" ] || fail "the binary says '$said', expected 'ferris-idea $version'"

umask 077
sed -e "s|/etc/ferris-idea/|$work/etc/|g" -e "s|/var/lib/ferris-idea|$work/data|g" "$d/selfhost.toml" >"$work/selfhost.toml"
mkdir "$work/etc" "$work/data" "$work/data/projects"
: >"$work/etc/tls-cert.pem"
: >"$work/etc/tls-key.pem"
code=0
run selfhost --config "$work/selfhost.toml" >"$work/selfhost.log" 2>&1 || code=$?
if [ "$code" != 2 ] || ! grep -q 'no project to serve' "$work/selfhost.log"; then
  cat "$work/selfhost.log" >&2
  fail "selfhost with the sample configuration ended with $code, expected the refusal of an empty data folder"
fi
echo "server archive checked: $said"
