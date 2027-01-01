# SPEC-0388: Settings dialog, rebuilt: page tree, search that lands on the control, honest rows, agent rights

- **Version:** 1.8 · **Date:** 2027-01-01 (v1.8: behaviour 65, other projects only with the right for
  them; behaviour 37, an entry of the filter leads to its row) · 2026-12-31 (v1.7: behaviour 48a, AK-17, what only the person presses takes no
  key where a program chose it) · 2026-12-30 (v1.6: behaviours 54 to 56, 58 to 60, 62a and 63, the rights
  page takes rights back and does not grant, the name and the group of every right, the order of the
  projects, paired devices) · 2026-12-30 (v1.5: behaviours 20, 47 and 48, Undo for the switches of Dev
  Containers, where the badge stands, a new address asks before it is taken; v1.4: behaviours 48 and 50, pressing again or leaving the
  row keeps it off, a server that did not start is not shown as on) · 2026-12-29 (v1.3: behaviour 17, the text fields of the AI Assistant page
  keep Apply and Revert) · 2026-12-23 (v1.2: behaviour 70, an outline that can be seen where the
  theme's focus colour cannot; v1.1: behaviours 1 and 1a, leaving the dialog; v1: 2026-12-21)
- **Sources:** GEN (a settings dialog with a page tree, a search, per-row state and reset; common
  knowledge about desktop programs); STD (WCAG 2.2: 1.3.1, 1.4.1, 1.4.3, 1.4.11, 2.1.1, 2.4.3,
  2.4.7, 2.4.11, 2.5.8, 3.2.1, 4.1.2, 4.1.3); the inventory of the dialog as it is today
  (`docs/design/settings/INVENTORY.md`, branch `m25-1-settings-inventory`, commit `5f46cb195`;
  called INV below), the five reviews of M25.1 and the two jury reports of M25.2 (internal design
  documents about Ferris IDEA's own dialog and three own drafts; no reference product was opened
  for any of them); the owner's choice of 2026-12-21; SPEC-0105 (Settings dialog and keymap),
  SPEC-0129, SPEC-0150, SPEC-0337 (pages), SPEC-0002 (`settings.toml`), SPEC-0053 (agent rights),
  SPEC-0278 (trust), ADR-0008, ADR-0009, ADR-0027. No text, name, icon or layout of another
  product is used.
- **Feature matrix rows:** F-002

## Purpose
A person finds any setting by typing their own words, lands on its control without changing
anything by accident, sees for every row where it holds, whether it was changed and whether it
works now, and sees and withdraws what agents may do in every project. No setting of today is
lost. This specification replaces the outline of SPEC-0337 behaviour 1 and the search of SPEC-0105
behaviour 3b; storage (SPEC-0002, SPEC-0129) does not change.

The owner chose on 2026-12-21: the dialog with a page tree as the base; the search and the filters
of the search-first draft; the rights table over all projects; no motto-like group names.

## Terms
- **Row:** one setting with its label, control, help and state. **Row definition:** the data a row
  is drawn from (behaviour 7).
- **Waiting row:** a row that cannot work until another setting is on or a service is chosen.
- **Signpost:** a row for something kept outside Settings, with a button that opens its place.
- **Answer:** a row for something people look for that the product does not have, saying so.
- **Step:** counted as in INV: opening Settings, choosing a page, typing a search text, pressing
  Enter, opening a list, choosing a value, typing a value, pressing a button are one step each.

## Behaviour

### The dialog and its pages
1. **Form.** Settings stays a dialog (ADR-0009) with a search field above a page tree at the
   left, one page at the right and a status line at the foot. Its smallest size is 960 × 560 px;
   at that size nothing is cut off or overlaps. The header has the title "Settings" and a close
   button of 28 × 28 px. The button has the role Button and the name "Close"; it is the last Tab
   stop, and Enter or Space presses it. [GEN]
1a. **On top of the window (v1.1).** While the dialog is open it can be left by mouse alone (the
   close button) and by keyboard alone (Escape, or the close button), whatever was clicked last:
   - It lies on a layer over the whole window. A press or the wheel beside the dialog does nothing
     to the window below: nothing there opens, closes, scrolls or takes the focus.
   - **A press beside the dialog does not close it.** Most settings apply at once, but text typed
     into a field and not applied, a shortcut being recorded and a plugin under review would be
     lost by a stray click. The window's other dialogs do not close on such a press either; popups
     that hold only a choice do.
   - The focus stays in the dialog. Should anything take it to the window below, the next key brings
     it back and acts in the dialog, so Escape always works.
   - Shortcuts and menu items for the window below do nothing; the status line of the window says
     "Close the dialog first". What concerns the window or the program as a whole still works: Quit,
     closing the project, Minimize, Zoom, full screen, the next window, the emergency stops, the
     editor font size and Compact mode.
   - A dialog that opens over Settings has the keys until it closes.

   The same holds for Settings over the Welcome window. [GEN]
2. **Tree.** The tree has four groups and one page without a group, in the order of the table
   "Pages" below: 21 pages. Every page except All Settings stands under a group. A group heading
   is not a page: it cannot be selected and looks different from a page by weight and size, not by
   colour alone. Only the shown page is filled. [GEN]
3. **No empty page.** No page holds fewer than two rows unless it holds a list or table. Every
   page has a heading with its name; a page that mixes scopes has one section per scope. [GEN]
4. **Storage line.** Under the page heading one line names the file or files its rows are written
   to. A row kept in another file than the rest of its page names that file in its help. The two
   outside switches of behaviour 50 name the file they are really written to; a test writes each
   switch and reads that file. [GEN]
5. **Old names.** For every page that was renamed, merged or split, the search knows the old
   title, and the new page shows "Earlier under: <old place>" in its storage line until the second
   minor version after the change. [GEN]
6. **Opening.** The dialog opens on the page shown last in this run of the program, at first on
   Appearance, with the keyboard focus in the search field. `/` and the platform's Find shortcut
   move the focus to the search field from anywhere in the dialog except a text field. [GEN]

### One row everywhere
7. **Row definitions.** Every row is drawn from one definition holding: key, label, help,
   synonyms, scope, default, control kind with range and unit, effect (at once, next start, new
   terminals, files opened later), what it depends on, whether it has a consumer, whether it
   lowers security and what it then exposes. The page, the search index, All Settings, Find Action
   and the MCP tool `ide_settings` read these definitions; no second list of labels exists. A test
   fails for a drawn label that is not in the index and for an index entry that is not drawn. [GEN]
8. **Parts of a row.** Label; control; help under the control in the label's left edge, at most
   two lines and 560 px; state cell with the scope and, when changed, the mark and Reset. Every
   row with a risk, a unit or a term of trade has help. Labels have at most eight words. [GEN]
9. **Scope.** Every row shows exactly one of "This computer", "This project · shared" (kept in
   files of the project) and "This project · only me" (holds for the open project, kept in the
   person's folder). A row whose value a project file overrides (`.editorconfig` over Code Style)
   is read-only, names the file and offers to open it. [GEN]
10. **Changed.** A row whose value differs from its default shows "● Changed" in words and, as
    its accessible description, "changed, default <value>". An unchanged row shows no mark; the
    legend at the foot of the tree and the accessible description "default" say so. [GEN]
11. **Reset only on changed rows.** Reset exists only on a row that is changed. It is drawn at
    its full width with its whole word at every dialog size and is a Tab stop only while present.
    An unchanged row has no Reset and no Tab stop for one. Reset sets the default, names both
    values in the status line and leaves the focus on the row's control. [GEN]
12. **One control per kind.** Yes or no: check box. Two values: two segments. Three to seven
    values: drop-down list, at least 160 px wide (the theme list is a list box that shows all
    themes). Number: field with "−" and "+" and its unit beside it. Text: field of 28 px height.
    Many things: table with its actions as buttons on the row. No value is changeable by keys
    alone, none by pointer alone, and no page carries a line that explains keys; key names stand
    in tooltips. [GEN]
13. **Units and ranges.** Every number shows its unit and refuses a value outside its range with
    the range in the status line: Font size (points, 8–40), Line spacing (1.0–2.0), Right margin
    at column (40–400), Tab limit (1–100), Warn when a session is silent for (15–600 s), Terminal
    lines sent along with a question (steps of 50), Largest chat attachment (1000–200000
    characters), Interface zoom (50–200 %). [GEN]
14. **Controls are drawn.** Check boxes (14 × 14 px, on = accent fill with tick, off = border),
    radio marks and steppers are drawn shapes from the theme and the open icon set (ADR-0009), not
    characters of the font. The chosen segment has its own style and never the look of the default
    button. [GEN]
15. **Target size.** Every control is at least 24 × 24 px in pointer target (WCAG 2.5.8). [STD]
16. **Grid.** Page padding 16 px; label column 200 px; row 28 px; gaps multiples of 4 px; two text
    sizes and two weights; sizes and radii come from the shared metrics, and no page defines a
    width or height of its own. Text content is at most 640 px wide; tables may use the width. [GEN]

### Apply, status line, undo
17. **One apply rule.** Switches, segments and lists apply and save at once. A text or number
    field applies on Enter and on leaving the field; while it differs from the saved value it
    shows "● not applied" beside the label, and Escape in the field restores the saved value. No
    page has an Apply button, no section is a draft. This also holds for the AI pages, with one
    exception (**v1.3**, the owner's decision of 2026-11-30, confirmed on 2026-12-29): each text
    field of the AI Assistant page (endpoint, model and API key, and the completion's own endpoint
    and model) keeps **Apply** and **Revert** beside it and does not apply on leaving the field.
    An endpoint and a key belong together, and a half-typed one must never be used or stored.
    SPEC-0138 behaviours 13a, 13b and 13h say how they work; the switches, segments and lists of
    the same page, "Sessions and agents" included, apply at once. [GEN]
18. **Status line.** A line of 28 px at the foot of the dialog, outside the scroll area, on every
    page, names the last change in words with both values ("Font size is now 14 (was 13)") and
    the file written, and offers Undo. It is a live region (role Status), so the change is spoken.
    An error stands there in the error colour with an icon and in words. [GEN]
19. **Note after Restore defaults.** "Reset Page…" (was Restore defaults) asks first, naming how
    many rows it resets; afterwards the status line says "<n> settings of <page> reset to their
    defaults" with Undo, on every page. "Revert This Visit" sets the whole dialog back to the
    values it had when it opened and says how many rows it changed. [GEN]
20. **Undo.** Undo in the status line takes back the last change, a Reset, a Reset Page or a
    Remove, restores the earlier value and leaves the focus where it was before Undo was pressed;
    when Undo is activated from the status line itself, the focus returns to the control of the
    row it restored. The focus is never left on the window or the page body. The two switches of
    Dev Containers are kept in a file of their own and have Undo as well: it puts back the switch
    changed and leaves the other one as the file holds it. [GEN]
21. **Effect later.** A setting that takes effect later carries a badge after its label: "Next
    start" (Startup animation, Reopen the last project at start-up), "New terminals" (Shell
    path), "Files opened later" (both fold-on-open rows). After a change of Shell path the status
    line offers "Open New Terminal". [GEN]
22. **Focus after Remove.** After Remove of a shortcut, a trusted folder, a plugin, a feature
    registry, a disabled intention or a grant, the focus goes to the same control of the next row,
    else of the previous row, else to the control that adds an entry or, without one, to the
    table. A removal that cannot be undone asks first. [GEN]

### Search
23. **Matching.** The search matches each typed word separately, without regard to case and
    order, with singular and plural, over the label, the help, the page name, old names
    (behaviour 5) and the synonyms of every row definition, over list entries (actions of the
    keymap, inspections, languages, dictionaries, file types, plugins, each single agent right)
    and over signposts and answers. It matches the chosen interface language and English. [GEN]
24. **Hits are the working rows.** While the search holds text, the page area shows the hits in
    rank order, each group under its page path as a heading; a hit is the row itself with its
    working control, state cell and waiting state. A link on the heading shows the page with the
    row scrolled into view. The tree marks the pages that hold hits and stays usable. [GEN]
25. **Rank.** A hit in the label ranks before one in a synonym, that before one in the help; a
    row before a signpost, a signpost before an answer; all typed words must match. [GEN]
26. **A miss says so.** Without a hit the page area says "No setting matches "<text>"" and
    offers: the nearest words of the index, "Clear Search", and "Search Actions for "<text>"". The
    dialog never changes the page by itself while a person types, and never shows the Keymap page
    as the result of a miss; Keymap appears only with the actions that match. [GEN]
27. **Enter never presses.** Enter in the search field moves the keyboard focus to the control of
    the first hit and does nothing else: the key press is consumed, so it never switches, steps,
    opens, records, removes or presses the control or button it lands on. A test per control kind
    (check box, segment, list, number field with "−" and "+", text field, table row with buttons,
    signpost button, "Turn on …" button) proves that the value and the open windows are the same
    before and after. Down from the search field does the same as Enter. [GEN]
28. **Where the focus lands.** On the control that sets the value: the field of a number, not
    its "−" or "+"; the box of an inspection or a right; the "Change…" button of a shortcut. Never
    on Reset, a heading, a paragraph or the tree. For a waiting row it lands on the "Turn on …"
    button of behaviour 41; for a signpost on its button; for an answer on the answer's text, which
    is focusable and spoken. The row is scrolled fully into view and the dialog itself does not
    move. [GEN]
29. **Keys after a search.** Once the focus is on a row, Space and the other keys belong to that
    control and are not typed into the search. Escape in a row returns to the search field with
    its text kept; Escape in the search field clears the text, and a second Escape closes the
    dialog. [GEN]
30. **Texts stand alone.** No help, answer or signpost text refers to its place on a page
    ("above", "below", "the two switches above"): it names the other setting, so it is true as a
    single hit. A test fails for the words "above" and "below" in row texts. [GEN]
31. **Signposts.** Things kept outside Settings are rows with a button: Database connections and
    driver options ("Open Database Window"), Remote hosts ("Open Remote Host"), Python
    interpreter, Run configurations, Data source of a SQL file, HTTP client environments, Move
    settings to another computer ("Export Settings…", naming what the export leaves out), the
    project's `.editorconfig`, agent configuration, schedules, watches and merge queue. The section
    "Kept outside" lists all. A signpost is a hit of the search, never marked as not belonging to
    Settings when it is a page of Settings. [GEN]
32. **Answers.** For format on save, wrapping long lines on screen, choosing the project's JDK,
    another keymap or importing one, modal editing keys, and a different value for one project,
    the search and the page named in the table "Answers" show "Not available yet" with what
    exists instead, named by its label. [GEN]
33. **Find Action.** Find Action lists every row, signpost and answer from the same index, with
    its page path; choosing one opens Settings with the focus on that control, by the rules of
    behaviours 27 and 28. [GEN]
34. **Required words.** Every word of INV's list (59 typed words), of the newcomer review's list C
    and these reach their row, signpost or answer as the first hit: `keymap import`, `vim`,
    `agent permissions`, `let agent push`, `drive other agents`, `privacy` (the filter "Lowers
    security"), `restart` (the filter "Needs restart or reopen"), `token`, `export settings`. [GEN]

### Filters
35. **Filters.** Beside the search stand five filters, each a toggle button with its count:
    "Changed", "This project", "Agents", "Needs restart or reopen", "Lowers security". A filter
    shows its rows as hits by behaviour 24 and combines with the search text and with other
    filters (all must hold). [GEN]
36. **Changed.** "Changed" lists every row that differs from its default over all pages, with
    its default, and offers "Reset All Changed…", which asks first with the count. Changed list
    entries (shortcuts, inspections, indentation, grants) count as rows. Dev Containers' two
    switches count as changed when on. [GEN]
37. **Lowers security.** "Lowers security" lists every row of the table "Lowers security",
    whether on or off, each with its state, its sentence "Exposes: …" and, for the two rows that
    are on by default, "On by default" with the reason. It also lists every granted right that
    the rights table marks as exposing (behaviour 59), by project. **v1.8:** an entry leads to its
    row on its page and switches nothing itself, so that every question stands in one place. [GEN]
38. **Empty filter.** A filter without rows says so in words ("Nothing is changed") and is not
    disabled, so its count of 0 can be read. [GEN]

### Honest states
39. **No row without effect looks working.** A row whose definition has no consumer is disabled,
    carries the badge "No effect yet" and says in its help what is missing. A test compares the
    definitions with the code that reads each key. The three rows of today (Preview tab, Notify
    when an AI session needs me, Notify when an AI turn ends) are connected by the pull requests
    P2 and P3; until each lands, its row is in this state. [GEN]
40. **Waiting rows.** A row that depends on another setting is disabled while that setting is
    off, in one line: "Waiting for: <label of the other setting>". [GEN]
41. **"Turn on …".** A waiting row carries the button "Turn on <label>". Pressing it switches
    that one setting on, by the rules that hold for it (behaviour 48 when it lowers security),
    says so in the status line and moves the focus to the waiting row's own control; a drop-down
    list opens. It never changes the waiting row's own value. [GEN]
42. **No "on" without a service.** "Suggest code at the caret", "Chat uses" and every row that
    needs a service can be switched on only while what it needs is set up. Otherwise the control
    stays off and the row says "Needs a service: choose one in Chat uses" with a button to that
    row. No row, status text or accessible name says "on" for something that cannot work. [GEN]
43. **Help follows the value.** Help that describes a state describes the current one: "Use AI
    features" never says "Off: nothing is sent" while it is on. The accessible name of a box
    carries its real state (an inspection that is off is not named "switched on"). [GEN]
44. **No promise the product does not keep.** A text says that a question follows only where one
    follows. "Connect Claude with: My Claude plan" asks at the first change (behaviour 49); after
    the answer is recorded the row no longer announces a question. No sentence is composed from
    values unless a test proves it for every combination (behaviour 61). [GEN]
45. **A choice that cannot work is not offered as working.** "Chat uses: Claude, your plan" is
    disabled while Claude is connected with the API key, with the reason and the button "Connect
    Claude with My Claude plan…", which leads to behaviour 49. [GEN]
46. **Read-only pages are tables.** Toolchains shows JDKs, Maven, Gradle and one row per language
    (name, what serves it, state) with a copy button for an install command; a missing server is
    a row with an icon, words and an action, not a line in a colour. [GEN]

### Settings that lower security
47. **Marked and explained.** Every row of the table "Lowers security" carries the badge "Lowers
    security" and a sentence "Exposes: …" that names what becomes reachable and for whom, at the
    size of normal text, with an icon; colour is not the only sign. The sentence stands under
    the row, on or off; the badge stands after the label, or, for a text field whose label
    column is too narrow for it, under the field. Both are part of the control's description. [GEN]
48. **Asked in the row.** Switching such a row on asks in the row itself: the sentence "Exposes:
    …", the buttons "Keep off" and "Turn on"; the focus is on "Keep off"; Escape, leaving the row and pressing the
    row again keep it off. Only the person can press "Turn on", not a program. The
    status line then repeats what is exposed ("MCP over HTTP is on. Exposes: …") and offers Undo.
    Switching it off asks nothing. This holds for a pointer, the keyboard, a search hit, "Turn on
    …" of behaviour 41 and Find Action alike; one Space never opens a door.

    A row that holds an address (Endpoint, Completion endpoint, Address for database problem
    reports) asks when a new address is applied: Enter, Apply, the Apply of the API key, whose key
    goes there too, and "Apply" of the question before closing. The sentence names the address in
    full and, where it is so, the key; the buttons are "Do Not Use" and "Use This Address". Until
    then nothing is saved and nothing is sent; "Do Not Use" leaves the text of an AI field typed and
    marked "not applied". Typing on ends the question. Only the address asked about is taken.
    Nothing is asked for an empty address, for `off`, for the address saved already, or for one that
    is refused because nothing is sent to it (SPEC-0138 v10 behaviour 14e). Choosing "Claude —
    Anthropic API key" under Chat uses names its service itself and does not ask. [GEN]
48a. **(v1.7) The person's own keys.** Some controls of the dialog are only the person's: "Turn on" and "Use
    This Address"; Undo, Revert and Reset where they change a row that lowers security; Undo and the
    answer of "Withdraw All…" on Permissions & Access; how Claude is connected; the AI page's buttons
    with the effect `trust` or a reservation; a registry for Dev Containers; installing a plugin and the
    buttons in a plugin's row. They take no key of a program (SPEC-0319 behaviour 56e). After a key or a
    click of a program anywhere in the dialog they take no key of the person either, and the status line
    says so, until the person pressed Tab, an arrow or Escape or clicked. The person's click on the
    control itself always answers. Clients of the UI driver do not get that far: while the dialog is open
    their calls are refused (SPEC-0319 behaviours 35 and 56h). [GEN; rule 12]
49. **My Claude plan.** The first change of "Connect Claude with" to "My Claude plan" asks in the
    row by behaviour 48, with both answers reachable by keyboard. [GEN]
50. **The outside switches.** "Let AI tools on this computer connect (MCP over HTTP)" and "Let
    agents and scripts operate this window" stand on Permissions & Access beside the rights. Their
    help says: loopback address only, a new token at each start, who can read the token; and for
    the window: everything the person can do in it, for an agent or script holding the right
    "Operate the window". Agents cannot switch them on over MCP (unchanged). When the MCP server
    does not start, its row is not shown as on: a line under it and the status line name the
    reason; pressing the row switches the setting off, pressing it again asks and tries anew. [GEN]
51. **Approve with the keyboard.** Its values other than "Pointer only" lower security; the row
    says "Exposes: two key presses approve an agent's request; a key held or typed by mistake can
    grant it" and asks by behaviour 48. [GEN]
52. **The two defaults that stay on.** "Allow force push (with lease)" and "Allow a classical SSH
    key exchange for Azure DevOps" keep their default "on" (owner's decision, 2026-12-21). Both
    carry the badge, "On by default" and their reason, and both appear under the filter "Lowers
    security" (behaviour 37):
    - Force push: "Exposes: commits on a remote branch can be replaced by yours. Why on: a rebased
      branch of your own cannot be pushed otherwise; the lease refuses when someone else pushed in
      between, and the protected branches (master, main) are never force pushed."
    - Classical key exchange: "Exposes: SSH connections to Azure DevOps run without protection
      against future quantum computers. Why on: that service offers no newer key exchange, so
      clone, fetch and push over SSH to it would fail; it is used for Azure DevOps hosts only."

    A test asserts that `main` and `master` are refused with the setting on, and that the classical
    exchange is offered to no other host. [GEN]
53. **Nothing else preselected.** Every other row of the table "Lowers security" is off or empty
    by default; a test over the row definitions fails for a third default that is on. [GEN]

### Agent rights: page Permissions & Access
54. **One table over all projects.** The page shows every right of the grant file (SPEC-0053;
    21 on main at `c967a0c42`: INV counted 20 before `audit-read`) as rows and every project that
    is open, recent or named in `agent-permissions.toml` as columns, with a box per right and
    project. The head row and the name column stay while scrolling. A project chooser is not
    needed to compare projects. The columns: the project of this window, the others that hold a
    right, the recent ones, then the rest of the file; the order stays while the dialog is open.
    Projects that do not fit are reached by "Earlier projects" and "Later projects" in the head
    and by the arrow keys. A right that is not granted shows a dash, no empty box: nothing can be
    switched on there (behaviour 59). [GEN]
55. **Plain names.** A right is named in plain words; its code word stands small beside the name
    for people who edit the file, and is never the label, the accessible name or the bold text.
    The names: Change files (`write`); Change the repository (`vcs-write`); Rewrite Git history (`vcs-history`);
    Trust the project
    (`trust`); Read secret files (`secret-read`); Start programs (`run`); Debug (`debug`); Read
    the terminal (`terminal-read`); Send HTTP requests (`http`); Use Git remotes (`remote`); Reach
    SSH hosts (`ssh`); Forward ports (`ports`); Operate the window (`ui`); Change your settings
    (`settings`); Quit (`quit`); Drive other agents (`agents`); Read recent projects
    (`recent-projects`); Store credentials (`vault`); Change tickets (`ticket-write`); Read the
    portfolio (`portfolio`); Read the audit log (`audit-read`). A test fails when a right of the
    grant file has no plain name; a new right cannot ship without one. [GEN]
56. **Groups.** The rights stand under the plain headings "Files and code", "Run", "Network", "The
    IDE itself" and "Other data"; the heading is not repeated in each row. Files and code: from
    Change files to Read secret files in the order of behaviour 55; Run: Start programs, Debug, Read
    the terminal; Network: Send HTTP requests, Use Git remotes, Reach SSH hosts, Forward ports; The
    IDE itself: Operate the window, Change your settings, Quit, Drive other agents, Read recent
    projects; Other data: Store credentials, Change tickets, Read the portfolio, Read the audit
    log. [GEN]
57. **Meaning.** Each right shows the sentence of what it allows (the grant's own meaning,
    SPEC-0053). "Change the repository" says that it includes pull and push; "Use Git remotes"
    says that it includes push. Each of the two names the other: "Pushing is also allowed by …". [GEN]
58. **Counts.** Each project column shows "<n> of <total> granted" and "Withdraw All…", which
    asks first and can be undone. The page head shows per project the same count and nothing
    else; counts are numbers read from the file. [GEN]
59. **Rights that expose.** Granting Trust the project, Read secret files, Operate the window,
    Change your settings, Drive other agents, Start programs, Change the repository, Rewrite Git
    history, Use Git remotes, Reach SSH hosts or Read the audit log asks in the cell's row by behaviour 48 and the
    status line repeats the exposure with the project's name ("Agents in <project> may now trust
    the project, so its code may run."). These boxes differ from the others by an icon with a
    name, not by colour alone. No right is preselected.

    **v1.6:** this page takes rights back and does not grant. A right is granted in the question
    an agent's request opens, where the person sees what it is for; the page says so. The question
    of this behaviour holds from the day a right can be granted here. [GEN]
60. **Withdrawing.** Clearing a box withdraws the right at once, with Undo; Undo gives
    back exactly what was taken. Only the person withdraws and undoes here, by pointer or key; a
    click or key of a program does neither. This is the place where a grant made by "Always for This Workspace" is taken back, and that question names this
    page. [GEN]
61. **No composed claims.** The page and the status line state single facts from the file. A
    sentence about pushing is "Agents may push in <n> of <m> projects", where a project counts when
    it has "Change the repository" or "Use Git remotes"; "in none" is said only when no project
    has either. A test checks the sentence for all four combinations of the two rights. [GEN]
62. **Database rights.** Under the table, the database rights per connection are shown per
    project with the names of the grant file's levels in plain words and Remove. [GEN]
    62a. **Paired devices.** Under them each paired device (SPEC-0376) is shown with its rights in
    plain words; its rights hold for the device, not for one project. "Devices…" opens the list
    where they are taken back and the device is removed. [GEN]
63. **Keyboard in the table.** The table is one Tab stop. Arrow keys move between cells, Home and
    End to the row's ends, Space or Enter takes a granted right back, and the cell is spoken as "<right>, <project>,
    granted" or "not granted". Search hits for a single right land on its box in the column of
    the open project. [GEN]
64. **Storage and safety.** The page writes `agent-permissions.toml` in the person's folder only;
    nothing in a project can grant a right (unchanged, IMP-0028). The storage line names that file
    for the rights, and the file of behaviour 4 for the outside switches. [GEN]
65. **MCP.** A read-only tool `agent_rights` returns the same table (project, right, plain name,
    granted) and the two outside switches' state. **v1.8:** without an argument it names only the
    project the agent works in; the others lie outside the workspace, so `scope: all` needs the right
    `recent-projects` (SPEC-0094 v9 behaviour 23) and is written to the agent log. No tool lets an agent grant a right or open an
    outside switch (ADR-0008, SPEC-0053). [GEN]
66. **Agents and models.** Agents & Sessions shows one table "Which model runs where": Chat,
    Completion and each configured agent as rows; service, model and budget as columns, read from
    `providers.toml` and `agent-host.toml`; "Edit Agent Configuration" stays. [GEN]

### Keyboard and screen reader
67. **Tab order.** Tab and Shift+Tab move through: search field, filters, tree, the controls of
    the page in reading order, status line (Undo), header buttons; Shift+Tab goes backwards
    everywhere. Tab never changes the page. Arrow keys move inside the tree, a list, a table, a
    group of segments and a group of filters, each of which is one Tab stop. A page's own search,
    boxes and fields beside its rows are stops too (Advanced Settings, Dev Containers). [STD]
68. **Every control by keyboard.** Every setting, list entry and button can be reached, changed,
    reset and undone without a pointer, as the table "Keyboard and screen reader" says, and every
    one by pointer alone. A scripted run over all pages proves both. [STD]
69. **A key changes only its row.** Enter or Space on a control changes that control only; a row
    without an action does nothing on Enter. A test presses Enter and Space on every row and
    compares all other values (today Enter on "Terminal lines to attach" switches "Use AI
    features"). No key reaches a row that is not drawn (today System Settings counts four rows
    for three). [GEN]
70. **Focus is visible and in view.** Exactly one control has the focus; it is drawn with an
    outline of 2 px in the theme's focus colour with at least 3:1 against what is beside it, in
    light and dark, and is fully in view after every key: the page, the tree, Keymap, Inspections
    and every table scroll to it. **v1.2:** where the theme's focus colour stays below 3:1 on the
    dialog or an island, the outline takes the accent, else the text colour of the theme (IMP-0612). A page row is not filled when current; only lists of things keep
    a row fill. [STD]
71. **Name, role, value, state.** Every control exposes name, role, value and state; the row's
    help, scope, "changed, default …", badges and waiting reason are its description. The dialog
    has the role Dialog and its title; the status line the role Status; "−" and "+" are named
    after their setting ("Decrease font size"). A test fails for a control without them. [STD]
72. **Screen reader.** The tree of behaviour 71 reaches the system's accessibility interface
    through ADR-0027 phase 3, with Settings as its first acceptance case. Until that phase has
    landed, the user guide says that screen readers are not supported in Settings. [STD]
73. **Colour is never the only sign.** The active cell of a table has an outline; a changed
    inspection, a granted exposing right, an error and a missing server each carry words or a
    named icon. [STD]

### Look and contrast
74. **Look.** Colours, sizes, fonts and icons are the tokens of Ferris IDEA's themes (ADR-0009,
    ADR-0018), in every shipped theme; the dialog defines no colour of its own. [GEN]
75. **Contrast.** Text, help, badges, the changed mark and placeholder text have at least 4.5:1
    against their ground (dialog, island, selected list row), control edges, state marks and the
    focus outline at least 3:1, in light and dark of all shipped themes (WCAG AA). Help uses the
    theme's muted text colour, on a selected list row the plain text colour; the colour for
    inactive text is used for disabled controls only. The pairs are part of the palette test. [STD]
76. **Sizes of text.** No text is smaller than 12 px; badges are 12 px. At an interface zoom of
    200 % the dialog fits a window of 1280 px width by scrolling its page, not by cutting. [STD]
77. **Translations.** Labels, help, synonyms, signposts and answers of every page come from the
    locale files; a test fails for a row definition without an English text. [GEN]

## Pages
| Group | Page | Holds |
|---|---|---|
| Appearance & Behavior | Appearance | theme, colour scheme, system mode with its two themes, compact mode, interface zoom, start-up animation, interface language, project tree joining |
| Appearance & Behavior | Startup & Notices | quitting, reopening, notes, the two AI notices |
| Appearance & Behavior | Keymap | actions and shortcuts, filter by name or by shortcut |
| Appearance & Behavior | Trusted Folders | the list, Remove… |
| Editor | Saving | the two save actions, save on losing focus; answer: format on save |
| Editor | Code Hints & Folding | hints, usages, folding, disabled intentions |
| Editor | Font | font, size, line spacing, ligatures, preview |
| Editor | Tabs | sections Look, Opening, Closing |
| Editor | Code Style | right margin, indentation table; answer: wrapping on screen; signpost: `.editorconfig` |
| Editor | Inspections | project, shared: inspections with severity |
| Editor | Spelling & Grammar | dictionaries, commit messages, file types; section "This project · shared": writing rules |
| AI & Agents | Models & Providers | Use AI features, Claude, chat, service, attachments |
| AI & Agents | Code Completion (AI) | suggestions and their service |
| AI & Agents | Agents & Sessions | model table, approving, silence warning, agent configuration and signposts |
| AI & Agents | Permissions & Access | rights table, database rights, the two outside switches |
| Project & Tools | Version Control | pulling, force push, protected branches, section SSH |
| Project & Tools | Terminal & Connections | shell, report address; signposts: database, remote host, SQL data source, HTTP environments |
| Project & Tools | Toolchains | JDKs, Maven, Gradle, languages; answer: JDK of the project; signposts: Python interpreter, run configurations |
| Project & Tools | Dev Containers | "This project · only me": two switches; "This computer": registries |
| Project & Tools | Plugins | table with Permissions…, Remove…, Install Plugin from Disk… |
| (none) | All Settings | every row as key, value, default, sentence; "Kept outside this dialog"; no row lives here alone |

## Old place → new place
All 75 settings of INV. "=" means the label stays. Storage keys do not change.

| # | Old page | Old label | New page | New label |
|---|---|---|---|---|
| 1 | Appearance | Theme | Appearance | = |
| 2 | Appearance | Editor color scheme | Appearance | = |
| 3 | Appearance | Sync with OS | Appearance | Follow the system's light or dark mode |
| 4 | Appearance | Compact mode | Appearance | = |
| 5 | Appearance | Startup animation | Appearance | = |
| 6 | Appearance | Language | Appearance | Interface language |
| 7 | Advanced Settings | Compact middle packages in the project tree | Appearance | Join single-child folders in the project tree |
| 8 | System Settings | Confirm before quitting | Startup & Notices | = |
| 9 | System Settings | Reopen the last project at start-up | Startup & Notices | = |
| 10 | Notifications | Keep informational notes in the Notifications tool window | Startup & Notices | = |
| 11 | AI Assistant | Notify when a session needs me | Startup & Notices | Notify when an AI session needs me |
| 12 | AI Assistant | Notify when a turn ends | Startup & Notices | Notify when an AI turn ends |
| 13 | General | Remove trailing spaces on save (not on the caret line) | Saving | Delete spaces at line ends when saving |
| 14 | General | Ensure every saved file ends with a line break | Saving | End every saved file with a line break |
| 15 | System Settings | Save files when the window loses the focus | Saving | = |
| 16 | General | Semantic highlighting from the language server | Code Hints & Folding | Color names by what they are |
| 17 | General | Show parameter name hints | Code Hints & Folding | = |
| 18 | General | Show usages of declarations | Code Hints & Folding | Show how often a declaration is used |
| 19 | General | Show usages above the declaration (else at the line end) | Code Hints & Folding | Show the usage count above the declaration |
| 20 | General | Show code author | Code Hints & Folding | Show who last changed a declaration |
| 21 | General | Highlight usages of the symbol at the caret | Code Hints & Folding | = |
| 22 | General | Show configuration values in place of ${…} placeholders | Code Hints & Folding | = |
| 23 | General | Fold one-line methods when a file opens | Code Hints & Folding | = |
| 24 | General | Fold the imports of Java and Kotlin files when a file opens | Code Hints & Folding | = |
| 25 | General | Show code folding arrows: on hover / always | Code Hints & Folding | Show code folding arrows (On hover, Always) |
| 26 | Font | Font | Font | = |
| 27 | Font | Size | Font | Font size |
| 28 | Font | Line spacing | Font | = |
| 29 | Font | Enable ligatures | Font | Join signs such as -> and != into one (ligatures) |
| 30 | Editor Tabs | Tab placement | Tabs · Look | = |
| 31 | Editor Tabs | Tabs that do not fit | Tabs · Look | = |
| 32 | Editor Tabs | Pinned tabs in a separate row | Tabs · Look | = |
| 33 | Editor Tabs | Show file icon | Tabs · Look | = |
| 34 | Editor Tabs | Show file extension | Tabs · Look | = |
| 35 | Editor Tabs | Show the folder for equal names | Tabs · Look | = |
| 36 | Editor Tabs | Mark modified tabs with * | Tabs · Look | = |
| 37 | Editor Tabs | Show the full path on hover | Tabs · Look | = |
| 38 | Editor Tabs | Close button position | Tabs · Look | = |
| 39 | Editor Tabs | Close button on | Tabs · Look | = |
| 40 | Editor Tabs | Sort tabs alphabetically | Tabs · Opening | = |
| 41 | Editor Tabs | Open new tabs at the end | Tabs · Opening | = |
| 42 | Editor Tabs | Preview tab (single click in the project tree) | Tabs · Opening | = |
| 43 | Editor Tabs | Tab limit | Tabs · Closing | = |
| 44 | Editor Tabs | When the limit is reached | Tabs · Closing | = |
| 45 | Editor Tabs | When the active tab closes, activate | Tabs · Closing | = |
| 46 | Code Style | Hard wrap at | Code Style | Right margin at column |
| 47 | Code Style | Show the right margin in the editor | Code Style | = |
| 48 | AI Assistant | Use AI features | Models & Providers | = |
| 49 | AI Assistant | Connect with | Models & Providers | Connect Claude with |
| 50 | AI Assistant | Chat uses | Models & Providers | = |
| 51 | AI Assistant | Model | Models & Providers | Chat model |
| 52 | AI Assistant | Service | Models & Providers | = |
| 53 | AI Assistant | Endpoint | Models & Providers | = |
| 54 | AI Assistant | API key | Models & Providers | = |
| 55 | Advanced Settings | Largest chat attachment | Models & Providers | = |
| 56 | AI Assistant | Terminal lines to attach | Models & Providers | Terminal lines sent along with a question |
| 57 | AI Assistant | Suggest code at the caret | Code Completion (AI) | = |
| 58 | AI Assistant | Request style | Code Completion (AI) | Request style (Chat, Complete the gap in the code) |
| 59 | AI Assistant | Completion uses | Code Completion (AI) | = |
| 60 | AI Assistant | Completion model | Code Completion (AI) | = |
| 61 | AI Assistant | Completion endpoint | Code Completion (AI) | = |
| 62 | AI Assistant | Approve with the keyboard | Agents & Sessions | = |
| 63 | AI Assistant | Show No sign of life after | Agents & Sessions | Warn when a session is silent for |
| 64 | AI Assistant | Serve MCP to local agents over HTTP | Permissions & Access | Let AI tools on this computer connect (MCP over HTTP) |
| 65 | AI Assistant | Allow agents and scripts to operate the window | Permissions & Access | Let agents and scripts operate this window |
| 66 | Version Control | Update method | Version Control | When pulling, combine changes by (Merging, Rebasing) |
| 67 | Version Control | Allow force push (with lease) | Version Control | = |
| 68 | Version Control | Protected branches | Version Control | = |
| 69 | Version Control | Allow a classical SSH key exchange for Azure DevOps | Version Control · SSH | = |
| 70 | Version Control | Allow a ProxyCommand from the SSH configuration | Version Control · SSH | = |
| 71 | Terminal | Shell path | Terminal & Connections | = |
| 72 | Advanced Settings | Address for database problem reports | Terminal & Connections | = |
| 73 | Dev Containers | Debugger: add SYS_PTRACE for this project | Dev Containers | Debugger: add SYS_PTRACE |
| 74 | Dev Containers | sudo: leave out no-new-privileges for this project | Dev Containers | sudo: leave out no-new-privileges |
| 75 | Grammar and Style | Commit messages | Spelling & Grammar | Check commit messages |

The ten lists and tables:

| Old | New page | New form |
|---|---|---|
| Trusted locations | Trusted Folders | list; Remove… asks first; help says how a folder gets on it |
| Shortcuts | Keymap | table; Change…, Remove, Reset per action |
| Disabled intentions | Code Hints & Folding | section, with "none" said in words when empty |
| Indentation per language (18) | Code Style | table: Spaces or Tabs (segments), indent, tab width, Reset |
| Inspections (55) | Inspections | table by language: box, severity, Reset; description; filter |
| Dictionaries (5) | Spelling & Grammar | section Dictionaries |
| Grammar per file type (32) | Spelling & Grammar | table: Checked, Comments, Documentation, String literals |
| Writing rules (5) | Spelling & Grammar | section "This project · shared"; the same values as in Inspections, one home, a link from the other |
| Plugins | Plugins | table with buttons |
| Feature registries | Dev Containers | field, Add, list with Remove |

The seven values that only the file set:

| Key | New page | New control |
|---|---|---|
| `appearance.dark_theme` | Appearance | Theme while the system is dark |
| `appearance.light_theme` | Appearance | Theme while the system is light |
| `appearance.ide_zoom` | Appearance | Interface zoom (also stays in the View menu) |
| `ai.claude_plan_mode` | Models & Providers | On the plan, Claude Code runs |
| `ai.claude_plan_max_sessions` | Models & Providers | Claude sessions at once on the plan |
| `ai.claude_program` | Models & Providers | Claude Code program |
| `code_style.indents.<language>.tab` | Code Style | column Tab width |

`ai.claude_plan_confirmed` records an answer and is listed on All Settings under "Kept outside
this dialog".

### Kept outside
Every file of INV's section "Settings outside the dialog" has a signpost or a line on All Settings
› "Kept outside this dialog" naming where it is changed: `connections.toml`, `stores.toml`,
`sql-files.toml`, the HTTP client environment files and `~/.ssh/config` (signposts on Terminal &
Connections); `python.toml`, `run.toml` (Toolchains); `agent-host.toml`, `agent-schedule.toml`,
`agent-watch.toml`, `merge-queue.toml` (Agents & Sessions); `.editorconfig` (Code Style);
`agent-permissions.toml` (now the page Permissions & Access); `providers.toml`,
`claude-agent-token.toml`, `cockpit.toml`, `memory.toml`, `tickets.toml`, `ticket-boards.toml`,
`trackers.toml`, `team.toml`, `hybrid-mode.json`, `window-layouts.json`, `highlighting.json`,
`file-types.toml`, `grammar-ignore.toml`, `entry-points.toml`, `check-gates.toml`,
`.ferris-idea/settings.toml` and the MCP tools (lines on All Settings).

### Answers
| Looked for | Page | Says |
|---|---|---|
| Format on save | Saving | Not available yet. Reformat Code formats on demand; "Delete spaces at line ends when saving" and "End every saved file with a line break" tidy on save. |
| Wrap long lines on screen | Code Style | Not available yet. "Right margin at column" sets where formatters break lines. |
| JDK of the project | Toolchains | Not available yet. Ferris IDEA picks the JDK; the table "JDKs" says which one and why. |
| Another keymap, keymap import, modal editing keys | Keymap | Not available yet: there is one keymap. Every shortcut can be changed in the table "Shortcuts". |
| A different value for one project | All Settings | Not available yet for settings of this computer. |

## Lowers security
| Row | Default | Exposes |
|---|---|---|
| Use AI features | off | while on, questions and attached code go to the chosen service |
| Endpoint | empty | questions and attached code go to this address |
| Completion endpoint | empty | the code around the caret goes to this address at every pause in typing |
| Approve with the keyboard | Pointer only | behaviour 51 |
| Let AI tools on this computer connect (MCP over HTTP) | off | any program on this computer that can read the token may call the IDE |
| Let agents and scripts operate this window | off | everything the person can do in the window |
| Allow force push (with lease) | **on**, behaviour 52 | commits on a remote branch can be replaced |
| Allow a classical SSH key exchange for Azure DevOps | **on**, behaviour 52 | connections to that service without post-quantum protection |
| Allow a ProxyCommand from the SSH configuration | off | a program runs for the connection that Ferris IDEA cannot hold to its rules; each use is logged |
| Debugger: add SYS_PTRACE | off | processes in this project's container may trace each other |
| sudo: leave out no-new-privileges | off | programs in this project's container may raise their privileges |
| Address for database problem reports | empty | a problem report the person sends goes to this address |
| The exposing rights of behaviour 59 | not granted | per right, its meaning |

## Keyboard and screen reader
| Control | Keys | Role, name, value and state spoken |
|---|---|---|
| Search field | type; Enter or Down to the first hit (never presses); Escape clears, then closes | search field "Search settings"; number of hits as status |
| Filter | Left, Right between filters; Space toggles | toggle button, name, count, pressed |
| Tree | Up, Down; Left, Right fold a group; Enter or Right into the page | tree item, page name, "has changes", "has hits" |
| Check box | Space | check box, label, checked or not, description |
| Segments | Left, Right choose | radio group, label; chosen segment |
| Drop-down list | Space or Enter opens; Up, Down; Enter chooses; Escape closes | pop-up button, label, value |
| Theme list box | Up, Down choose | list box, option, selected |
| Number field | type and Enter; Up, Down one step; "−", "+" by Tab and Space | spin button, label, value, unit, range |
| Text field | type; Enter applies; Escape restores | text field, label, value, "not applied" |
| Masked field (API key) | as text field; value never spoken | secure text field, label, "set" or "empty" |
| Reset | Space or Enter | button "Reset <label> to <default>" |
| "Turn on …", signpost button | Space or Enter | button with the full label |
| Question in the row | Tab between "Keep off" and "Turn on"; Escape keeps off | group with the sentence "Exposes: …" as description |
| Table (Keymap, Inspections, Code Style, file types, Plugins, rights) | arrows between cells; Space on a box; Enter on a button cell; Delete = Remove where a Remove button exists | table, row and column names, cell value |
| Shortcut recording | Enter on "Change…" starts; Escape ends without change; a conflict is named with both actions | status text "Press the new shortcut" |
| Status line | Tab to Undo; Space or Enter | status; button "Undo: <change>" |
| Close button | Space or Enter; Escape from the search field | button "Close Settings" |

## Acceptance criteria
- **AK-1** Given INV's 75 settings, 10 lists and 7 file-only values, when the row definitions are
  compared with the tables "Old place → new place", then every one has exactly one page and
  control, its storage key and default are those of today, and a settings file written before
  the rebuild reads to the same values after it.
- **AK-2** Given the dialog, when each of INV's 59 typed words, the words of behaviour 34 and
  every drawn label is typed, then 0 searches end on a page without hits or on Keymap without a
  matching action, every drawn label is found, and at least 90 % of the words have the right
  row, signpost or answer as first hit (today 16 of 34 and 32 of 59 empty).
- **AK-3** Given a hit of each control kind of behaviour 27, when Enter is pressed in the search
  field, then the focus is on the control named in behaviour 28 and no value, window or recording
  state has changed.
- **AK-4** Given the measured tasks of INV, counted in steps as defined under Terms, then each
  takes at most:

  | Task | Today (INV) | At most | Path |
  |---|---|---|---|
  | 1 Larger editor font | 3 | 3 | Settings; Font; change Font size. By words: `bigger font` and `text size` reach the row (today none) |
  | 2 Change a shortcut | 5 | 4 | Settings; type the action's name; "Change…" on the hit; press the keys |
  | 3 Choose the AI provider | 5 | 4 | Settings; Models & Providers; "Turn on Use AI features" on Chat uses (the list opens); choose |
  | 4 Database driver option | no path from Settings | 3 to the Database window | Settings; type `jdbc`; "Open Database Window" |
  | 5 Switch the theme | 2 to 3 | 2 | Settings; choose in the theme list |
  | 6 Remote host | no path from Settings | 3 to the Remote Host window | Settings; type `remote host`; "Open Remote Host" |
  | 7 Allow an agent more | no path in the window | 3, and 4 for an exposing right | Settings; Permissions & Access; the box; "Turn on" |
  | 8 Format on save | ends on an empty page | 2 to the answer | Settings; type |
  | 9 JDK of the project | 2 to a text | 2 to the answer and the table | Settings; type |
  | 10 Another shell | 5 | 4 | Settings; Terminal & Connections; type the path; "Open New Terminal" |
  | 11 AI suggestions at the caret | 4 | 4 | Settings; Code Completion (AI); "Turn on Use AI features"; switch on. Never "on" without a service |
  | 12 Tabs or spaces, width | 4 | 3 | Settings; Code Style; the segment or the width in the language's row |
  | 13 Wrap long lines | ends on a wrong page | 2 to the answer | Settings; type |
  | 14 Silence a warning | 4 | 3 | Settings; Inspections; the box |
  | 15 Interface language | 3 | 3 | Settings; open the list on Appearance; choose |

  A keyboard-only path takes at most one step more than the path above (the Enter that lands on
  the control). Tasks 1, 11 and 15 are not shorter than today; see Open questions.
- **AK-5** Given any row, when it is unchanged, then it has no Reset and no Tab stop for one; when
  changed, Reset is fully readable at 960 px width, resets that row only and the focus stays on
  its control.
- **AK-6** Given a change, a Reset, a Reset Page, a Remove and a Revert This Visit on every page,
  then the status line names it without scrolling and Undo restores the value with the focus by
  behaviours 20 and 22; the focus is never on the window or page body.
- **AK-7** Given the row definitions, then no row without a consumer is enabled, no row that needs
  a service shows "on" without one, and "Suggest code at the caret" cannot be switched on while
  "Chat uses" is not set up.
- **AK-8** Given every row of the table "Lowers security", when it is switched on by pointer, by
  Space, from a hit and by "Turn on …", then the question of behaviour 48 appears with the focus
  on "Keep off", and the status line repeats the exposure; given the defaults, then exactly the
  two rows of behaviour 52 are on, both appear under the filter with "On by default" and their
  reason, a force push to `main` or `master` is refused, and no host other than Azure DevOps is
  offered the classical exchange.
- **AK-9** Given three projects with different grants, then the rights table shows all of them
  side by side with plain names (no code word as a name in the picture or the semantic tree),
  counts read from the file, the two notes about pushing, and the sentence of behaviour 61 true
  for all four combinations of "Change the repository" and "Use Git remotes".
- **AK-10** Given the outside switches and the rights, when each is changed, then the file named
  on the page is the file that changed.
- **AK-11** Given every page, when a script goes through it with keys only, then every control of
  the table "Keyboard and screen reader" is reached, changed, reset and undone; Enter and Space
  change the focused row only; Shift+Tab goes back; the focused control is fully in view after
  each key.
- **AK-12** Given the semantic tree of every page, then every control has name, role, value and
  state, the dialog has its role and title, and state changes arrive in the status node.
- **AK-13** Given all shipped themes in light and dark, then the pairs of behaviour 75 reach
  4.5:1 for text and 3:1 for edges, marks and the focus outline, in the palette test.
- **AK-14** Given the texts of all rows, signposts and answers, then none contains "above" or
  "below", none announces a question that does not follow, and each of the five filters lists the
  rows its definition names.
- **AK-15** Given Find Action and the tool `ide_settings`, then both list the rows of the same
  definitions; `agent_rights` returns the table of AK-9 and no tool grants a right.
- **AK-17** (v1.7, behaviour 48a) Given a control that only the person presses, when a program's key pressed
  it or led to it, then nothing changes, also at the person's next Enter or Space; after the person's own
  arrow or Tab it does, and a click always does. (`settings_led::*`)
- **AK-16** (v1.1, behaviours 1, 1a) Given the dialog over a project window or the Welcome window,
  when the close button is clicked, or reached with Tab and pressed with Enter or Space, then it
  closes. When a button of the window below is clicked, then nothing happens there, the dialog and
  its typed text stay, and both Escape and the close button still close it. When the focus was
  taken to an editor below, then Escape closes the dialog, and a shortcut of the window does
  nothing while the dialog is open.

## Cut into pull requests
Each lands alone on main, under 400 changed lines, with the test named. Faults of today first.

| # | Pull request | Behaviours | Test that proves it |
|---|---|---|---|
| P1 | A search without hits says "No setting matches" and no longer moves to an empty Keymap page | 26 | window test over INV's 59 words: 0 end on Keymap with an empty list |
| P2 | The two session notices take effect (the chat window reads the settings) | 39 | notice off: no notice when a session needs the person; on: one |
| P3 | Preview tab takes effect; if that exceeds the size, the row is disabled with "No effect yet" and a follow-up connects it | 39 | single click opens a preview tab that the next single click reuses; or the row is disabled |
| P4 | Enter and Space change only the focused row; no undrawn row; Shift+Tab goes back, Tab does not change the page | 67, 69 | Enter and Space on every row of every page, all other values equal; System Settings has three rows |
| P5 | After a search, Down and Enter hand the keys to the row and never press it; the focused row scrolls into view | 27, 29, 70 | filter Inspections by keyboard, Space switches one off; bounds of the focused row inside the scroll area after each key |
| P6 | Help in the muted text colour, 2 px focus outline on the focused control, fields and buttons with a focus style | 70, 75 | palette test with the new pairs in all themes; window test: one node with the focus outline |
| P7 | Status line at the foot on every page; Restore defaults asks and says what it reset, with Undo | 18, 19, 20 | on each of the seven pages that drew no note: change, reset page, Undo; status text present |
| P8 | Search word by word over the drawn labels, singular and plural | 23 | every drawn label found; `font size`, `text size`, `warnings`, `dark mode` |
| P9 | Row definitions as data, read by page list, search and All Settings; nothing visible changes | 7 | drawn labels = index entries, both ways |
| P10 | Synonyms, old names, required words; hits as working rows; landing rules | 24, 25, 28, 34 | AK-2 and AK-3 |
| P11 | Row kit (label, control, help, state cell, drawn controls, names and roles); then one pull request per page group moving its rows | 8–16, 71, 73 | a row without name, role, value fails; grid read from bounds at 960 px |
| P12 | Changed mark, Reset on changed rows, Reset Page…, Revert This Visit, focus after Remove | 10, 11, 19, 22 | AK-5, AK-6 |
| P13 | Badges, waiting rows, "Turn on …", no "on" without a service, help follows the value | 21, 40–45 | AK-7 |
| P14 | One apply rule on the AI pages; pointer-only controls get keys | 17, 68 | AK-11 on the AI pages, Dev Containers, Font |
| P15 | New tree: renames and merges, labels only, storage unchanged; "Earlier under" | 2, 3, 5 | AK-1 with a settings file of today |
| P16 | Signposts and answers; Find Action reads the index; texts stand alone | 30–33 | AK-14, AK-15 (first half) |
| P17 | Controls for the seven file-only values; All Settings replaces Advanced Settings | 13 | each value set in the window is read back from the file |
| P18 | Filters | 35–38 | each filter lists exactly the rows of its definition |
| P19 | Question in the row for what lowers security; "On by default" with reasons; the outside switches move and name their file | 47–53 | AK-8, AK-10 |
| P20 | Permissions & Access: table read-only with plain names and counts; then boxes, Withdraw All…, arrow keys; then database rights and `agent_rights` | 54–65 | AK-9, AK-15 (second half) |
| P21 | Model table on Agents & Sessions; Toolchains as tables | 46, 66 | rows equal to `agent-host.toml` and `providers.toml` |
| P22 | Labels, help and synonyms from the locale files | 77 | a definition without an English text fails; search in a second language |

P11, P15 and P20 are several pull requests each. Behaviour 72 lands with ADR-0027 phase 3.

## Out of scope
- A different value for one project for settings of this computer; choosing or importing another
  keymap; format on save; wrapping on screen; choosing the JDK: answered, not built here.
- Rights per agent (the grant file holds rights per project), and budgets edited in the window.
- An overview page with sentences composed from values, and Settings as an editor tab.
- The platform adapter for screen readers itself (ADR-0027 phase 3); questions at first start.
- Changing the two defaults of behaviour 52.

## Known deviations from the reference
None taken from an observation: this specification rests on Ferris IDEA's own dialog and
drafts. Where SPEC-0337 behaviour 1 followed the reference's outline, this outline departs from
it for the reasons of the reviews (pages without content, agents' rights without a place, three
ways to apply); look and feel stay with ADR-0009.

**v1.2:** the open Darcula theme's focus colour has 1.64:1 against its dialogs; behaviour 70 does
not take it over for the outline (IMP-0612).

## Open questions
- Tasks 1, 11 and 15 keep today's number of steps (AK-4): each is already open, go, change. They
  get shorter only with quick rows on the first page, which the chosen base does not have. Owner:
  accept, or add quick rows for "Font size" and "Interface language" to the first page.
- "Change the repository" and "Use Git remotes" both allow pushing (behaviour 57). This
  specification shows it; whether pushing becomes one right of its own is a change of SPEC-0053.
- The reasons in behaviour 52 ("Why on") restate the owner's decision; the wording about what
  Azure DevOps offers is confirmed against SPEC-0150 and the code by the pull request P19.
- The unit of Font size (points assumed), the ranges of the three Claude plan values and the
  plain names of the database right levels are confirmed from the code by the pull request that
  draws them.
