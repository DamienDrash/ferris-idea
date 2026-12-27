| SPEC-0390/AK-1 | `web-try/page/app.js`, `web-try/page/editor.js` | `web-try/test/try.mjs` "AK-1 mouse alone", "AK-1 keyboard alone" |
| SPEC-0390/AK-2 | `web-try/page/editor.js` (`before`), `web-try/engine/src/project.rs` | `web-try/test/try.mjs` "AK-2" |
| SPEC-0390/AK-3 | `web-try/page/editor.js` (`took`, `draw`) | `web-try/test/try.mjs` "AK-3" |
| SPEC-0390/AK-4 | `web-try/engine/src/project.rs` (`Doc::follow`, `Doc::view`), `web-try/engine/src/sql.rs` | `web-try/engine/src/calls.rs`: `colours_after_edits_equal_those_of_a_fresh_document`, `offsets_are_utf16_units`; `web-try/test/try.mjs` "AK-4" |
| SPEC-0390/AK-5 | `web-try/engine/src/project.rs` (`Project::search`), `web-try/page/app.js` (`look`) | `web-try/test/try.mjs` "AK-5" (two) |
| SPEC-0390/AK-6 | `web-try/page/index.html` (policy), `web-try/page/connection.js` | `web-try/test/try.mjs` "AK-6" |
| SPEC-0390/AK-7 | `web-try/page/tokens.css`, `web-try/page/index.html` | `web-try/test/try.mjs` "AK-7" |
| SPEC-0390/AK-8 | `web-try/page/style.css`, `web-try/page/app.js` (`arrange`, `fold`) | `web-try/test/try.mjs` "AK-8" (two) |
| SPEC-0390/AK-9 | `web-try/page/index.html` (guide), `web-try/engine/src/project.rs` (`Project::call`) | `web-try/engine/src/calls.rs`: `what_the_page_does_not_have_is_refused`; no announcement: `web-try/test/try.mjs` "AK-11 the note can be closed" |
| SPEC-0390/AK-10 | `web-try/build.sh` | `web-try/test/try.mjs` "K3"; the size by the build |
| SPEC-0390/AK-11 | `web-try/page/app.js`, `web-try/page/connection.js` | `web-try/test/try.mjs` "AK-11" (three) |
| SPEC-0390/AK-14 | `web-try/page/` | `web-try/test/try.mjs` with `web-try/test/other_browsers.mjs` in Firefox and in WebKit; open: VoiceOver (a person) |
