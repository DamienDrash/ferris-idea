#!/usr/bin/env bash
# A release bundle (.aab, for a store) and a release APK (for installing directly) of the Android
# app (M17.4). Local only: nothing is uploaded.
#   scripts/release-android.sh            build the core (scripts/build-mobile.sh android), then both
#   scripts/release-android.sh --no-core  with the core already in mobile/android/generated
# The version is the workspace's (Cargo.toml): versionName X.Y.Z, versionCode X*1000000 + Y*1000 + Z
# (mobile/android/app/build.gradle.kts), the same number as the iOS build number.
# Signing: the upload key lives outside the repository and is never written by this script.
#   FERRIS_IDEA_ANDROID_RELEASE_STORE           the keystore (PKCS12 or JKS)
#   FERRIS_IDEA_ANDROID_RELEASE_ALIAS           the key's alias
#   FERRIS_IDEA_ANDROID_RELEASE_STORE_PASSWORD  its password
#   FERRIS_IDEA_ANDROID_RELEASE_KEY_PASSWORD    the key's password, if it differs
# or FERRIS_IDEA_ANDROID_RELEASE_PROPERTIES, the path of a properties file with storeFile, keyAlias,
# storePassword and keyPassword (a variable wins over the file). Without a key both are built
# unsigned and the script says so; the APK's name then ends in -unsigned.
# Output: mobile/android/build/release (ignored by Git).
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/release-paths.sh

die() { echo "release-android: $*" >&2; exit 1; }
gradle="${GRADLE:-gradle}"
command -v "$gradle" >/dev/null || die "no gradle on PATH (8.9 or later)"
command -v jarsigner >/dev/null || die "jarsigner is missing (JDK 17)"
version="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)"
[ -n "$version" ] || die "no version in Cargo.toml"

if [ "${1:-}" != --no-core ]; then
  scripts/build-mobile.sh android
fi
[ -d mobile/android/generated/jniLibs ] || die "no core: run without --no-core"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
apksigner="$(find "$ANDROID_HOME/build-tools" -name apksigner -type f | sort -V | tail -1)"
[ -n "$apksigner" ] || die "no apksigner in the Android SDK's build-tools"

# A release holds neither a folder of the build machine nor the debug build's self-test. The files
# in an .aab or .apk are compressed, so their contents go into one file for the check: unpacked side
# by side they would overwrite each other, as shortened resource names differ only in case.
tmp="$(mktemp -d "${TMPDIR:-/tmp}/ferris-idea-android.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
check_contents() {
  local contents="$tmp/${1##*/}.contents"
  unzip -p "$1" >"$contents" || die "cannot read $1"
  [ "$(unzip -l "$1" | grep -c 'classes[0-9]*\.dex$')" != 0 ] || die "$1 holds no program"
  check_build_paths "$contents" || die "$1 did not pass the check for build paths (reason above)"
  # The self-test's log prefix and intent extras; OpenSSL's own SELFTEST_FAILURE is no sign of it.
  ! grep -qaE 'SELFTEST |selftest_(address|code|local)' "$contents" || die "$1 holds the debug build's self-test"
}

out=mobile/android/build/release
outputs=mobile/android/app/build/outputs
rm -rf "$out" "$outputs/bundle/release" "$outputs/apk/release"
mkdir -p "$out"
"$gradle" -q -p mobile/android bundleRelease assembleRelease
aab="$out/ferris-idea-$version.aab"
cp "$outputs/bundle/release/app-release.aab" "$aab"
check_contents "$aab"

if unzip -l "$aab" | grep -cE 'META-INF/[^/]+\.(RSA|EC|DSA)$' >/dev/null; then
  # Not -strict: an upload key is self-signed by design, which -strict counts as an error.
  jarsigner -verify "$aab" | grep -c '^jar verified' >/dev/null || die "the bundle's signature does not verify"
  echo "built and signed: $aab (version $version)"
else
  echo "built UNSIGNED: $aab (version $version). No upload key is configured (see the variables" \
    "at the top of this script); a store accepts only a signed bundle."
fi

# Gradle names the APK after what it did: app-release.apk is signed, app-release-unsigned.apk is not.
if [ -f "$outputs/apk/release/app-release.apk" ]; then
  apk="$out/ferris-idea-$version-android-arm64.apk"
  cp "$outputs/apk/release/app-release.apk" "$apk"
  "$apksigner" verify "$apk" || die "the APK's signature does not verify"
  check_contents "$apk"
  echo "built and signed: $apk (version $version)"
  "$apksigner" verify --print-certs "$apk" | grep -i 'certificate SHA-256 digest'
else
  apk="$out/ferris-idea-$version-android-arm64-unsigned.apk"
  cp "$outputs/apk/release/app-release-unsigned.apk" "$apk"
  if "$apksigner" verify "$apk" >/dev/null 2>&1; then die "$apk should be unsigned, but has a signature"; fi
  check_contents "$apk"
  echo "built UNSIGNED: $apk (version $version). Android does not install an unsigned APK."
fi
(cd "$out" && shasum -a 256 "${apk##*/}" | tee "${apk##*/}.sha256")
