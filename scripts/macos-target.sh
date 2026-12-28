#!/bin/sh
# The processor a macOS bundle is built for (SPEC-0282 behaviours 1a and 14a). Sourced by
# scripts/bundle-macos.sh and scripts/release-macos.sh, which build and check with the same answer.
#
# Without a target the build is Cargo's native one, into <target>/<profile>. CARGO_BUILD_TARGET, or
# --target of the two scripts, which sets it, names one of the two macOS targets; Cargo then builds
# into <target>/<triple>/<profile>.

# macos_target: sets rust_triple and expected_arch (the name lipo uses); exports the oldest macOS
# version of an explicit Intel build.
# shellcheck disable=SC2034 # the scripts that source this file read both
macos_target() {
  # rustc's host, not `uname -m`: an Intel toolchain on Apple silicon builds Intel programs.
  rust_triple="${CARGO_BUILD_TARGET:-$(rustc -vV | sed -n 's/^host: //p')}"
  case "$rust_triple" in
    aarch64-apple-darwin) expected_arch=arm64 ;;
    x86_64-apple-darwin) expected_arch=x86_64 ;;
    *) echo "error: '$rust_triple' is no macOS target; use aarch64-apple-darwin or x86_64-apple-darwin" >&2; return 1 ;;
  esac
  # Rust's own default for Intel is macOS 10.12, which nothing here is tested or meant for: the same
  # oldest version as on Apple silicon. It ends up in the program and so in the Info.plist.
  if [ "${CARGO_BUILD_TARGET:-}" = x86_64-apple-darwin ]; then
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
  fi
}

# cannot_start <arch> <program>: true only when the program is for another processor and macOS refuses
# to run it (an Intel program without Rosetta: the shell's exit code 126). A program that starts and
# fails is not excused, and nothing is installed.
cannot_start() {
  [ "$1" != "$(uname -m)" ] || return 1
  mt_status=0
  # In a shell of its own: under `set -e` the /bin/sh of macOS gives 1 instead of 126 here.
  /bin/sh -c '"$1" --version' sh "$2" >/dev/null 2>&1 || mt_status=$?
  [ "$mt_status" = 126 ]
}
