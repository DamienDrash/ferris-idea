# SPEC-0394: Preview beside the code (M23.1)

- **Version:** 6 · **Date:** 2027-01-01
- **Changes in 6:** a table that does not fit beside the code stands below it, as in the approved pattern (3, AK-25): version 5 asked only how wide
  the editor's group is, never how wide the table is, so at 1440x900 the last columns of a small CSV file lay outside the pane. A table that is
  too wide even there has a bar to roll it sideways, and the wheel rolls its rows alone (33). A drawing has the icon of a picture (30).
- **Changes in 5:** nearer to the approved pattern: a small picture stands in the line of its text (12), code in a line has a surface (10), the
  tree counts in words (13), signs before the name, the fault and what is shown (30, 31); in a low preview the rows around it are closer, so
  that its buttons fit at 1100x760 with text of twice the size too (30, AK-23).
- **Changes in 4:** a picture keeps the button of the top bar, with Code and Split marked as not possible (3, 28, AK-19); without a
  preview the button's place stays free, so nothing beside it moves (28); how the menu is used by keyboard (28), as in the approved pattern.
- **Changes in 3:** the preview stands beside the code from 800 px on, no longer from 860 (3, AK-22): the Project panel takes a third of the
  window (SPEC-0061), so a window of 1440 px leaves the editor about 853 px, and the approved pattern shows both side by side there; AK-23.
- **Changes in 2:** the Project Owner approved the pattern of the preview with one change of place: the choice of the view is one button of the
  top bar, the row of file tabs carries nothing of it (behaviours 3 to 5, 28, 29). The caret's line and its part of the preview are
  marked together instead of scrolling together (7); a row above and a line below the preview (30, 31); a fault with one certain repair (32).
- **Sources:** GEN; STD (CommonMark 0.31 and GitHub's tables, task lists and strikethrough; JSON, RFC 8259; JSON Lines;
  CSV, RFC 4180; SVG 1.1 and the static part of SVG 2; PNG, JPEG, GIF, WebP);
  [SPEC-0326](SPEC-0326-mobile-core-and-ios-client.md) v13 behaviours 76 to 80 (the Markdown reader, links, images),
  [SPEC-0278](SPEC-0278-project-trust-and-safe-mode.md) (safe mode), [SPEC-0220](SPEC-0220-document-registry.md) (unsaved text),
  [SPEC-0059](SPEC-0059-project-tree-and-tabs.md) behaviour 17 (preview tab), [SPEC-0112](SPEC-0112-split-editors.md) (split editors),
  [SPEC-0369](SPEC-0369-localised-user-interface.md) (languages), [SPEC-0006](SPEC-0006-mcp-server.md) (MCP),
  [SPEC-0061](SPEC-0061-window-chrome.md) (top bar, areas), ADR-0007 (nothing is sent), ADR-0008. No observation of the reference.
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

   Every other file opens as before and has no choice of views. A picture is known by its first bytes, not by its ending: a `.png` that
   holds a JPEG is shown and named as JPEG; one that holds none of the four says so. [GEN]
2. **From the text in the editor.** The preview shows the text as it stands in the editor, unsaved changes too, never an older
   copy of the disk. A picture is read from the disk again when its file changes. [SPEC-0220]

### Three views

3. **Code**, **Split** (the code left, the preview right) and **Preview**. Where the editor's group is narrower than 800 px, at 100 % text
   size, Split puts the preview below the code, both at full width; the larger the text, the earlier. A table, of CSV or JSON, that is wider than the preview would be beside the code with equal halves stands below it too, in a group
   of any width. It then stays there, whatever is typed, until the group gets another width or the file is closed, so that it does not jump to and fro; where the
   person draws the dividing line never turns the view. A picture is always a
   preview: Code and Split are not possible for it, and the menu says so (28). The row of the file tabs belongs to the files alone and carries nothing of the preview. [GEN]
4. **What a file opens in:** Code, until the person chooses another view. The choice is remembered per kind of file (Markdown, JSON, CSV,
   SVG): it holds for every file of this kind, open now or opened later, in every project, and is kept with the settings of the IDE. [GEN]
