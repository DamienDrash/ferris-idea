// Writes everything the site derives from the repository and from the released program into
// src/generated/ (not committed). Nothing in a reference page is written by hand: the tool list,
// the command line and the shortcuts come from their sources at build time (ADR-0039).
//
//   node scripts/gen.mjs                  everything; the program from the latest public release
//   FERRIS_IDEA_BIN=<path> node scripts/gen.mjs        the program you built instead
//   FERRIS_IDEA_RELEASE=v1.6.0 node scripts/gen.mjs    a given release
//   node scripts/gen.mjs --offline        skip the program; reuse earlier output if there is one
import { mkdirSync } from 'node:fs';
import { genTokens } from './gen/tokens.mjs';
import { genShortcuts } from './gen/shortcuts.mjs';
import { genCosts } from './gen/costs.mjs';
import { genChangelog } from './gen/changelog.mjs';
import { genProgram } from './gen/program.mjs';
import { checkTours } from './gen/tours.mjs';
import { OUT } from './gen/paths.mjs';

mkdirSync(OUT, { recursive: true });
const offline = process.argv.includes('--offline');
const steps = [
  ['tokens', genTokens],
  ['shortcuts', genShortcuts],
  ['costs', genCosts],
  ['changelog', genChangelog],
  ['tours', checkTours],
  ['program', () => genProgram({ offline })],
];
for (const [name, step] of steps) {
  const started = Date.now();
  const note = await step();
  console.log(`gen ${name}: ${note} (${Date.now() - started} ms)`);
}
