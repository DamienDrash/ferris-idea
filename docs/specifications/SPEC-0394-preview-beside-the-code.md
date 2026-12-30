# SPEC-0394: Preview beside the code (M23.1)

- **Version:** 1 · **Date:** 2026-12-30
- **Sources:** GEN; STD (CommonMark 0.31 and GitHub's tables, task lists and strikethrough; JSON, RFC 8259; JSON Lines;
  CSV, RFC 4180; SVG 1.1 and the static part of SVG 2; PNG, JPEG, GIF, WebP);
  [SPEC-0326](SPEC-0326-mobile-core-and-ios-client.md) v13 behaviours 76 to 80 (the Markdown reader, links, images),
  [SPEC-0278](SPEC-0278-project-trust-and-safe-mode.md) (safe mode), [SPEC-0220](SPEC-0220-document-registry.md) (unsaved text),
  [SPEC-0059](SPEC-0059-project-tree-and-tabs.md) behaviour 17 (preview tab), [SPEC-0112](SPEC-0112-split-editors.md) (split editors),
  [SPEC-0369](SPEC-0369-localised-user-interface.md) (languages), [SPEC-0006](SPEC-0006-mcp-server.md) (MCP),
  ADR-0007 (nothing is sent), ADR-0008. No observation of the reference.
- **Feature matrix rows:** M23.1

## Purpose

A person who writes a README, checks a JSON answer or a CSV export, or looks at an icon sees the result beside the text,
without another program. Everything is drawn by Ferris IDEA itself: there is no web view, nothing in a file runs, and
nothing is fetched.

## Behaviour

### File kinds

1. **By the name's ending**, upper or lower case:

   | Kind | Endings | Preview |
   |---|---|---|
   | Markdown | `md`, `markdown` | document |
   | JSON | `json`, `jsonc`, `jsonl`, `ndjson`, `geojson`, `webmanifest` | tree, and a table where the data has rows |
   | CSV | `csv`, `tsv` | table |
   | Vector picture | `svg` | picture, with its text as the code |
   | Picture | `png`, `jpg`, `jpeg`, `gif`, `webp` | picture only; there is no code to show |

   Every other file opens as before and has no switch. A picture is known by its first bytes, not by its ending: a `.png` that
   holds a JPEG is shown and named as JPEG; one that holds none of the four says so. [GEN]
2. **From the text in the editor.** The preview shows the text as it stands in the editor, unsaved changes too, never an older
   copy of the disk. A picture is read from the disk again when its file changes. [SPEC-0220]

### Three views

3. **Code**, **Split** (code left, preview right) and **Preview** are three buttons with these words at the right end of the
   editor's top line; the chosen one is marked, not by colour alone. In a group narrower than 560 px Split puts the preview
   below the code. A picture has no buttons. [GEN]
4. **What a file opens in:** Code, until the person chooses another view; the choice is kept per file for as long as its tab
   lives and is stored with the project's window state. A picture opens as a preview. [GEN]
5. **By mouse alone:** the three buttons; the line between code and preview is dragged, a double click on it makes both halves
   equal. **By keyboard alone:** Alt+Shift+4 Code, Alt+Shift+5 Split, Alt+Shift+6 Preview (macOS ⌥⌘4, 5, 6; free in the bundled
   keymaps on 2026-12-30, checked again before they are taken), the same three in the View menu and in Find Action, all of
   them rebindable; the keys for the next area and Tab reach the preview, Escape goes from it to the code, or to the
   editor's tab when only the preview is shown. The line is moved from the keyboard with the arrow keys while it has the
   focus. [GEN]
6. **Focus.** Switching the view never takes the focus out of the editor's area: it stays in the code while code is shown and
   goes to the preview when only that is shown. Caret, selection and undo of the code are the same after any switch. [GEN]
7. **Going together.** In Split a Markdown preview follows the first line shown in the code, and the code follows the
   preview; only the side the person scrolls leads, so that neither pulls the other back. A click in the preview on a block
   puts the caret on its line. A JSON node or CSV row that is chosen does the same, without moving the focus. A
   setting (**Scroll code and preview together**, on) switches the scrolling off. [GEN]
8. **While typing** the preview is renewed 150 ms after the last key and at the latest every second, off the window's thread;
   typing never waits for it. A newer text drops the result of an older one. The scroll position and the open nodes stay. A
   text that cannot be read at the moment leaves the last good preview, marked as such with the line of the fault. [GEN]
9. **In a preview tab** (SPEC-0059 behaviour 17) the views work the same; choosing a view keeps the tab no more than looking at
   the file does. [GEN]

### Markdown

