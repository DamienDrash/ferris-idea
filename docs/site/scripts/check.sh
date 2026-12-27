#!/bin/sh
# The check of the documentation site, run by CI on every change and before a commit that touches
# docs/site/: exactly the locked dependencies, their audit, the generated references, the build,
# the links and Content-Security-Policy of every built page, and what search engines read of it.
#
#   docs/site/scripts/check.sh                    the program from the latest public release
#   FERRIS_IDEA_BIN=<path> docs/site/scripts/check.sh   the program you built
set -eu
cd "$(dirname "$0")/.."
export ASTRO_TELEMETRY_DISABLED=1
npm ci --no-audit --no-fund
npm audit --audit-level=moderate
npm run gen
npm run build
node scripts/check-links.mjs dist
node scripts/check-seo.mjs dist
