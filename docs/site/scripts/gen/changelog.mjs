// CHANGELOG.md -> the Changelog page (src/content/docs/changelog.md, not committed). The text stays
// as released; only relative links are pointed at the public repository, where their files are.
import { readFileSync, writeFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { REPO, SITE } from './paths.mjs';

const BLOB = 'https://github.com/DamienDrash/ferris-idea/blob/main/';

export function genChangelog() {
  const text = readFileSync(join(REPO, 'CHANGELOG.md'), 'utf8');
  const body = text
    .replace(/^# Changelog\n+/, '')
    .replace(/\]\((?!https?:|mailto:|#)([^)\s]+)\)/g, (_, target) => `](${BLOB}${posix.normalize(target)})`);
  const versions = (body.match(/^## (?:Ferris IDEA|IDECraft) v/gm) ?? []).length; // rebrand:keep
  const page = [
    '---',
    'title: Changelog',
    'seoTitle: Changelog and release notes',
    'description: Every released version of Ferris IDEA with what was added, changed and fixed for its users, and the stage of the project, newest first.',
    'tableOfContents:',
    '  maxHeadingLevel: 2',
    'editUrl: false',
    '---',
    '',
    '<!-- Generated from CHANGELOG.md by scripts/gen.mjs; edit CHANGELOG.md (through changelog.d/), not this file. -->',
    '',
    body,
  ].join('\n');
  writeFileSync(join(SITE, 'src', 'content', 'docs', 'changelog.md'), page);
  return `${versions} versions`;
}
