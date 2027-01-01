# SPEC-0396: Web preview: pages of the project and of a development server (M23.3)

- **Version:** 2 · **Date:** 2026-12-30 (v2: the right button is not passed on; behaviour 13)
- **Sources:** GEN (own trials of 2026-12-30, [ADR-0048](../adr/0048-embedded-web-view.md) section "Evidence"), STD (HTML, CSS, Fetch, URL, HTTP/1.1),
  [SPEC-0395](SPEC-0395-web-preview-security-limits.md) (every limit), [SPEC-0394](SPEC-0394-preview-beside-the-code.md) (the frame Code, Split, Preview),
  [SPEC-0278](SPEC-0278-project-trust-and-safe-mode.md) (trust), [SPEC-0220](SPEC-0220-document-registry.md) (unsaved text), [SPEC-0369](SPEC-0369-localised-user-interface.md) (languages).
  No observation of the reference.
- **Feature matrix rows:** M23.3

## Purpose

A person who builds a web page sees it beside the code, as an engine really draws it, renewed at every change and in the size of a phone, a tablet or a
desktop, without a browser window and without giving the page a way out. Where this text and SPEC-0395 disagree, SPEC-0395 holds.

## Behaviour

### What is shown

1. **Files:** `html`, `htm` and `xhtml` have a web preview. It opens in the frame of SPEC-0394 (Code, Split, Preview). [GEN]
2. **The page of a development server** opens by its address, `http://localhost:<port>/<path>` or another host the person allowed (SPEC-0395 behaviours 13 to 15).
   It is shown under an address of our own: the page asks our protocol, the IDE asks the server. So paths of the page's own server work; an address
   written out in full that names that server is opened when it is a link and refused when it is a picture, script or call, and is named in the log. [rule 12]
3. **Not over this way:** WebSocket, server-sent events and streams without an end. A development server that announces changes over a WebSocket does not reach the page, so the
   IDE renews the page itself (behaviour 6). The preview says once that the server's own live connection is refused. [SPEC-0395 behaviour 11]

### Renewed at every change

4. **From the editor:** the page and every file it uses are taken from the open editor, unsaved changes included, otherwise from the disk. [SPEC-0220]
5. **When:** a change of any file the page has asked for, 150 ms after the last change and at the latest each second. Files the page has not asked for change
   nothing. A file it asked for in vain counts too, so a page comes alive when a missing file is made. [GEN]
6. **A development server's page** is renewed at a change of any file of the project outside hidden folders, 300 ms after the last one, at the latest every two
   seconds. **Renew at every change** can be switched off per preview; **Reload** always works. [GEN]
7. **How:** the page is loaded again and stays where it was scrolled. A style sheet that changed alone is exchanged in the page without loading it again, so
   the state of the page stays. [GEN]

### Screen sizes

8. **Sizes:** Fit (the space there is), Phone 390 x 844, Small phone 360 x 640, Tablet 820 x 1180, Laptop 1280 x 800, Desktop 1920 x 1080, and Own size with width and
   height from 200 to 3840. **Rotate** exchanges both. The page's own width is the chosen one: its media queries follow. [GEN]
9. **Shown smaller when needed:** a size larger than the space is drawn smaller as a whole, with the percentage beside it; clicks still meet
   what is seen. Nothing is drawn larger than it is. [GEN]
10. **Size is width and density only.** The preview does not claim to be a phone: engine and name stay those of this computer, and the preview says so
    where the size is chosen. [GEN]

### Picture and input

11. **Pictures:** the helper sends the first picture whole and then only the rectangle that changed, at most 30 times a second; when nothing moves for a second it looks
    four times a second, and after input or a renewal at once at full rate again. A preview nobody can see (another tab, a hidden window) sends none. [SPEC-0395 behaviour 23]
12. **No window of the helper is ever put on a screen,** nor does the helper show itself in the dock or take the focus. [GEN]
13. **Input:** mouse, wheel, keys and an input method's text reach the page as a person's input, only while the preview has the focus. [SPEC-0395 behaviour 21]
    **v2:** the right button is not passed on, because the engine would open the system's own menu, a window of the helper (behaviour 12). [rule 12]

### When it does not work

14. Every state has a sentence and a button that helps: not trusted, no sandbox on this system, the start test failed, the server does not answer, the host is not allowed, the
    page ended, the page does not answer. [SPEC-0394 behaviour 25]
15. **Systems:** macOS first. Linux follows with WebKitGTK as a package of the system; until its limits are shown there as they were on macOS, the preview says it is not
    available. Windows: none (ADR-0048 decision 7). [rule 12]

## Acceptance criteria

- **AK-1** (4, 5) Given a page with a style sheet, a script and a picture, when one of them changes on the disk or in the editor, then the page shows it within a second; a change of a file it does not use loads nothing.
- **AK-2** (5) Given a missing file, when it is made, then the page is renewed.
- **AK-3** (7) Given a page with a counter in a script, when only its style sheet changes, then the new style is drawn and the counter keeps its value.
- **AK-4** (2) Given a development server on this computer that is allowed, then its page, a script by a path from the root and a call with a body arrive; without the permission nothing reaches the server.
- **AK-5** (3) Given that server, then no WebSocket reaches it.
- **AK-6** (8) Given a page with `@media (max-width: 400px)`, then it follows Phone, Rotate and Laptop.
- **AK-7** (9) Given a page shown at half its size, then a click on a button's picture presses that button.
- **AK-8** (11) Given a page that moves, then at least 20 different pictures a second arrive at 900 by 700 points; given a page that stands still, then none arrives after the first.
- **AK-9** (12) Given a running helper, then the system's list of windows on the screen names none of it.
- **AK-10** (13) Given a field in the page, when an input method composes a character, then the page sees the composition and its end.
- **AK-11** (window) Opening, choosing a size, reloading, entering and leaving the page each once by mouse alone and once by keyboard alone.
- **AK-12** (window) Every text follows the window's language.

## Out of scope

Tools for developers (elements, network, styles), several pages side by side, touch and slow networks as a simulation, previews for agents (M23.4), previews of
remote projects.

## Known deviations from the reference

None known: the reference was not observed for this.
