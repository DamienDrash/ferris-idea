#!/bin/sh
# Builds the signed, notarized and stapled macOS download of Ferris IDEA (SPEC-0282 v3, behaviours
# 9–15): release build, FerrisIDEA.app signed with a Developer ID Application identity and the
# hardened runtime (scripts/bundle-macos.sh), notarized and stapled; then a DMG with the app,
# signed, notarized and stapled; then the checks Gatekeeper makes, and the DMG's SHA-256.
#
# Without --upload it sends nothing anywhere except to the notary service. With --upload it adds the
# DMG and its .sha256 file to the DRAFT release v<version> of the public repository (SPEC-0282 v6
# behaviour 16): published releases are immutable, so a published release is refused, and the
# draft is published later by the Release workflow's finalize step, which needs the project
# owner's approval. One-time setup and the release steps: docs/RELEASE_MACOS.md.
#
#   release-macos.sh             build, sign, notarize, staple, check; prints commit, version, SHA-256
#   release-macos.sh --check     only the preconditions: clean tree, identity, notary credentials
#                                (with --upload also: the release is a draft without this DMG)
#   release-macos.sh --upload    as the first form, then add the DMG to the draft release
#   release-macos.sh --out DIR   where the DMG goes (default: <target>/release-macos)
#   release-macos.sh --target T  build for T, x86_64-apple-darwin (the optional Intel download) or
#                                aarch64-apple-darwin, like CARGO_BUILD_TARGET=T; else this Mac's own
#
# Read from the environment at run time, never stored or printed:
#   FERRIS_IDEA_SIGN_IDENTITY    name or SHA-1 of a "Developer ID Application" identity in the keychain
#   FERRIS_IDEA_NOTARY_PROFILE   a profile stored with `xcrun notarytool store-credentials`, or
#   FERRIS_IDEA_NOTARY_KEY, FERRIS_IDEA_NOTARY_KEY_ID, FERRIS_IDEA_NOTARY_ISSUER
#                             an App Store Connect API key: path of the .p8 file (readable by its
#                             owner only), key ID and issuer ID
#   FERRIS_IDEA_RELEASE_REPO     repository of the release for --upload (default DamienDrash/ferris-idea)
set -eu
# Variables under the former name (IDECRAFT_*) still count while today's is not set. rebrand:keep
for former in $(env | sed -n 's/^IDECRAFT_\([A-Za-z0-9_]*\)=.*/\1/p'); do # rebrand:keep
  eval "[ -n \"\${FERRIS_IDEA_$former+x}\" ] || { FERRIS_IDEA_$former=\$IDECRAFT_$former; export FERRIS_IDEA_$former; }" # rebrand:keep
done
export FERRIS_IDEA_NO_TAKEOVER=1 # the programs this script starts never move the user's settings folder (SPEC-0356)
cd "$(dirname "$0")/.."
. scripts/release-paths.sh
. scripts/macos-target.sh

check_only=0
upload=0
target="${CARGO_TARGET_DIR:-target}"
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --check) check_only=1 ;;
    --upload) upload=1 ;;
    --out) out="$2"; shift ;;
    --target) export CARGO_BUILD_TARGET="$2"; shift ;;
    *) echo "usage: $0 [--check] [--upload] [--out DIR] [--target TRIPLE]" >&2; exit 2 ;;
  esac
  shift
done
out="${out:-$target/release-macos}"

fail() { echo "error: $*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

[ "$(uname -s)" = Darwin ] || fail "the macOS download is built on macOS"
macos_target || exit 1
for tool in codesign hdiutil ditto shasum spctl security; do
  command -v "$tool" >/dev/null || fail "$tool not found"
done
xcrun --find notarytool >/dev/null 2>&1 || fail "xcrun notarytool not found (install Xcode or its command line tools)"
xcrun --find stapler >/dev/null 2>&1 || fail "xcrun stapler not found"

# 1. A clean tree, so the download is exactly the commit it names (behaviour 9).
[ -z "$(git status --porcelain --untracked-files=normal)" ] ||
  fail "uncommitted or untracked changes; commit or remove them first (git status)"
commit=$(git rev-parse HEAD)
version=$(cargo pkgid -p ferris-idea | sed 's/.*[#@]//')
case "$version" in [0-9]*.[0-9]*.[0-9]*) ;; *) fail "cannot read the version from Cargo: $version" ;; esac
tag_note="tag v$version is on this commit"
[ "$(git rev-parse -q --verify "refs/tags/v$version^{commit}" 2>/dev/null || true)" = "$commit" ] ||
  tag_note="warning: tag v$version is not on this commit"

