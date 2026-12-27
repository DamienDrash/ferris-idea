// CHANGELOG.md -> the Changelog (src/content/docs/changelog/, not committed): a list of every
// version, and one page per minor version line (1.16 holds v1.16.0 and its patches). The text stays
// as released; only relative links are pointed at the public repository, where their files are.
// What is under "Unreleased" is left out: the site describes released versions.
//
// The list keeps a heading per version, so an address such as
// /changelog/#ferris-idea-v1160--2026-12-26 from the time of the single page still leads there.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { REPO, SITE } from './paths.mjs';

const BLOB = 'https://github.com/DamienDrash/ferris-idea/blob/main/';
const OUT = join(SITE, 'src', 'content', 'docs', 'changelog');
const NOTE = '<!-- Generated from CHANGELOG.md by scripts/gen.mjs; edit CHANGELOG.md (through changelog.d/), not this file. -->';
const HEADING = /^## ((?:Ferris IDEA|IDECraft) v((\d+)\.(\d+)\.\d+) — (\d{4}-\d{2}-\d{2}))$/m; // rebrand:keep

// The id the site gives a heading (github-slugger, for the characters these headings have).
const slug = (heading) => heading.toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').replaceAll(' ', '-');

const page = (front, body) => ['---', ...front, 'editUrl: false', '---', '', NOTE, '', body.trim(), ''].join('\n');

// "12 added, 3 changed and 8 fixed": the entries under each group of a version.
function counts(body) {
  const parts = body.split(/^### /m).slice(1).map((group) => [group.split('\n')[0].trim().toLowerCase(), (group.match(/^- /gm) ?? []).length]);
  const said = parts.filter(([, n]) => n).map(([name, n]) => (name === 'security' ? `${n} on security` : `${n} ${name}`));
  return said.length > 1 ? `${said.slice(0, -1).join(', ')} and ${said.at(-1)}` : (said[0] ?? '');
}

export function genChangelog() {
  const text = readFileSync(join(REPO, 'CHANGELOG.md'), 'utf8')
    .replace(/\]\((?!https?:|mailto:|#)([^)\s]+)\)/g, (_, target) => `](${BLOB}${posix.normalize(target)})`);
  const versions = text
    .split(/^(?=## )/m)
    .map((section) => ({ section, m: HEADING.exec(section) }))
    .filter(({ m }) => m)
    .map(({ section, m }) => ({ section, heading: m[1], version: m[2], line: `${m[3]}.${m[4]}`, date: m[5] }));
  if (!versions.length) throw new Error('CHANGELOG.md: no version found');

  rmSync(OUT, { recursive: true, force: true });
  rmSync(`${OUT}.md`, { force: true }); // the single page of earlier builds
  mkdirSync(OUT, { recursive: true });

  const lines = new Map();
  for (const v of versions) lines.set(v.line, [...(lines.get(v.line) ?? []), v]);
  const address = (line) => `/changelog/${line.replace('.', '-')}/`;

  for (const [line, own] of lines) {
    const [first, last] = [own.at(-1), own[0]];
    const when = own.length > 1 ? `v${first.version} of ${first.date} to v${last.version} of ${last.date}` : `v${last.version} of ${last.date}`;
    const front = [
      `title: "Changes in ${line}"`,
      `seoTitle: "Ferris IDEA ${line} release notes"`,
      `description: "Release notes of Ferris IDEA ${line}, ${when}: every change for users, each with its pull request, and the stage of the project."`,
    ];
    writeFileSync(join(OUT, `${line.replace('.', '-')}.md`), page(front, `[All versions](/changelog/)\n\n${own.map((v) => v.section.trim()).join('\n\n')}`));
  }

  const list = versions.map(({ section, heading, version, line }) => {
    const stage = /^Stage: (.+)$/m.exec(section)?.[1];
    const said = [stage && `Stage: ${stage}.`, counts(section) && `Entries: ${counts(section)}.`].filter(Boolean).join(' ');
    return `## ${heading}\n\n${said ? `${said} ` : ''}[Read the changes in v${version}](${address(line)}#${slug(heading)})`;
  });
  const front = [
    'title: Changelog',
    'seoTitle: Changelog and release notes',
    'description: Every released version of Ferris IDEA with what was added, changed and fixed for its users, and the stage of the project, newest first.',
    'tableOfContents:',
    '  maxHeadingLevel: 2',
  ];
  const intro = [
    'Every released version, newest first. The most important changes in plain words: [What\'s new](/whats-new/).',
    '',
    'Versions follow [Semantic Versioning](https://semver.org/). Numbers in parentheses are pull requests. The same text as one',
    `file: [CHANGELOG.md](${BLOB}CHANGELOG.md).`,
  ].join('\n');
  writeFileSync(join(OUT, 'index.md'), page(front, `${intro}\n\n${list.join('\n\n')}`));
  return `${versions.length} versions on ${lines.size} pages`;
}