5. **By mouse alone:** the button of the top bar (28); the line between code and preview is dragged, a double click on it makes both halves
   equal. **By keyboard alone:** Alt+Shift+4 Code, Alt+Shift+5 Split, Alt+Shift+P Preview (macOS ⌥⌘4, 5, 6), the same three in the
   View menu and in Find Action, all of them rebindable. No third digit serves outside macOS: two actions of the bundled
   keymap begin with Alt+Shift+6, and Alt+Shift+9 arrives from a German keyboard as Alt+Shift+0 (SPEC-0028 behaviour 21). The preview is an area of its own for the keys of the next and the previous area (SPEC-0061); inside it Tab goes
   through its buttons, its content and its links, the arrows, Page Up, Page Down, Home and End move, and Escape goes to the code in Split. The dividing line
   takes the focus with Tab; the arrow keys move it, Return makes both halves equal. [GEN]
6. **Focus.** Switching the view never takes the focus out of the editor's area: it stays in the code while code is shown and
   goes to the preview when only that is shown. Caret, selection and undo of the code are the same after any switch. [GEN]
7. **Going together.** In Split the caret's line and its part of the preview (a block, a row of a table, a JSON node, a CSV row) carry the same mark, a bar and a
   surface, on both sides. When the caret changes its line or the text changes, the preview scrolls as little as brings that part into view, also at the end
   of a long document; scrolling the code alone moves nothing. A click in the preview on a block, node or row puts the caret on its line and leaves the
   focus in the preview; the arrows in a tree or a table do the same. [GEN]
8. **While typing** the preview is renewed 150 ms after the last key and at the latest every second, off the window's thread;
   typing never waits for it. A newer text drops the result of an older one. The scroll position and the open nodes stay. When the
   text cannot be read at the moment, the last good preview stays and is named as older; when there was none, what stands before the fault is shown and
   named as a part. [GEN]
9. **In a preview tab** (SPEC-0059 behaviour 17) the views work the same; choosing a view keeps the tab no more than looking at
   the file does. [GEN]

### Its place in the window

28. **One button in the top bar** opens a menu with the three views. It is the leftmost of the right group and is there only while the
    file in front has a preview. Its place stays free otherwise, and it is as wide as its longest word, so that nothing else in the bar ever moves. It shows the present view as a page: lines of code in Code, a page divided
    into lines of code and a finished page (heading, picture, text) in Split, the finished page in Preview; beside it the word, as at the other
    buttons, and without words the tip and the name say **Show this file as: Split**. Each entry of the menu has its own picture, its word, one
    short line and its key; the present one is ticked. For a picture Code and Split are marked as not possible and their line says why. By keyboard the
    button is reached with Tab and opened with Return or Space; the arrows, Home and End move in the menu, Return and Space choose, Escape closes
    it and leaves the focus on the button. [Project Owner, 2026-12-30]
29. **Switching previews off.** One setting, **Preview beside the code** (on), takes the button, the three actions, their keys and their entries in the View menu away;
    text files then open as code only. A picture by itself still opens, since there is no code to show instead. The menu of the button
    has **Turn Off Previews**; the status bar then says so and offers **Undo**. [Project Owner, 2026-12-30]
30. **One row above the preview,** of fixed height, chosen by the kind of file and never by its state, so nothing jumps: the file's icon (a drawing has that of a picture) and name, and its tools (Tree | Table;
    separator and header; Fit, 100 %, +, −; Show Pictures). A narrow preview has two rows, a very narrow one three; in one lower than 220 px these rows and the line below are closer. No text in it is cut: a sentence has shorter wordings, the longest that fits is taken, and
    the whole is its tip and its name for a screen reader. [GEN]
31. **One line below the preview** says the truth about what is shown, at every size, with a sign before it (a check mark, a clock for
    an older text, a warning for a part): the present text, same as saved; what was typed and is not saved yet; older, from before the fault; or only the part
    before the fault; and beside it what was counted (pictures, links, rows). It never says that something is shown that is not. [GEN]
