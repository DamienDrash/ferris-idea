# README structure

**Status:** v8 · 2026-12-27 · The README is the entrance, not the manual. v1 to v7 (2026-10-31 to
2026-12-22) carried everything a reader may want to know and grew to 1,663 lines; what they held is on
the [website](https://damiendrash.github.io/ferris-idea/), in [CONTRIBUTING.md](../../CONTRIBUTING.md)
and in [How Ferris IDEA is made](../HOW_IT_IS_MADE.md).

## The reader

Somebody with 30 seconds. After the first screens they know what Ferris IDEA is, whether it runs on their
system, how to install it, and what is not finished. For everything else the README has a link.

The README has about 300 lines at most, and no `<details>` blocks. A text that needs a fold belongs on
the website. Before a section goes, its content has a home, and a limit is never unpublished in between.

## Sections

| Section | Content | Rule |
|---|---|---|
| Head | the MCP registry comment on the first line, banner, name, one sentence, the target with the count compared side by side, at most five badges, one row of links, the languages | link only to things that exist; every badge true and verifiable (DESIGN_SYSTEM §8) |
| Status box | `> [!WARNING]`: the two stable workflows, the verified platform, who wrote the code, no external review | four plain sentences, a link to Status |
| Picture | the main window, one `<picture>` | real screenshot, see [images](../images/README.md) |
| What it is | two short paragraphs and the short independence line | a coined term such as "harness" is not used here |
| Try It in the Browser | the link to the page with the sample project, and what it is not | only while the page is online; the limits stand beside the link |
| Install | the macOS command, a line per other system | only live channels; details on the install page |
| What's New | the current minor version, its date, three to five lines | replaced at each minor version; links to What's new and the changelog |
| Status | what the status words mean, what is in progress | the full list of limits has one home, the page "Status and known limits" |
| What You Can Do | a few lines per area, each with a status word and a link to its guide | |
| Connect Your Agent | one command that starts from the installed program, one real refusal, what `run` means | the caution stays; the exact tool count with its version is written by `scripts/version.py` |
| Use It, or Not Yet | who should try it, who should not yet | in the reader's terms |
| How It Compares | what the count means, links to the parity and comparison pages | no table of another product here |
| Documentation | links by intent | |
| How It Is Built | who writes, who decides, the contact | link to HOW_IT_IS_MADE.md |
| Contributing, Support | a few sentences each | sponsoring unlocks nothing |
| License | summary in the license's own terms, name and logo, third-party notices | says that it is a summary |
| Independent Project Notice | text from BRAND_GUIDELINES.md §6 | mandatory |
| Acknowledgements | one paragraph and the link to the list | plain text, no logos |

Headings: Title Case for every H2 (CONTENT_STYLE_GUIDE §2).

**Anchors.** People and registries link to sections. When a section is renamed or merged, the section
that now answers the question gets the old name as `<a id="old-name"></a>` above its heading.

## Rendering rules for GitHub

- Works in light and dark mode: images through `<picture>` with a `prefers-color-scheme` source, or
  one image that reads on both. The wordmark and the horizontal logo are for dark surfaces only
  and are not used on their own in the README; the banner carries the wordmark in its own dark and
  light variants (BRAND_GUIDELINES §4).
- Only assets from `docs/design/assets/`, `docs/images/` and `docs/media/demos/`. No external image
  hosts except the badge services of DESIGN_SYSTEM §8.
- Every image has alt text and a caption that says what is seen, and when and with which build it was taken.
- Tables have at most three columns.
- No comment in the source that asks for a missing picture or output: that is an issue.
- No emoji. Status is always a word.

## Checklist before merging a README change

- [ ] Every "Works" item runs in the current release (tests or command).
- [ ] No planned feature written in present tense.
- [ ] Every number appears once and is right for the release named beside it.
- [ ] The agent section claims no more than SPEC-0053 and SPEC-0012 state.
- [ ] No "replace", no superlative, no absolute security statement.
- [ ] Links resolve (`scripts/check-docs.sh`; links to the website by hand).
- [ ] Images have alt text and a caption; nothing is a mock-up.
- [ ] Independence notice present.