10. **The document** is that of SPEC-0326 behaviours 76 to 78, from the same reader: headings, text with its styles, nested
    lists, tasks, quotes, tables with their alignment, code in the editor's colours, rules. Raw HTML is shown as its
    source. Tables and code scroll sideways by themselves. Tasks are not ticked in the preview. [STD]
11. **Links** are resolved as in SPEC-0326 behaviour 79, by the same code: a heading scrolls there, a file of the project opens in
    a tab, a web or mail address is shown whole with its host and opens only after **Open**, everything else is refused with its
    reason. The preview asks the network nothing. [rule 12]
12. **Pictures in a document** come only from files inside the project: the path with every link of the file system
    resolved must lie below the project's folder. PNG, JPEG, GIF, WebP and SVG are drawn, no wider than the page, with the
    limits of behaviours 18 and 19; others, and those from the web, stay a link with the description as text, and a web picture
    says **Not loaded: from the web**. At most 200 pictures of a document are drawn. [rule 12]

### JSON

13. **Tree:** objects and arrays fold; each row has the key, the value and, folded, the number of entries. Keys stand in
    the file's order, a key given twice is shown twice and marked. Numbers and strings are shown as the file writes them, so no
    digit is lost; control and invisible characters are shown as escapes. A value over 200 characters is shortened in its row.
    `jsonl` and `ndjson` are one array with a value per line. Comments and commas before a closing bracket are accepted and
    said once: **Not strict JSON**. [STD, GEN]
14. **Table:** any array with entries can be shown as a table. Entries that are objects give a column per key, in the
    order in which the keys first come; an entry that is not an object stands in a column **Value**; a missing key is an empty
    cell and differs from `null`. Nested values are shown as `{3}` or `[5]`. The switch **Tree | Table** chooses; Table begins with
    the outermost array, or with the only array of the outermost object, and with the chosen array when one is chosen. [GEN]

### CSV

15. **Table:** quotes, doubled quotes and line breaks inside quotes as in RFC 4180. The separator (comma, semicolon, tab or
    bar) is the one that divides the first lines most evenly, `tsv` begins with the tab; the person can choose another. The
    first row is the header unless one of its cells is empty, a number, or there twice; a switch **First row is the header**
    changes it. A row with fewer or more cells than the header is kept whole and marked. Columns whose cells are all numbers
    stand to the right. Values are shown, never evaluated: `=1+1` is that text. [STD, GEN]
16. A quote that is not closed ends at the end of the text; the table says in which line it began. [GEN]

### Pictures

17. **Picture:** shown whole, never enlarged beyond its own size at first, on a checkerboard where it is transparent, with kind,
    size in pixels and size of the file. **Fit**, **100 %**, **+** and **−** as buttons, Ctrl (macOS ⌘) with + − 0 and with the wheel;
    dragging and the arrow keys move it. Of an animated picture the first frame is shown and the preview says so. [GEN]
18. **Before a picture is decoded** its first bytes must be those of one of the four kinds and its header must name at most 40 million pixels
    and 16,384 pixels a side; the file has at most 10 MiB in a document and 50 MiB by itself. The decoder gets a memory limit of its own. A damaged
    picture is a sentence, never a crash. [rule 12]
19. **SVG** is drawn as a still picture:
    - scripts, event attributes, animation, `foreignObject` and links do nothing;
    - no reference leaves the file: pictures, style sheets and fonts from a file or an address are left out, and the
      preview says how many pictures were; an entity from outside is never read, and a text that uses one is refused with its line; pictures inside the file (`data:`) are drawn when they are PNG, JPEG, GIF or WebP
      within behaviour 18, all together at most 40 million pixels; an SVG inside an SVG is left out;
    - text uses the fonts of the computer;
    - at most 5 MiB, 100,000 elements after its repetitions (`use`, patterns, markers) are written out, 256 levels, and a
      drawing of at most 4096 pixels a side. What a drawing would cost is counted first: every shape, mask, clip,
      filter and transparent group by the surface it covers. More than 4 billion pixels together are refused before
      anything is drawn, so that a small file cannot keep the computer busy. [STD, rule 12]

### Limits

20. **A file over a limit has no preview and says so with the number**; the code is there as always.

    | Kind | Largest text | At most |
    |---|---|---|
    | Markdown | 1 MiB | 5000 blocks (SPEC-0326 behaviour 78) |
    | JSON | 20 MiB | 1,000,000 values, 512 levels; a table of 200 columns |
    | CSV | 50 MiB | 1,000,000 rows, 1000 columns |

    What is shown only in part says so and how much. Only the rows on screen are drawn. [GEN]
21. **One at a time.** For each file one reading runs and one waits; a reading that is not done after a second shows
    **Preparing preview…**, and the view can be left at any time. [GEN]

### Safe mode

