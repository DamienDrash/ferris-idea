# The Ferris IDEA documentation website

The public manual of Ferris IDEA: install, guides by use case, generated references and
explanations. Built with Astro Starlight into static files and served by GitHub Pages of the public
repository. Decision and constraints: [ADR-0039](../adr/0039-documentation-website.md). How to
write pages for it: [CONTRIBUTING-CONTENT.md](CONTRIBUTING-CONTENT.md).

## Build and preview

Requirements: Node.js 22.23.4 or newer with npm. Nothing is installed globally.

```sh
cd docs/site
npm ci                      # exactly the locked dependencies, no install scripts
npm run gen                 # generated references (needs the program, see below)
npm run dev                 # http://localhost:4321/ferris-idea/ with drafts, reloads on change
npm run build               # the published site in dist/, drafts left out
npm run check:links         # every link, anchor and image of dist/, and each page's CSP
npm run check:seo           # titles, canonical links, languages, sitemap, structured data
npm run check               # all of it, as CI runs it
```

`npm run gen` takes the program from the latest public release: it downloads the DMG (macOS on
Apple Silicon) or the Linux archive once into `.cache/`, checks it against the release's
`SHA256SUMS` and asks it for its tools, capabilities and commands. To document the program you
built, set `FERRIS_IDEA_BIN=/path/to/ferris-idea`; for another release, `FERRIS_IDEA_RELEASE=v1.6.0`.
`npm run gen -- --offline` builds without the program (empty references; never publish that).

The scripts set `ASTRO_TELEMETRY_DISABLED=1`: the site's build sends nothing to anyone. If you call
`npx astro` yourself, set it too.

## What is where

| Path | What it is |
|---|---|
| `src/content/docs/` | the pages (`.mdx`), one folder per section; a page with `draft: true` is not published |
| `src/content/docs/<locale>/` | translated pages (`zh-cn`, `de`, `bg`), each marked with its English source (`docs/TRANSLATIONS.md`); a page without a translation is shown in English |
| `src/locales/<locale>.json` | one translated language: its name, tag, direction, review state, footer notice and sidebar labels; `src/content/i18n/<lang>.json` holds Starlight's interface strings for a language Starlight does not ship |
| `src/sidebar.mjs` | the information architecture: sections and guide groups |
| `src/components/` | the building blocks below; `overrides/` replaces parts of Starlight (the footer) |
| `src/content/tours/<id>/` | a tour: `script.json` (what to record), `tour.json` (what was recorded) and its frames |
| `src/data/` | hand-written data: cost model (checked against `docs/COMPARISON.md`), notes per command |
| `src/generated/` | written by `npm run gen`, not committed |
| `src/styles/` | the theme from the brand tokens, and motion |
| `src/lib/` | the per-page Content-Security-Policy, base-path links, text helpers, the cost model, and what search engines read |
| `scripts/` | `gen.mjs` and its parts, `check-links.mjs`, `check-seo.mjs`, `check.sh`, `record-tour.py` |

## Building blocks

Each is an Astro component with its usage in a comment at the top of its file. All are keyboard
operable, follow `prefers-reduced-motion`, and show their content without JavaScript.

| Component | For | Example page |
|---|---|---|
| `Tour` | a workflow replayed step by step from real frames, with a spotlight on the control each step uses | [Plan work on boards](src/content/docs/guides/planning/boards.mdx), [A tour of the window](src/content/docs/start/window-tour.mdx) |
| `ToolExplorer` | the MCP tools, searchable and filterable; `names` or `domain` for a guide | [MCP tools](src/content/docs/reference/mcp-tools.mdx) |
| `SchemaTable` | a JSON Schema as a table of arguments | every tool page |
| `ShortcutFinder` | shortcuts with a macOS / Linux and Windows switch, search and press-to-find; `ids` for a guide | [Keyboard shortcuts](src/content/docs/reference/keyboard-shortcuts.mdx) |
| `Command` | a command per platform in tabs with copy; the platform choice carries over | [Install](src/content/docs/start/install.mdx) |
| `CostCalculator` | license costs by developers and years | [Costs and comparison](src/content/docs/explanation/comparison.mdx) |
| `FlowDiagram` | a process as stages lit in order, with refusals as branches | [How an agent's call is checked](src/content/docs/explanation/agent-calls.mdx) |
| `CliReference` | every command of the program, from its own help | [Command line](src/content/docs/reference/cli.mdx) |
| `Screenshot` | a real image with the caption the design system asks for | [Home](src/content/docs/index.mdx) |
| `Status` | the five status words, with a shape as well as a colour | [Install](src/content/docs/start/install.mdx) |

Starlight's own components (`Aside` and `:::note`, `Tabs`, `Steps`, `Card`, `LinkCard`,
`FileTree`, `Badge`, `Code`) are available as well.

## Search engines

`src/route-data.ts` writes the head of every page, `src/lib/seo-files.mjs` the sitemap and
`llms.txt` from the built pages, and `scripts/check-seo.mjs` checks both.

- **One original per text.** A page without a translation is shown in English under the language's
  address, names the English page as canonical and is not in the sitemap. `hreflang` lists only
  languages the page is translated into.
- **Titles.** `title` is the heading and the sidebar entry; `seoTitle` in the front matter is the
  title in search results, at most about 45 characters, with " | Ferris IDEA" added. `description` has
  110 to 160 characters. Both are unique.
- **MCP tool pages** whose own text (the tool's and its arguments' descriptions) has fewer than 60
  words carry `noindex`; the list of all tools has the same text. `noindex: true` does it for a page.
- **Dates.** `lastmod` is the day the page's source changed, from the full Git history or from
  `src/data/lastmod.json`; without either, and for generated references, there is none.
- **Site verification.** `SITE_GOOGLE_VERIFICATION` and `SITE_BING_VERIFICATION`, set in the build's
  environment, put the consoles' meta tags on the home page.
- **No robots.txt.** Only the one at the root of the host counts, and this site lives below it.

## Rules the build enforces

- Every internal link, image and `#anchor` resolves (`check-links.mjs`).
- Every page has a Content-Security-Policy with the hashes of its inline scripts; no page loads
  a script, style sheet, font or frame from another origin.
- Every original has a title, description and canonical link of its own, `hreflang` and the sitemap
  name only originals, and the structured data is valid (`check-seo.mjs`).
- Every tour step has a frame, alt text and a caption, and the tour names its build and date.
- The cost model matches `docs/COMPARISON.md`.
- A component given an MCP tool name that the program does not have fails the build.
