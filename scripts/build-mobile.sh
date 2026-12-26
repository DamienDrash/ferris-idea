#!/usr/bin/env bash
# Builds the mobile core (crates/mobile) and its bindings (ADR-0029, SPEC-0326).
#   scripts/build-mobile.sh ios       iOS device + simulator libraries, Swift bindings, XCFramework
#   scripts/build-mobile.sh android   arm64 Android library, Kotlin bindings
#   scripts/build-mobile.sh android-test   the core's loopback tests as an arm64 Android program
#   scripts/build-mobile.sh android-apk    the above, then the debug APK and an unsigned release APK
#                                          (plus a copy signed with a throwaway key for emulators)
#                                          into $FERRIS_IDEA_APK_DIR (default mobile/android/build/apk)
# Output goes to mobile/ios/Generated and mobile/android/generated (both ignored by Git).
set -euo pipefail
# Variables under the former name (IDECRAFT_*) still count while today's is not set. rebrand:keep
for former in $(env | sed -n 's/^IDECRAFT_\([A-Za-z0-9_]*\)=.*/\1/p'); do # rebrand:keep
  eval "[ -n \"\${FERRIS_IDEA_$former+x}\" ] || { FERRIS_IDEA_$former=\$IDECRAFT_$former; export FERRIS_IDEA_$former; }" # rebrand:keep
done

cd "$(dirname "$0")/.."
target_dir="${CARGO_TARGET_DIR:-target}"
profile="${MOBILE_PROFILE:-release}"
flag=()
[ "$profile" = release ] && flag=(--release)