22. In a project that is not trusted the same previews are shown, since none of them runs, writes or fetches anything. As a further
    guard the pictures inside a document are not drawn there: each is its description, with one button **Show Pictures** for
    the document, for as long as its tab lives. A picture or SVG the person opens by itself is drawn. The button gives no trust.
    [SPEC-0278, rule 12]

### For agents

23. **MCP tool `preview_file`** reads what the preview shows, as data: `path`, `view` (`document`, `tree`, `table`, `picture`; by default
    the first of the kind), for JSON `at` (a JSON Pointer, RFC 6901), and `offset` and `limit` (100 by default, at most 1000) for blocks,
    entries and rows. A picture gives kind and size, not its pixels: seeing and operating a preview is M23.4, with a right
    of its own. It takes the unsaved text of an open file, only reads, needs no right beyond reading the project, refuses paths outside
    it, and marks its text as the project's, not as instructions. [ADR-0008]
24. The three views are actions, so an agent with the right to run actions switches them as a person does. [ADR-0008]

### Words, screen readers, sizes

25. Every text of the window is a message in English, German, Simplified Chinese and Bulgarian. [SPEC-0369]
26. For a screen reader the preview is a document, tree, table or image with a name; headings are headings with their level, a
    tree row says its level and whether it is open, a cell its column, a picture its description or its file name. [GEN]
27. From 1100x760, dark and light, at 200 % text size too, nothing needed is cut. [GEN]

## Acceptance criteria

- **AK-1** Each ending of behaviour 1 gives its kind in any case, every other none; a picture is named by its bytes.
- **AK-2** Given `{"b":1,"a":12345678901234567890,"b":2}`, then the tree has three rows in this order, the number has all its digits
  and the second `b` is marked; comments and a last comma are read and said.
- **AK-3** Given JSON cut off at any byte, then it is read or refused with a line inside the text, without a crash; 100,000 open brackets are refused by depth.
- **AK-4** Given an array of objects with different keys, a `null`, a number and a nested array, then the columns, empty cells and
  short forms are those of behaviour 14.
- **AK-5** Given CSV with quoted separators, doubled quotes, line breaks in cells, CRLF and a byte order mark, then the cells are
  right; semicolon, tab and bar are found; ragged rows are whole and marked; an open quote names its line.
- **AK-6** Given 1,000,000 CSV rows, then the first page is read without a string per cell being held.
- **AK-7** Given a header that claims 100,000 x 100,000 pixels in a small file, then it is refused before it is decoded, for each of the
  four kinds; a file cut off at any byte is a sentence.
- **AK-8** Given an SVG with a script, an event attribute, `foreignObject`, a picture from a file beside it, from the web and from an
  absolute path, a style sheet with `@import` and an external entity that is declared, then what is drawn is the same as without them, no
  such file is read, and the number of pictures left out is said.
- **AK-9** Given an SVG whose `use` elements multiply to millions, one with thousands of filters, a pattern or marker that
  repeats itself without end, and one a million units wide, then the last is drawn within the limit and the others are refused quickly.
- **AK-10** Given a document whose picture leads out of the project by `..`, by an absolute path and by a symbolic link, and one from the
  web, then none is read and each is its description.
- **AK-11** The phone's preview and the desktop's give the same blocks and links for the same file, from the same code.
- **AK-12** Given a line of the code, then the block that shows it is found, and back.
- **AK-13** In an untrusted project the pictures of a document are not read before **Show Pictures**.
- **AK-14** `preview_file` gives document, tree, table and picture data in pages, takes unsaved text, refuses a path outside the project.
- **AK-15** (window) Code, Split and Preview, the dividing line, the tree, the table, a link and the picture's size are each used once
  by mouse alone and once by keyboard alone, opened and left; caret and undo are unchanged.
- **AK-16** (window) Typing in Split changes the preview, keeps its place and the time per key stays within SPEC-0260's budget.
- **AK-17** (window) Every text follows the window's language.

## Out of scope

- HTML, CSS, JavaScript, the page of a development server: M23.2, M23.3. Previews that agents see and operate: M23.4.
- Editing in the preview: ticking tasks, changing cells or JSON values. Sorting and filtering a table.
- Playing animations; BMP, ICO, TIFF, AVIF, HEIC, compressed SVG (`svgz`); diagrams and formulas in Markdown.

## Notes for the implementation

- The models have no interface code and live in a crate of their own, `crates/preview`: the picture and SVG libraries then reach
  neither the mobile apps nor `languages`. Resolving a Markdown link moves from `crates/mobile` to `crates/languages`, where both use it.
- `usvg`'s own resolvers read files named by an `<image>`: both are replaced, and a test proves it.
- The view is built last, in `crates/workbench`.

## Known deviations from the reference

None known: the reference was not observed for this.
