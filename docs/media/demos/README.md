# Demo animations

The animated WebP files here were shown in the README up to v1.16.0 and still are in its
translations. Each
one is a sequence of real screenshots of the Ferris IDEA window; nothing is drawn, mocked up or
edited afterwards, apart from cropping and scaling.

## How they were made (2026-12-01)

- **Build:** the notarized release DMG of v1.5.1 from the public release, checked against
  `SHA256SUMS`, started as `ferris-idea ui <demo project> --trust` with a throwaway settings folder
  (`FERRIS_IDEA_CONFIG_DIR`), `FERRIS_IDEA_NO_TAKEOVER=1` and `FERRIS_IDEA_UI_BACKGROUND=1`, theme
  Ferris IDEA Dark.
- **Driving:** a script called the window's own UI driver
  ([SPEC-0319](../../specifications/SPEC-0319-ui-driver.md)) with `ferris-idea drive click`,
  `press`, `invoke`, `open`, `type-text` and `hover`, under the right `ui` (and `write` for typing)
  in the throwaway grant file. The bar "Automated by ferris-idea-drive" is the window's own sign
  that a script drives it.
- **Frames:** after each step, `ferris-idea drive screenshot` wrote the window as the window draws
  it (no screen recording). Each frame is shown for a fixed time chosen per step; consecutive
  identical frames are merged.
- **Encoding:** Pillow 11.3 wrote animated WebP (lossy, quality 80 to 85), cropped to the relevant
  part of the window and scaled to 1,500 or 1,600 pixels wide, about 2× for the README's width.
- **Demo data:** a throwaway project `~/Projects/demo-shop` with three small Python files, deleted
  afterwards. The 18 demo tickets and three iterations were written as files of the private ticket
  store, as people `alex`, `sam` and `mia`; no real person or project.
- **AI suggestion:** the inline completion asked a stand-in server on `127.0.0.1` that answers
  every fill-in-the-middle request with one fixed suggestion (minus what is already typed). No model,
  no provider and no API key were involved.

| File | Shows | Steps |
|---|---|---|
| `tickets-boards.webp` | List, Kanban, Scrum, Gantt, Eisenhower on the same tickets, IDE zoom 80 % | `click id=tickets-view-…`, `click id=tickets-card-…` |
| `tickets-kanban-move.webp` | Move to along the state table on the Kanban board | `click id=tickets-move-ready`, `…-assigned`, `…-in_progress` |
| `inline-completion-word-line.webp` | inline suggestion taken with ⌥→ three times and ⌘→ twice | `type-text` Return, `press alt-right`, `press cmd-right` |
| `zoom-ide.webp` | Zoom IDE from 100 % to 200 %, back, down to 80 % and back | `invoke ZoomInIdeAction`, `invoke ZoomOutIdeAction` |

Not recorded: Run Anything (Control twice) and Tab in Search Everywhere, because the UI driver
reserves `RunAnything` for the user and has no declared effect for Tab in that popup.