# 2. A Developer ID Application identity (behaviour 10). Matched by SHA-1 or by its full quoted
#    name in the keychain's list of valid signing identities; the kind is the part before ':'.
identity="${FERRIS_IDEA_SIGN_IDENTITY:-}"
[ -n "$identity" ] || fail "FERRIS_IDEA_SIGN_IDENTITY is not set (name or SHA-1 of a Developer ID Application identity)"
kind=$(security find-identity -v -p codesigning | awk -v id="$identity" '
  $1 ~ /^[0-9]+\)$/ {
    name = $0; sub(/^[^"]*"/, "", name); sub(/"[^"]*$/, "", name)
    if ($2 == id || toupper($2) == toupper(id) || name == id) { split(name, part, ":"); print part[1] }
  }' | sort -u)
case "$kind" in
  "Developer ID Application") ;;
  "") fail "no valid signing identity in the keychain matches FERRIS_IDEA_SIGN_IDENTITY" ;;
  *) fail "FERRIS_IDEA_SIGN_IDENTITY is a '$(printf '%s' "$kind" | head -n 1)' identity; a download needs 'Developer ID Application'" ;;
esac

# 3. Notary credentials: a keychain profile or the API-key trio, not both (behaviour 11).
profile="${FERRIS_IDEA_NOTARY_PROFILE:-}"
key="${FERRIS_IDEA_NOTARY_KEY:-}"
key_id="${FERRIS_IDEA_NOTARY_KEY_ID:-}"
issuer="${FERRIS_IDEA_NOTARY_ISSUER:-}"
if [ -n "$profile" ]; then
  [ -z "$key$key_id$issuer" ] || fail "set either FERRIS_IDEA_NOTARY_PROFILE or the FERRIS_IDEA_NOTARY_KEY trio, not both"
  notary_kind="keychain profile"
elif [ -n "$key" ] || [ -n "$key_id" ] || [ -n "$issuer" ]; then
  [ -n "$key" ] && [ -n "$key_id" ] && [ -n "$issuer" ] ||
    fail "FERRIS_IDEA_NOTARY_KEY, FERRIS_IDEA_NOTARY_KEY_ID and FERRIS_IDEA_NOTARY_ISSUER are needed together"
  [ -f "$key" ] || fail "FERRIS_IDEA_NOTARY_KEY does not name a file"
  mode=$(stat -f %Lp "$key")
  case "$mode" in ?00) ;; *) fail "the API key file is readable by others (mode $mode); chmod 600 it" ;; esac
  notary_kind="App Store Connect API key"
else
  fail "no notary credentials: set FERRIS_IDEA_NOTARY_PROFILE, or FERRIS_IDEA_NOTARY_KEY, FERRIS_IDEA_NOTARY_KEY_ID and FERRIS_IDEA_NOTARY_ISSUER"
fi
notarytool() { # notarytool <subcommand> [args …], with the credentials added
  sub="$1"; shift
  if [ -n "$profile" ]; then
    xcrun notarytool "$sub" "$@" --keychain-profile "$profile"
  else
    xcrun notarytool "$sub" "$@" --key "$key" --key-id "$key_id" --issuer "$issuer"
  fi
}