. scripts/release-paths.sh
# A release core names no folder of the build machine. $1: target triple, the rest: its other rustc flags.
target_flags() {
  local triple="$1"
  shift
  if [ "$profile" = release ]; then
    remap_build_paths "$triple" "$target_dir" "$@"
  elif [ $# -gt 0 ]; then
    export "CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<"$triple")_RUSTFLAGS=$*"
  fi
}

bindgen() {
  # $1 language, $2 output folder. The metadata comes from a host build of the library.
  cargo build -p ferris-idea-mobile
  cargo run -q -p ferris-idea-mobile --features bindgen --bin uniffi-bindgen -- generate \
    --library "$target_dir/debug/libferris_idea_mobile.dylib" --language "$1" --out-dir "$2"
}

fonts() {
  # JetBrains Mono for code in the apps, the desktop's own copy with its licence (OFL-1.1,
  # SPEC-0382 behaviour 3). $1: folder for the font files, $2: folder for the licence.
  local src=crates/workbench/fonts
  mkdir -p "$1" "$2"
  cp "$src/JetBrainsMono-Regular.ttf" "$1/jetbrains_mono_regular.ttf"
  cp "$src/JetBrainsMono-Bold.ttf" "$1/jetbrains_mono_bold.ttf"
  cp "$src/OFL.txt" "$2/JetBrainsMono-OFL.txt"
}

ios() {
  local out=mobile/ios/Generated
  rm -rf "$out"
  mkdir -p "$out/headers"
  fonts "$out/Fonts" "$out/Fonts"
  for t in aarch64-apple-ios aarch64-apple-ios-sim; do
    target_flags "$t"
    cargo build -p ferris-idea-mobile ${flag[@]+"${flag[@]}"} --target "$t"
  done
  bindgen swift "$out"
  # The desktop's New UI icons as an asset catalogue (SPEC-0382 behaviour 4).
  python3 -I scripts/mobile-icons.py "$out/Icons.xcassets"
  # The app icon from the brand's master (M17.4).
  python3 -I scripts/mobile-app-icon.py "$out/AppIcon.xcassets"
  cp "$out"/ferris_idea_mobileFFI.h "$out/headers/"
  cp "$out"/ferris_idea_mobileFFI.modulemap "$out/headers/module.modulemap"
  xcodebuild -create-xcframework \
    -library "$target_dir/aarch64-apple-ios/$profile/libferris_idea_mobile.a" -headers "$out/headers" \
    -library "$target_dir/aarch64-apple-ios-sim/$profile/libferris_idea_mobile.a" -headers "$out/headers" \
    -output "$out/FerrisIDEACore.xcframework"
  echo "built: aarch64-apple-ios, aarch64-apple-ios-sim -> $out"
}

android_env() {
  local sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
  local ndk="${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* | sort -V | tail -1)}"
  local bin="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin"
  [ -x "$bin/aarch64-linux-android26-clang" ] || { echo "no Android NDK at $ndk" >&2; exit 1; }
  export ANDROID_NDK_HOME="$ndk" ANDROID_NDK_ROOT="$ndk"
  export PATH="$bin:$PATH"
  export CC_aarch64_linux_android="$bin/aarch64-linux-android26-clang"
  export AR_aarch64_linux_android="$bin/llvm-ar"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android26-clang"
  # Segments aligned to 16 KB pages, which Play asks of native code and NDK 27 does not do by itself.
  target_flags aarch64-linux-android -C link-arg=-Wl,-z,max-page-size=16384
}

android_test() {
  android_env
  cargo test -p ferris-idea-mobile --test paired --no-run --target aarch64-linux-android
}

android() {
  android_env
  local out=mobile/android/generated
  rm -rf "$out"
  mkdir -p "$out/jniLibs/arm64-v8a"
  cargo build -p ferris-idea-mobile ${flag[@]+"${flag[@]}"} --target aarch64-linux-android "$@"
  cp "$target_dir/aarch64-linux-android/$profile/libferris_idea_mobile.so" "$out/jniLibs/arm64-v8a/"
  bindgen kotlin "$out/kotlin"
  fonts "$out/res/font" "$out/assets"
  # The desktop's New UI icons as vector drawables (SPEC-0382 behaviour 4).
  python3 -I scripts/mobile-icons.py --android "$out/res" "$out/kotlin/dev/ferrisidea/mobile"
  # CPython for the local mode (SPEC-0379): the pinned python.org release, checked by digest.
  scripts/fetch-android-python.sh
  echo "built: aarch64-linux-android -> $out"
}

android_apk() {
  # The app needs Gradle 8.9 or later and JDK 17; nothing is downloaded but its dependencies and
  # the pinned CPython release (scripts/fetch-android-python.sh).
  local gradle="${GRADLE:-gradle}"
  command -v "$gradle" >/dev/null || { echo "no gradle on PATH (8.9 or later)" >&2; exit 1; }
  android
  local sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
  local tools
  tools="$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)"
  local out="${FERRIS_IDEA_APK_DIR:-mobile/android/build/apk}"
  # A throwaway signing key per build, in a private temp folder that is removed on exit: never the
  # shared ~/.android/debug.keystore, never a key in the repository.
  # Global, not local: the EXIT trap runs after this function has returned.
  apk_keys="$(mktemp -d "${TMPDIR:-/tmp}/ferris-idea-apk-key.XXXXXX")"
  chmod 700 "$apk_keys"
  trap 'rm -rf "$apk_keys"' EXIT
  FERRIS_IDEA_ANDROID_STORE="$apk_keys/throwaway.p12"
  FERRIS_IDEA_ANDROID_STORE_PASSWORD="$(openssl rand -hex 24)"
  export FERRIS_IDEA_ANDROID_STORE FERRIS_IDEA_ANDROID_STORE_PASSWORD ANDROID_HOME="$sdk"
  keytool -genkeypair -keystore "$FERRIS_IDEA_ANDROID_STORE" -storetype PKCS12 \
    -storepass:env FERRIS_IDEA_ANDROID_STORE_PASSWORD -keypass:env FERRIS_IDEA_ANDROID_STORE_PASSWORD \
    -alias ferris-idea-throwaway -keyalg EC -groupname secp256r1 -validity 30 \
    -dname "CN=Ferris IDEA throwaway build key" >/dev/null 2>&1
  "$gradle" -q -p mobile/android testDebugUnitTest assembleDebug assembleRelease
  mkdir -p "$out"
  cp mobile/android/app/build/outputs/apk/debug/app-debug.apk "$out/ferris-idea-debug.apk"
  cp mobile/android/app/build/outputs/apk/release/app-release-unsigned.apk \
    "$out/ferris-idea-release-unsigned.apk"
  # The same release, signed with the throwaway key only so that an emulator can install it.
  "$tools/apksigner" sign --ks "$FERRIS_IDEA_ANDROID_STORE" \
    --ks-pass env:FERRIS_IDEA_ANDROID_STORE_PASSWORD --ks-key-alias ferris-idea-throwaway \
    --out "$out/ferris-idea-release-throwaway-signed.apk" "$out/ferris-idea-release-unsigned.apk"
  rm -f "$out"/*.idsig
  ls -l "$out"
}

case "${1:-}" in
  ios) ios ;;
  android) shift; android "$@" ;;
  android-test) android_test ;;
  android-apk) android_apk ;;
  *) echo "usage: $0 ios|android|android-test|android-apk" >&2; exit 2 ;;
esac
