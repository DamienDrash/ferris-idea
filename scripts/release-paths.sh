#!/bin/sh
# Keeps the paths of the build machine out of release programs: panic messages and `__FILE__` in C
# and C++ carry source paths, and those hold the home folder's name. Sourced by
# scripts/release-macos.sh, scripts/build-mobile.sh and scripts/release-ios.sh; called directly it
# only checks:
#   scripts/release-paths.sh <file or folder>   exit code 1 if a file in it names the home folder or the
#                                               sources, 2 if it cannot be checked

# remap_build_paths <triple> <target folder> [other rustc flags]: exports the compiler flags of one
# target, for Rust and, through the cc crate, for C and C++.
remap_build_paths() {
  rp_triple="$1"
  mkdir -p "$2"
  rp_target=$(cd "$2" && pwd -P)
  shift 2
  rp_flags="$*"
  rp_cflags=""
  rp_cargo=$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)
  rp_src=$(pwd -P)
  # These variables are split at spaces, so a path with one cannot be replaced.
  case "$rp_src$rp_cargo$rp_target$(rustc --print sysroot)" in
    *" "*) echo "error: the source, target, Cargo or Rust folder has a space in its name" >&2; return 1 ;;
  esac
  # Of several prefixes that match, the last one counts: the target folder may lie in the sources.
  for rp_pair in "$(rustc --print sysroot)=/build/rust" "$rp_cargo=/build/cargo" \
    "$rp_src=/build/ferris-idea" "$rp_target=/build/target"; do
    rp_flags="$rp_flags --remap-path-prefix=$rp_pair"
    rp_cflags="$rp_cflags -ffile-prefix-map=$rp_pair"
  done
  rp_name=$(printf '%s' "$rp_triple" | tr '-' '_')
  rp_upper=$(printf '%s' "$rp_name" | tr '[:lower:]' '[:upper:]')
  export "CARGO_TARGET_${rp_upper}_RUSTFLAGS=${rp_flags# }"
  export "CFLAGS_$rp_name=${rp_cflags# }" "CXXFLAGS_$rp_name=${rp_cflags# }"
}

# check_build_paths <file or folder>: 1 if a file names the home folder or the source folder, 2 if
# that cannot be told (missing, empty or unreadable input). It says which. A search of the bytes, not
# `strings`: that one reads a Java class file (0xCAFEBABE) as a broken universal binary.
check_build_paths() {
  [ -e "$1" ] || { echo "error: cannot check $1: it does not exist" >&2; return 2; }
  [ -n "$(find "$1" -type f -size +0 2>/dev/null | head -n 1)" ] ||
    { echo "error: cannot check $1: no file with content in it" >&2; return 2; }
  # grep: 0 found, 1 nothing found, more is an error, which must not pass as "nothing found".
  # shellcheck disable=SC2016 # the inner shell expands these
  if ! rp_hits=$(find "$1" -type f -exec sh -c '
    home="$1" src="$2"; shift 2; failed=0
    for file; do
      LC_ALL=C grep -a -q -F -e "$home/" -e "$src/" "$file"
      case $? in 0) printf "%s\n" "$file" ;; 1) ;; *) failed=1 ;; esac
    done
    exit $failed' sh "$HOME" "$(pwd -P)" {} +); then
    echo "error: cannot check $1: a file or folder in it cannot be read" >&2
    return 2
  fi
  [ -z "$rp_hits" ] || {
    echo "error: files in $1 name folders of the build machine:" >&2
    printf '%s\n' "$rp_hits" | head -n 10 >&2
    return 1
  }
}

case "$0" in
  */release-paths.sh)
    [ $# = 1 ] || { echo "usage: $0 <file or folder>" >&2; exit 2; }
    check_build_paths "$1" || exit $?
    echo "no path of the build machine in $1"
    ;;
esac
