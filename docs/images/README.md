# Pictures of the window

| File | Shows | Used by |
|---|---|---|
| `hero-dark.webp` | the main window in the dark theme | README, home page of the website |
| `hero-light.webp` (does not exist yet) | the same window in the light theme | home page of the website, as soon as the file exists |
| `database.webp` | SQL, result grid, schema tree | README, the page *Query and edit data* |
| `shot-1-hero-dark.png`, `shot-2-database.png` | hero and database before version 1.0 | translations of the README and other texts that still name them |

The WebP files were made on 2027-01-01 from the source for v1.21.0. It was a debug build that draws the
window off-screen, without a window on the desktop. That is why the three window buttons of macOS are
missing at the top left. The project, its Git user and the agent are made up: the agent is a script that
sends one answer and one edit request, without a model. The two PNG files are screenshots of the
real window, taken on 2026-11-14 with a debug build of commit `970f18e3`.

## Replace the hero picture

The README and the home page show the same file, so one new file replaces it in both.

1. Write the new picture over `hero-dark.webp`. The website takes its size from the file. For the light
   theme add `hero-light.webp`: the home page finds it by itself, and in the README the picture goes into a
   `<picture>` with both. In v1.16.0 the code on the line the debugger stopped at is hard to read in the
   light theme, so there is no light picture of it.
2. Change the alt text and the caption in `README.md` and in `docs/site/src/content/docs/index.mdx` (and
   in the translated home pages) to what the new picture shows, with its build and date.

What the picture needs:

- **Build:** the current release, or a build of its source; the caption says which. No folder or label with an earlier name of the
  project is in view.
- **Project:** a small made-up project under `~/Projects/demo-shop`, trusted, with a clean Git state but
  for the change below. No real name, host, account or home folder is visible.
- **State:** the project tree on the left; in the middle a source file paused at a breakpoint, with the
  values beside the code; on the right the AI Chat with one session whose request to edit a file waits
  for an answer, so that its card with the diff and its buttons is readable; below, the Debug window
  with the variables. No dialog, tooltip or bar of the UI driver covers anything.
- **Size:** the window at 1440 × 1000 points, exported at 2× and scaled to 1600 pixels in width, WebP of
  quality 80 to 85, below 200 KB. Both files have the same size and show the same state.
- **Theme:** Ferris IDEA Dark for `hero-dark.webp`, Ferris IDEA Light for `hero-light.webp`, both with the
  editor font at its default size.
