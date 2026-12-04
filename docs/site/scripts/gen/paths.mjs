import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { writeFileSync } from 'node:fs';

export const SITE = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
export const REPO = join(SITE, '..', '..');
export const OUT = join(SITE, 'src', 'generated');

export function writeJson(name, value) {
  writeFileSync(join(OUT, name), JSON.stringify(value, null, 1) + '\n');
}

export function fail(message) {
  console.error(`gen: ${message}`);
  process.exit(1);
}
