#!/bin/sh
# Compile check of the workspace for Windows without Microsoft tools (ADR-0036 phase W1).
#
#   windows-check.sh            check the crates that compile for Windows today; fails if one breaks
#   windows-check.sh --all      check every crate of the workspace and print a table of the results
#   windows-check.sh <crate>... check the named packages (for example ferris-idea-core)
#
# Uses the Rust target `x86_64-pc-windows-gnu` (`rustup target add x86_64-pc-windows-gnu`), with no
# C compiler, no Windows SDK and no licence to accept. Crates whose build scripts compile C or C++
# (tree-sitter and its grammars, ring, SQLite, DuckDB, ODPI-C) stop there and are reported as
# "needs C"; checking them needs MSVC (cargo-xwin or the Build Tools in the Windows VM), which waits
# for the Project Owner's licence consent (ADR-0036 C1). Runs no CI and downloads nothing beyond
# the crates Cargo.lock already names. Only the libraries and programs are checked; the tests are
# Unix-only in many places and follow in phase W2. Crates in WITH_TESTS are checked with their tests
# too, because their tests run on Windows only (ferris-idea-win-acl, ADR-0036 D3).
set -eu
cd "$(dirname "$0")/.."

TARGET=x86_64-pc-windows-gnu

# Crates that compile for Windows today. A change that breaks one of them fails this script; a crate
# that starts compiling is added here (and in docs/architecture/WINDOWS_PORT.md).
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

all=0
packages=""
for a in "$@"; do
  case "$a" in
    --all) all=1 ;;
    -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
    -*) echo "windows-check: unknown option $a" >&2; exit 2 ;;
    *) packages="$packages $a" ;;
  esac
done
if [ "$all" = 1 ]; then
  packages=$(cargo metadata --no-deps --format-version 1 \
    | python3 -I -c 'import json,sys; print(" ".join(sorted(p["name"] for p in json.load(sys.stdin)["packages"])))')
elif [ -z "$packages" ]; then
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
  esac
done

if [ "$failed" = 1 ]; then
  echo "windows-check: a crate that compiled for Windows before does not any more" >&2
  exit 1
fi
