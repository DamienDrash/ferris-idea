# ADR-0039: Documentation website: generator, build and hosting

- **Status:** accepted · **Version:** 1 · **Date:** 2026-12-04 · the Project Owner approved a public
  documentation website on 2026-12-04
- **Related:** [ADR-0007](0007-no-restrictions.md) (no telemetry),
  [BRAND_GUIDELINES.md](../design/BRAND_GUIDELINES.md), [DESIGN_SYSTEM.md](../design/DESIGN_SYSTEM.md),
  [CONTENT_STYLE_GUIDE.md](../design/CONTENT_STYLE_GUIDE.md), [docs/site/README.md](../site/README.md)

## Context

The README is the project's only manual. It has grown to some 1,500 lines, and features keep
arriving faster than one page can explain them: languages, databases, remote work, rooms, AI chat
and agents, tickets and boards, profiling, the HTTP client, plugins. Users need task-oriented guides
per use case, and references that are always true for a version: more than 400 MCP tools with their
arguments, several hundred shortcuts, every command of the program.

A documentation website has its own risks. It must not track readers (ADR-0007 holds for
everything the project publishes), it must not load code from third parties, and its build is new
supply chain. Its references must not drift from the program.

## Decision

1. **Generator: Astro Starlight**, pinned to exact versions (`astro` 7.4.13, `@astrojs/starlight`
   0.43.1, `@astrojs/markdown-satteri` 0.4.10, the fonts Inter and JetBrains Mono from Fontsource
   5.3.0), with `package-lock.json` and `npm ci`. Starlight brings what a large manual needs and
   would otherwise be written by hand: full-text search built at build time (Pagefind, no server, no
   third party), MDX for interactive components, translations, accessible navigation, and a light
   and a dark theme. mdBook was the alternative: no Node toolchain, but no component model for the
   interactive references and tours.
2. **Where it lives:** `docs/site/` in the development repository, exported unchanged with the
   public tree. Pages are `.mdx` files under `docs/site/src/content/docs/`, arranged by the Diátaxis
   model: Get started, Guides by use case, Reference, Explanation, plus questions and the changelog.
3. **Generated references:** the MCP tool list and each tool's page come from the released
   program's own `tools/list` and `ferris-idea capabilities --json`; the command line from its
   `--help`; the shortcuts from the bundled keymap files and `docs/research/KEYMAP_COVERAGE.md`;
   the changelog from `CHANGELOG.md`; colours and fonts from `docs/design/tokens.json`. Nothing of
   it is committed, so nothing can go stale: `docs/site/scripts/gen.mjs` writes it before every
   build. The cost calculator's prices are a data file checked against `docs/COMPARISON.md` at
   build time; the build fails when the two differ. The program is the latest public release,
   downloaded at build time and checked against its `SHA256SUMS`, so the site describes what a
   reader can install.
4. **No tracking, no third parties:** no analytics, no cookies, no fonts or scripts from other
   origins. Astro's own usage statistics are switched off in every script
   (`ASTRO_TELEMETRY_DISABLED=1`). Every page carries a Content-Security-Policy as a `<meta>` tag
   with the SHA-256 of each of its inline scripts and `'self'` for the rest; styles allow
   `'unsafe-inline'` because Starlight sets style attributes, which cannot run code. Pagefind needs
   `'wasm-unsafe-eval'`. The reader's choices (theme, operating system of the commands) stay in
   the browser's storage.
5. **Supply chain:** dependencies of dependencies run no install scripts (`ignore-scripts`), the
   lock file pins every package with its integrity hash, `npm audit` fails the check at moderate
   severity and above, and the build needs no native image library (images are committed in their
   final size and served as they are).
6. **Build and hosting:** GitHub Pages of the public repository, from a workflow there
   (`docs/public/overrides/.github/workflows/pages.yml` in this repository): every action pinned
   by commit id, the run's own token only, `contents: read` for the build and `pages: write` with
   `id-token: write` for the deploy job alone. It builds on every pull request (build, links,
   Content-Security-Policy, audit) and deploys on pushes to `main` and on published releases. The
   site's address is `https://damiendrash.github.io/ferris-idea/`; a custom domain later changes
   `SITE_URL` and `SITE_BASE` only.
7. **Media:** screenshots and tours are real frames of the application, taken through its own UI
   driver (`ferris-idea drive screenshot`, `docs/site/scripts/record-tour.py`), with the build and
   date in their caption (DESIGN_SYSTEM.md §5). Never images of other products.

## Consequences

- The first Node toolchain of the project. It touches only `docs/site/`; the Rust workspace,
  its gate and its releases do not depend on it. The development repository's gate runs
  documents checks only (`scripts/check-docs.sh`); the site check (`docs/site/scripts/check.sh`)
  runs on the Mac before a commit and on every pull request of the public repository. Running it
  in the development repository's gate needs Node there.
- Dependency updates of the site are pull requests of their own, with the audit green.
- A guide is published once its `draft: true` is removed; drafts never reach the built site.