# 4. With --upload: the release v<version> must be a draft (SPEC-0282 v6 behaviour 16). Once a
#    release is published it is immutable: no file can be added or replaced, its tag cannot move.
repo="${FERRIS_IDEA_RELEASE_REPO:-DamienDrash/ferris-idea}"
draft_check() { # draft_check <DMG name>: fails unless v$version on $repo is a draft without it and its checksum
  [ "$(git rev-parse -q --verify "refs/tags/v$version^{commit}" 2>/dev/null || true)" = "$commit" ] ||
    fail "--upload: tag v$version is not on this commit; the DMG of a release is built from the tagged commit"
  is_draft=$(gh release view "v$version" --repo "$repo" --json isDraft --jq .isDraft 2>/dev/null) ||
    fail "--upload: no release v$version on $repo. Push the tag v$version there first: the Release workflow creates the draft (or log in: gh auth status)"
  case "$is_draft" in
    true) ;;
    false) fail "--upload: release v$version on $repo is already published. Published releases are immutable: no file can be added or replaced. Release a new version instead" ;;
    *) fail "--upload: cannot tell whether release v$version on $repo is a draft" ;;
  esac
  names=$(gh release view "v$version" --repo "$repo" --json assets --jq '.assets[].name') ||
    fail "--upload: cannot list the files of release v$version"
  for name in $names; do
    case "$name" in
      "$1" | "$1.sha256") fail "--upload: the draft v$version already has $name; delete it from the draft first (gh release delete-asset v$version $name --repo $repo)" ;;
    esac
  done
}
upload_note="nothing uploaded"
if [ "$upload" = 1 ]; then
  command -v gh >/dev/null || fail "--upload needs the GitHub CLI (gh)"
  draft_check "FerrisIDEA-$version-macos-$expected_arch.dmg"
fi

printf 'commit %s, version %s (%s)\n' "$commit" "$version" "$tag_note"
printf 'identity: %s (from FERRIS_IDEA_SIGN_IDENTITY), notary: %s\n' "$kind" "$notary_kind"
[ "$upload" = 0 ] || printf 'upload: release v%s on %s is a draft without the %s DMG\n' "$version" "$repo" "$expected_arch"
if [ "$check_only" = 1 ]; then
  echo "preconditions met; --check builds, signs and sends nothing"
  exit 0
fi

# Submits a file and waits for the verdict; prints the submission ID and fails unless accepted.
notarize() {
  step "notarize $(basename "$1") (usually a few minutes)"
  result="$work/notary-$(basename "$1").json"
  notarytool submit "$1" --wait --output-format json >"$result" || true
  id=$(plutil -extract id raw "$result" 2>/dev/null || echo "?")
  status=$(plutil -extract status raw "$result" 2>/dev/null || echo "no answer")
  printf 'submission %s: %s\n' "$id" "$status"
  [ "$status" = Accepted ] ||
    fail "notarization of $(basename "$1") was not accepted; details: xcrun notarytool log $id with the same credentials"
}

# Only the script's own working folder is replaced; other files in --out stay.
work="$out/work${CARGO_BUILD_TARGET:+-$CARGO_BUILD_TARGET}"
rm -rf "$work"
mkdir -p "$work"

# 5. Release build, bundle, sign (behaviour 10): scripts/bundle-macos.sh with the identity.
#    The program names no folder of the build machine; checked before anything is notarized.
step "build and sign FerrisIDEA.app"
remap_build_paths "$rust_triple" "$target" || fail "cannot map the build paths"
FERRIS_IDEA_SIGN_IDENTITY="$identity" scripts/bundle-macos.sh --out "$work"
app="$work/FerrisIDEA.app"
check_build_paths "$app" || fail "the app did not pass the check for build paths (reason above)"
arch=$(lipo -archs "$app/Contents/MacOS/ferris-idea") || fail "cannot read the architecture of the app"
[ "$arch" = "$expected_arch" ] || fail "the app is built for $arch, not for $expected_arch"

# 6. Notarize and staple the app, so a copy outside the DMG opens offline too (behaviour 12).
ditto -c -k --keepParent "$app" "$work/FerrisIDEA.zip"
notarize "$work/FerrisIDEA.zip"
xcrun stapler staple -q "$app" || fail "stapling the app failed"

# 7. The DMG: the stapled app and a link to /Applications, compressed, signed (behaviour 13).
step "DMG"
dmg="$out/FerrisIDEA-$version-macos-$arch.dmg"
stage="$work/dmg"
mkdir -p "$stage"
ditto "$app" "$stage/FerrisIDEA.app"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname "Ferris IDEA $version" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg" ||
  fail "hdiutil create failed"
codesign --force --timestamp --sign "$identity" "$dmg" 2>"$work/dmg-sign.log" || {
  sed -E 's/\([A-Z0-9]{10}\)/(<team>)/g; s/[0-9A-Fa-f]{40}/<hash>/g' "$work/dmg-sign.log" >&2
  fail "signing the DMG failed"
}
notarize "$dmg"
xcrun stapler staple -q "$dmg" || fail "stapling the DMG failed"

