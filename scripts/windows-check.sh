#!/bin/sh
# Compile check of the workspace for Windows without Microsoft tools (ADR-0036 phase W1).
#
#   windows-check.sh            check every crate; fails if one does not compile for Windows
#   windows-check.sh --all      the same, crate by crate, with a table of the results
#   windows-check.sh <crate>... check the named packages (for example ferris-idea-core)
#
# Uses the Rust target `x86_64-pc-windows-gnu` (`rustup target add x86_64-pc-windows-gnu`) and, for
# the crates with C or C++ code (tree-sitter and its grammars, ring, SQLite, DuckDB, ODPI-C), the
# compiler of an unpacked LLVM-MinGW release (Apache-2.0 with LLVM exception, no licence to accept):
# $LLVM_MINGW_DIR, else ~/Tools/windows-port/llvm-mingw/<version> of build-backends.sh. Without it
# only the crates in CLEAN are checked, which need no C compiler, and the script says so. Downloads
# nothing beyond the crates Cargo.lock already names. The programs shipped are built with MSVC, so
# this check finds missing code, not differences between the two (docs/architecture/WINDOWS_PORT.md).
# Only the libraries and programs are checked; the tests are Unix-only in many places and follow in
# phase W2. Crates in WITH_TESTS are checked with their tests too, because their tests run on
# Windows only (ferris-idea-win-acl, ADR-0036 D3).
set -eu
cd "$(dirname "$0")/.."

TARGET=x86_64-pc-windows-gnu

# Crates that need no C compiler: all that is checked without LLVM-MinGW.
CLEAN="ferris-idea-claude-link ferris-idea-core ferris-idea-debugger ferris-idea-editor \
ferris-idea-http ferris-idea-plugins ferris-idea-profiler ferris-idea-refactoring \
ferris-idea-sandbox ferris-idea-session ferris-idea-terminal ferris-idea-ui ferris-idea-uidriver \
ferris-idea-vault ferris-idea-win-acl"

# Crates whose tests are checked too (they run on Windows only, so nothing else compiles them).
WITH_TESTS="ferris-idea-win-acl"

if ! rustup target list --installed 2>/dev/null | grep -qx "$TARGET"; then
  echo "windows-check: the Rust target $TARGET is missing (rustup target add $TARGET)" >&2
  exit 2
fi

version=$(sed -n 's/^LLVM_MINGW_VERSION=//p' scripts/build-backends.sh)
mingw=${LLVM_MINGW_DIR:-$HOME/Tools/windows-port/llvm-mingw/$version}
have_c=0
if [ -x "$mingw/bin/x86_64-w64-mingw32-clang" ]; then
  have_c=1
  PATH="$mingw/bin:$PATH"
  export PATH
  export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-clang
  export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-clang++
  export AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-ar
fi

all=0
packages=""
for a in "$@"; do
  case "$a" in
    --all) all=1 ;;
    -h|--help) sed -n '2,19p' "$0"; exit 0 ;;
    -*) echo "windows-check: unknown option $a" >&2; exit 2 ;;
    *) packages="$packages $a" ;;
  esac
done
if [ "$all" = 1 ]; then
  packages=$(cargo metadata --no-deps --format-version 1 \
    | python3 -I -c 'import json,sys; print(" ".join(sorted(p["name"] for p in json.load(sys.stdin)["packages"])))')
elif [ -z "$packages" ] && [ "$have_c" = 1 ]; then
  cargo check --locked --workspace --keep-going --target "$TARGET" \
    --message-format short
  cargo check --locked -p ferris-idea-win-acl --all-targets --target "$TARGET" --message-format short
  echo "windows-check: every crate compiles for $TARGET"
  exit 0
elif [ -z "$packages" ]; then
  echo "windows-check: no LLVM-MinGW in $mingw: only the crates without C code are checked" >&2
  packages=$CLEAN
fi

log=$(mktemp "${TMPDIR:-/tmp}/windows-check.XXXXXX")
trap 'rm -f "$log"' EXIT INT TERM

failed=0
printf '%-28s %s\n' "crate" "result ($TARGET)"
for p in $packages; do
  targets=""
  case " $WITH_TESTS " in
    *" $p "*) targets="--all-targets" ;;
  esac
  # shellcheck disable=SC2086 # $targets is empty or one flag
  if cargo check -p "$p" --target "$TARGET" $targets --message-format short >"$log" 2>&1; then
    printf '%-28s %s\n' "$p" "ok"
    continue
  fi
  c_crates=$(sed -n 's/^error: failed to run custom build command for `\([^ ]*\) .*/\1/p' "$log" \
    | sort -u | tr '\n' ' ')
  rust_errors=$(grep -c ': error\[\|: error:' "$log" || true)
  if [ -n "$c_crates" ] && [ "$rust_errors" = 0 ]; then
    printf '%-28s %s\n' "$p" "needs C: $c_crates"
  else
    printf '%-28s %s\n' "$p" "$rust_errors Rust errors"
    grep ': error' "$log" | head -5 | sed 's/^/    /'
  fi
  case " $CLEAN " in
    *" $p "*) failed=1 ;;
    *) if [ "$have_c" = 1 ]; then failed=1; fi ;;
  esac
done

if [ "$failed" = 1 ]; then
  echo "windows-check: a crate does not compile for Windows" >&2
  exit 1
fi
