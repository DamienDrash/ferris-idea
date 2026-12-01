#!/bin/sh
# The capability snapshot (ADR-0037, SPEC-0361 behaviours 12 and 13).
#
# `crates/mcp/capabilities.jsonl` pins the contract of every capability: id, version, input and
# output schema, effects, rights, error codes. The test `capabilities::tests::the_snapshot_holds`
# of the MCP crate compares the registry generated from the tool modules with it and fails on a
# breaking change or a removed capability; compatible changes and new capabilities pass and are
# pinned at the daily version cut.
#
# Usage:
#   scripts/capabilities.sh check                 runs the check alone
#   scripts/capabilities.sh update [--major <id>]… [--retire <id>]…
#                                                 writes a new snapshot: compatible changes one
#                                                 minor version up, new capabilities at 1.0.0; a
#                                                 breaking change only for an id named with
#                                                 --major (one major version up), a removed
#                                                 capability only when named with --retire; run
#                                                 at the daily version cut after
#                                                 scripts/changelog.sh assemble
#
# Builds the MCP crate's tests: under the shared build lock where one is in use.
set -eu
cd "$(dirname "$0")/.."

test_snapshot() {
    cargo test -p ferris-idea-mcp --lib capabilities::tests::the_snapshot_holds -- --exact --nocapture
}

case "${1:-}" in
check)
    [ $# -eq 1 ] || { echo "usage: scripts/capabilities.sh check" >&2; exit 2; }
    test_snapshot
    ;;
update)
    shift
    majors=""
    retire=""
    while [ $# -gt 0 ]; do
        case "$1" in
        --major) [ $# -ge 2 ] || { echo "--major needs an id" >&2; exit 2; }; majors="$majors${majors:+,}$2"; shift 2 ;;
        --retire) [ $# -ge 2 ] || { echo "--retire needs an id" >&2; exit 2; }; retire="$retire${retire:+,}$2"; shift 2 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
        esac
    done
    FERRIS_IDEA_CAPABILITIES_UPDATE=1 \
        FERRIS_IDEA_CAPABILITIES_MAJOR="$majors" \
        FERRIS_IDEA_CAPABILITIES_RETIRE="$retire" \
        test_snapshot
    # The new snapshot must pass the check it was written for.
    test_snapshot
    git diff --stat -- crates/mcp/capabilities.jsonl
    ;;
*)
    echo "usage: scripts/capabilities.sh check | update [--major <id>]… [--retire <id>]…" >&2
    exit 2
    ;;
esac