# 8. Checks (behaviour 14): what Gatekeeper checks on a downloaded file, on the app and on the DMG,
#    and the app inside the DMG as the user gets it. An app this Mac cannot run (Intel without
#    Rosetta) gets every check but the start, and the end of the run says so.
step "checks"
codesign --verify --deep --strict "$app" || fail "app: codesign --verify --deep --strict"
spctl --assess --type execute "$app" || fail "app: Gatekeeper rejects it (spctl --type execute)"
xcrun stapler validate -q "$app" || fail "app: no valid stapled ticket"
codesign --verify --strict "$dmg" || fail "DMG: codesign --verify --strict"
spctl --assess --type open --context context:primary-signature "$dmg" || fail "DMG: Gatekeeper rejects it (spctl --type open)"
xcrun stapler validate -q "$dmg" || fail "DMG: no valid stapled ticket"
mnt="$work/mnt"
mkdir -p "$mnt"
hdiutil attach -quiet -nobrowse -readonly -noautoopen -mountpoint "$mnt" "$dmg" || fail "cannot mount the DMG"
inside=0
start_check() { # the version, then the MCP server of the app in the DMG
  if cannot_start "$arch" "$mnt/FerrisIDEA.app/Contents/MacOS/ferris-idea"; then not_started=1; return 0; fi
  said=$("$mnt/FerrisIDEA.app/Contents/MacOS/ferris-idea" --version) &&
    [ "${said%% (*}" = "ferris-idea $version" ] &&
    # The MCP Bundle of this version starting this app as an MCP client does: handshake, tools and
    # their input schemas, a project folder that does not exist, shutdown (scripts/mcpb/conformance.py).
    python3 -I scripts/mcpb/build.py "$version" "$work/mcpb" >/dev/null &&
    python3 -I scripts/mcpb/conformance.py bundle "$work/mcpb/ferris-idea-mcp-$version.mcpb" \
      --program "$mnt/FerrisIDEA.app/Contents/MacOS/ferris-idea"
}
not_started=0
codesign --verify --deep --strict "$mnt/FerrisIDEA.app" &&
  spctl --assess --type execute "$mnt/FerrisIDEA.app" &&
  xcrun stapler validate -q "$mnt/FerrisIDEA.app" &&
  start_check && inside=1
hdiutil detach -quiet "$mnt" || hdiutil detach -quiet -force "$mnt" || true
[ "$inside" = 1 ] || fail "the app inside the DMG does not pass the checks, does not start, or its MCP server fails the bundle checks"
[ "$(git rev-parse HEAD)" = "$commit" ] || fail "HEAD moved during the build"

sum=$(shasum -a 256 "$dmg" | awk '{print $1}')
printf '%s  %s\n' "$sum" "$(basename "$dmg")" >"$dmg.sha256"
rm -rf "$work"

# 9. With --upload: add the DMG and its checksum to the draft, checked again just before.
if [ "$upload" = 1 ]; then
  step "upload to the draft release v$version on $repo"
  draft_check "$(basename "$dmg")"
  gh release upload "v$version" "$dmg" "$dmg.sha256" --repo "$repo" ||
    fail "the upload to the draft v$version failed; a partly uploaded file is removed with gh release delete-asset"
  upload_note="added to the draft release v$version on $repo"
fi
step "done"
printf 'Ferris IDEA %s from commit %s (%s)\n' "$version" "$commit" "$tag_note"
printf 'artifact: %s\nSHA-256:  %s\n' "$dmg" "$sum"
echo "signed (Developer ID Application, hardened runtime), notarized and stapled; $upload_note"
[ "$not_started" = 0 ] ||
  echo "NOT STARTED: this Mac cannot run $arch programs; the version and the MCP server are unchecked. Open this DMG on a Mac that can before the release is published"
if [ "$upload" = 1 ]; then
  echo "next: check the MCP Bundle on this Mac, then check and publish the release (docs/PACKAGING.md, \"How a release is made\"):"
  echo "  python3 -I scripts/mcpb/mac_check.py draft v$version $repo"
  echo "  gh workflow run release.yml --repo $repo --ref v$version -f action=finalize -f tag=v$version"
  echo "  gh workflow run release.yml --repo $repo --ref v$version -f action=finalize -f tag=v$version -f publish=true"
fi