32. **A fault in JSON** stands in the row above in place of the name, behind the sign of an error and, where there is one row, behind its buttons: what is wrong, **Go to Line n**, and one repair only where exactly one is certain. That is a missing
    comma between two entries: **Put the Comma In** writes it directly after the entry before it, as one ordinary edit with its own undo. [GEN]

### Markdown

10. **The document** is that of SPEC-0326 behaviours 76 to 78, from the same reader: headings, text with its styles, nested
    lists, tasks, quotes, tables with their alignment, code in the editor's colours, rules. Code within a line stands on a surface of its own. Raw HTML is shown as its
    source. Tables and code scroll sideways by themselves. Tasks are not ticked in the preview. [STD]
11. **Links** are resolved as in SPEC-0326 behaviour 79, by the same code: a heading scrolls there, a file of the project opens in
    a tab, a web or mail address is shown whole with its host and opens only after **Open**, everything else is refused with its
    reason. The preview asks the network nothing. [rule 12]
12. **Pictures in a document** come only from files inside the project: the path with every link of the file system
    resolved must lie below the project's folder. PNG, JPEG, GIF, WebP and SVG are drawn, no wider than the page, with the
    limits of behaviours 18 and 19. A picture stands where it stands in its paragraph: in the line of its text, in the middle of the
    line's height, and on a line of its own when there is no room beside the words; others, and those from the web, stay a link with the description as text, and a web picture
    says **Not loaded: from the web**. At most 200 pictures of a document are drawn. [rule 12]

### JSON

13. **Tree:** objects and arrays fold; each row has the key and the value; an object and an array say in words how much they hold, `{3 names}` and `[1 entry]`. Keys stand in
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

33. **A table wider than the preview** has a bar below its rows that shows which part is in view. **By mouse alone** its thumb is dragged, and a click beside the
    thumb rolls by the width shown; **by keyboard alone** Left and Right roll the table. So every column is reached, also one that only a row
    with too many cells has. The wheel rolls the rows alone and never the columns with them; rolled sideways, the columns follow. A table that fits has no bar. [GEN]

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
- **AK-15** (window) Code, Split and Preview, the dividing line, the tree, the table, a link, the repair of a fault and the picture's size are each used once
  by mouse alone and once by keyboard alone, opened and left; caret and undo are unchanged.
- **AK-16** (window) Typing in Split changes the preview, keeps its place and the time per key stays within SPEC-0260's budget.
- **AK-17** (window) Every text follows the window's language.
- **AK-18** (window) The view chosen for one file is the view of the next file of its kind and of no other kind, also after a restart; a file of
  a kind without a choice opens as Code.
- **AK-19** (window) The button of the top bar is there only for a file with a preview, names the present view, and its menu switches, ticks and turns previews off,
  once by mouse alone and once by keyboard alone; for a picture Code and Split cannot be chosen; the buttons beside it stand at the same place with a preview,
  without one and in every view; Undo brings previews back. Switched off, neither button nor entries nor keys are left, and a picture still opens.
- **AK-20** (window) The caret's line and its block, node or row are marked on both sides after typing, after moving the caret and after a click in
  the preview; at the last line of a long document its block is in view.
- **AK-21** Given an array with a comma missing between two entries, then the fault has one repair, and the text after it reads without a fault; a missing bracket,
  key, colon or value has none.
- **AK-22** (window) The preview stands below the code in a group narrower than 800 px and beside it in a wider one; with the Project panel at its first
  width they stand side by side in a window of 1440x900 at 100 %.
- **AK-23** (window) With the system's fonts, dark and light, in English and German, at 1440x900 and 1100x760, nothing needed of the preview
  is cut; at twice the text size too.
- **AK-24** (window) Given a small picture between two words, then it stands between them, in the middle of their line; the mark and a click hold
  for the whole paragraph.
- **AK-25** (window) Given a CSV file whose table is wider than half of a group of more than 800 px, then it stands below the code with all its columns in view, and a narrow
  one beside it; typing that makes the table narrow again leaves it there, a wider group puts it beside the code, and dragging the dividing line does neither. Given a table
  too wide for the whole group, then its last column is reached once by mouse alone and once by keyboard alone.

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
