#!/usr/bin/env bash
# A release bundle (.aab) of the Android app (M17.4). Local only: nothing is uploaded.
#   scripts/release-android.sh            build the core (scripts/build-mobile.sh android), then the bundle
#   scripts/release-android.sh --no-core  with the core already in mobile/android/generated
# The version is the workspace's (Cargo.toml): versionName X.Y.Z, versionCode X*1000000 + Y*1000 + Z
# (mobile/android/app/build.gradle.kts), the same number as the iOS build number.
# Signing: the upload key lives outside the repository and is never written by this script.
#   FERRIS_IDEA_ANDROID_RELEASE_STORE           the keystore (PKCS12 or JKS)
#   FERRIS_IDEA_ANDROID_RELEASE_ALIAS           the key's alias
#   FERRIS_IDEA_ANDROID_RELEASE_STORE_PASSWORD  its password
#   FERRIS_IDEA_ANDROID_RELEASE_KEY_PASSWORD    the key's password, if it differs
# or FERRIS_IDEA_ANDROID_RELEASE_PROPERTIES, the path of a properties file with storeFile, keyAlias,
# storePassword and keyPassword (a variable wins over the file). Without a key the bundle is built
# unsigned and the script says so.
# Output: mobile/android/build/release (ignored by Git).
set -euo pipefail
cd "$(dirname "$0")/.."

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

out=mobile/android/build/release
rm -rf "$out" mobile/android/app/build/outputs/bundle/release
mkdir -p "$out"
"$gradle" -q -p mobile/android bundleRelease
aab="$out/ferris-idea-$version.aab"
cp mobile/android/app/build/outputs/bundle/release/app-release.aab "$aab"

if unzip -l "$aab" | grep -qE 'META-INF/[^/]+\.(RSA|EC|DSA)$'; then
  # Not -strict: an upload key is self-signed by design, which -strict counts as an error.
  jarsigner -verify "$aab" | grep -q '^jar verified' || die "the bundle's signature does not verify"
  echo "built and signed: $aab (version $version)"
else
  echo "built UNSIGNED: $aab (version $version). No upload key is configured (see the variables" \
    "at the top of this script); a store accepts only a signed bundle."
fi
