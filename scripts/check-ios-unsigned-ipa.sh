#!/usr/bin/env bash
# Checks the unsigned iPhone .ipa of a GitHub release before it goes out (M17.4). It refuses a
# provisioning profile, a signature of any identity, entitlements, a debug library, a wrong version,
# a simulator build, names or folders of the building Mac and its Apple team, and secrets.
#   scripts/check-ios-unsigned-ipa.sh <ferris-idea-X.Y.Z-ios-unsigned.ipa> [X.Y.Z]
# The version defaults to the workspace's. The names to refuse are read from the Mac that runs the
# check (account, Git identity, signing certificates, profiles; more in FERRIS_IDEA_PRIVATE_WORDS,
# one per line), so run it on the Mac that built the file. None of them is printed.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd -P)"

die() { echo "check-ios-unsigned-ipa: $*" >&2; exit 1; }
[ $# = 1 ] || [ $# = 2 ] || die "usage: $0 <file.ipa> [version]"
ipa="$1"
[ -f "$ipa" ] || die "no file $ipa"
version="${2:-$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$root/Cargo.toml" | head -1)}"
[[ "$version" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]] || die "no X.Y.Z version"
build=$((10#${BASH_REMATCH[1]} * 1000000 + 10#${BASH_REMATCH[2]} * 1000 + 10#${BASH_REMATCH[3]}))

name="ferris-idea-$version-ios-unsigned.ipa"
[ "$(basename "$ipa")" = "$name" ] || die "the file is not named $name"
[ -f "$ipa.sha256" ] || die "no $name.sha256 beside it"
[ "$(cat "$ipa.sha256")" = "$(cd "$(dirname "$ipa")" && shasum -a 256 "$name")" ] ||
  die "$name.sha256 does not match the file"

tmp="$(mktemp -d "${TMPDIR:-/tmp}/ferris-idea-ipa-check.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
entries="$(unzip -Z1 "$ipa")" || die "not a zip file"
! grep -qvE '^Payload/($|FerrisIDEA\.app/)' <<<"$entries" || die "files outside Payload/FerrisIDEA.app"
! grep -qE '(^|/)\.\.(/|$)' <<<"$entries" || die "a path with .. in it"
! grep -qE 'embedded\.mobileprovision|\.mobileprovision$' <<<"$entries" || die "a provisioning profile is in it"
! grep -qE '(^|/)_CodeSignature(/|$)|(^|/)CodeResources$|\.xcent$' <<<"$entries" || die "a code signature is in it"
! grep -qE '\.dylib$' <<<"$entries" || die "a dynamic library (debug build?) is in it"
! grep -qiE '\.(p8|p12|pfx|pem|key|cer|env|jks|keystore)$|(^|/)(\.DS_Store|\.env)$' <<<"$entries" ||
  die "a key, certificate or stray file is in it"
unzip -q "$ipa" -d "$tmp/x"
[ -z "$(find "$tmp/x" -type l)" ] || die "a symbolic link is in it"
app="$tmp/x/Payload/FerrisIDEA.app"

value() { plutil -extract "$1" raw -o - "$app/Info.plist" 2>/dev/null || true; }
[ "$(value CFBundleShortVersionString)" = "$version" ] || die "version is not $version"
[ "$(value CFBundleVersion)" = "$build" ] || die "build number is not $build"
[ "$(value CFBundleIdentifier)" = dev.ferrisidea.mobile ] || die "unexpected bundle identifier"
[ "$(value DTPlatformName)" = iphoneos ] || die "not built for a device"
[ -f "$app/PrivacyInfo.xcprivacy" ] && [ -f "$app/Assets.car" ] || die "privacy manifest or assets missing"

# Every program in the bundle: arm64 for iOS, signed by nobody (the linker's ad-hoc mark at most).
programs=0
while IFS= read -r f; do
  [[ "$(file -b "$f")" == *Mach-O* ]] || continue
  programs=$((programs + 1))
  [ "$(lipo -archs "$f")" = arm64 ] || die "a program is not arm64 only"
  [ "$(vtool -show-build "$f" | awk '$1 == "platform" {print $2}')" = IOS ] || die "a program is not for iOS"
  if signature="$(codesign -dvv "$f" 2>&1)"; then
    grep -qx 'Signature=adhoc' <<<"$signature" && grep -qx 'TeamIdentifier=not set' <<<"$signature" ||
      die "a program is signed with an identity"
    [ -z "$(codesign -d --entitlements - --xml "$f" 2>/dev/null)" ] || die "a program carries entitlements"
  else
    grep -q 'not signed at all' <<<"$signature" || die "a program's signature cannot be read"
  fi
done < <(find "$app" -type f)
[ "$programs" -ge 1 ] || die "no program in the app"

# Plists may be binary (names in UTF-16): their XML form is searched too.
mkdir "$tmp/xml"
n=0
while IFS= read -r f; do
  n=$((n + 1))
  plutil -convert xml1 -o "$tmp/xml/$n" "$f" || die "a property list cannot be read"
done < <(find "$app" -type f \( -name '*.plist' -o -name '*.xcprivacy' -o -name '*.strings' \))

# The words that must not be in the file, gathered on this Mac.
{
  printf '%s\n' "$HOME/" "$root/" "${FERRIS_IDEA_PRIVATE_WORDS:-}"
  full="$(id -F 2>/dev/null || true)"
  printf '%s\n' "$full"
  [[ "$full" != *" "* ]] || printf '%s\n' "${full##* }"
  git -C "$root" config user.email || true
  git -C "$root" config user.name || true
  identities="$(security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*) [0-9A-F]\{40\} "\(.*\)"$/\1/p')"
  sed -n 's/.*(\([A-Z0-9]\{10\}\))$/\1/p' <<<"$identities"
  sed -n 's/^[^:]*: \(.*\) ([A-Z0-9]\{10\})$/\1/p' <<<"$identities"
  for p in "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"/*.mobileprovision \
    "$HOME/Library/MobileDevice/Provisioning Profiles"/*.mobileprovision; do
    [ -f "$p" ] || continue
    xml="$(security cms -D -i "$p" 2>/dev/null)" || continue
    plutil -extract TeamName raw -o - - <<<"$xml" 2>/dev/null || true
    plutil -extract TeamIdentifier.0 raw -o - - <<<"$xml" 2>/dev/null || true
  done
} | awk 'length >= 4' | sort -u >"$tmp/words"

refuse() { # $1 what was found, the rest: grep options. Names the file, never the match.
  local what="$1" hits status=0
  shift
  hits="$(cd "$tmp" && LC_ALL=C grep -r -a -l "$@" x xml)" || status=$?
  [ "$status" = 1 ] && return 0
  [ "$status" = 0 ] || die "the files cannot be searched"
  die "$what in: $(head -n 5 <<<"$hits" | tr '\n' ' ')"
}
refuse "a name, team or folder of the building Mac" -i -F -f "$tmp/words"
refuse "a home folder path" -E '/(Users|home)/[A-Za-z0-9._-]+/'
refuse "a signing certificate or team entitlement" -E \
  'Apple (Development|Distribution): |iPhone (Developer|Distribution): |com\.apple\.developer\.team-identifier'
refuse "the debug build's self-test" -F SELFTEST
status=0
(cd "$tmp" && find x xml -type f -exec perl -0777 -ne '
  # One pattern at a time: perl then skips ahead to its fixed text, far faster on a large program.
  if (/-----BEGIN [A-Z ]*PRIVATE KEY-----\s+[A-Za-z0-9+\/=]{40}/ || /gh[pousr]_[A-Za-z0-9]{36}/ ||
      /github_pat_\w{60}/ || /AKIA[0-9A-Z]{16}/ || /sk-ant-[\w-]{40}/ || /glpat-[\w-]{20}/ ||
      /xox[baprs]-\d{9,}-/) {
    print STDERR "check-ios-unsigned-ipa: a secret in: $ARGV\n"; $found = 1 }
  END { exit($found ? 1 : 0) }' {} +) || status=$?
[ "$status" = 0 ] || die "secrets found"

echo "ok: $name, version $version, build $build, unsigned arm64 iOS app, no profile, team, names or secrets"
