#!/bin/sh
# Checks that Linux packages hold the launcher of the agent sandbox (SPEC-0347 behaviour 15 and AK-11,
# SPEC-0354 behaviour 13). Without it beside the program, no hosted agent starts. It unpacks each
# package into a temporary folder, looks for the launcher where the program looks for it, and starts
# it. The Debian package must also install the launcher's AppArmor profile, for its path alone.
#
#   check-linux-launcher.sh <.tar.gz, .deb or .AppImage of this machine's architecture>...
set -eu
[ $# -gt 0 ] || { echo "usage: $0 <package>..." >&2; exit 2; }
launcher=ferris-idea-sandbox-launch
profile=etc/apparmor.d/$launcher
rules="abi <abi/3.0>,
include <tunables/global>
profile $launcher /usr/bin/$launcher flags=(unconfined) {
}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
work=$(cd "$work" && pwd -P)
mkdir "$work/home"

check_profile() { # check_profile <package> <unpacked folder>: only this profile below /etc, a conffile
  [ -f "$2/$profile" ] || fail "/$profile is missing"
  [ "$(cd "$2" && find etc ! -type d)" = "$profile" ] || fail "it installs more than /$profile below /etc"
  [ "$(sed -e '/^#/d' -e '/^$/d' "$2/$profile")" = "$rules" ] ||
    fail "/$profile does not allow exactly user namespaces to /usr/bin/$launcher"
  [ "$(dpkg-deb --ctrl-tarfile "$1" | tar -xO ./conffiles 2>/dev/null)" = "/$profile" ] ||
    fail "/$profile is not its one conffile"
  if command -v apparmor_parser >/dev/null 2>&1; then
    apparmor_parser --skip-kernel-load --skip-cache "$2/$profile" || fail "apparmor_parser rejects /$profile"
  else
    echo "note: apparmor_parser not found; the profile is compared, not parsed"
  fi
}

n=0
for package in "$@"; do
  file=$(basename "$package")
  fail() { echo "error: $file: $*" >&2; exit 1; }
  [ -f "$package" ] || fail "not found"
  package=$(cd "$(dirname "$package")" && pwd -P)/$file
  n=$((n + 1))
  d="$work/$n"
  mkdir "$d"
  case "$file" in
    *.tar.gz) tar -xzf "$package" -C "$d" || fail "cannot unpack it"; prefix="$d/$(ls -A "$d")" ;;
    *.deb) dpkg-deb -x "$package" "$d" || fail "cannot unpack it"; prefix="$d/usr" ;;
    *.AppImage)
      (cd "$d" && "$package" --appimage-extract >/dev/null) || fail "cannot unpack it"
      prefix="$d/squashfs-root/usr" ;;
    *) fail "not a .tar.gz, .deb or .AppImage" ;;
  esac
  [ -x "$prefix/bin/ferris-idea" ] || [ -x "$prefix/bin/ferris-idea-serve" ] || fail "no program in bin/"
  l="$prefix/bin/$launcher"
  if [ ! -f "$l" ] || [ -L "$l" ]; then
    fail "bin/$launcher is missing: no hosted agent could start (SPEC-0347 behaviour 15)"
  fi
  [ -x "$l" ] || fail "bin/$launcher is not executable"
  said=$(env -i PATH="$PATH" HOME="$work/home" "$l" --offered) || fail "bin/$launcher does not start"
  printf '%s\n' "$said" | grep -q -x 'user_namespaces=[01] landlock_abi=[0-9]* seccomp=[01]' ||
    fail "bin/$launcher says '$said'"
  case "$file" in *.deb) check_profile "$package" "$d" ;; esac
  echo "sandbox launcher checked: $file"
done
