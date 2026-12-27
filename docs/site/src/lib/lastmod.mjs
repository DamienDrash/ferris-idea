// The day a page's source last changed, for the sitemap. Never the day of the build: a wrong date
// teaches a search engine to ignore all of them, so a page whose date is not known gets none.
//
//   1. src/data/lastmod.json, which the export to the public repository writes from the full
//      history: { "<path in the repository>": { "date": "YYYY-MM-DD", "sha256": "…" } }. A date
//      counts only while the file still has that content.
//   2. The Git history of this checkout, if it is complete.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = fileURLToPath(new URL('../../../../', import.meta.url));
const RECORD = join(REPO, 'docs/site/src/data/lastmod.json');
const DOCS = 'docs/site/src/content/docs';

function fromGit() {
  const git = (...args) => execFileSync('git', ['-C', REPO, ...args], { encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'ignore'] });
  const dates = new Map();
  try {
    if (git('rev-parse', '--is-shallow-repository').trim() !== 'false') return dates;
    const changed = new Set(git('diff', '--name-only', 'HEAD', '--', DOCS, 'CHANGELOG.md').split('\n'));
    let date;
    for (const line of git('-c', 'core.quotePath=false', 'log', '--format=@%cs', '--name-only', '--', DOCS, 'CHANGELOG.md').split('\n')) {
      if (line.startsWith('@')) date = line.slice(1);
      else if (line && !dates.has(line) && !changed.has(line)) dates.set(line, date);
    }
  } catch {
    // No Git, or not a checkout (a source archive): no dates.
  }
  return dates;
}

export function lastModified() {
  const record = existsSync(RECORD) ? JSON.parse(readFileSync(RECORD, 'utf8')) : null;
  const git = record ? null : fromGit();
  return (path) => {
    if (git) return git.get(path) ?? null;
    const known = record[path];
    const file = join(REPO, path);
    if (!known || !existsSync(file)) return null;
    return createHash('sha256').update(readFileSync(file)).digest('hex') === known.sha256 ? known.date : null;
  };
}

// The source of a page by its address below the base ("de/faq"), or null for a page whose content
// is generated from the program: when that changed is not recorded.
export function sourceOf(path) {
  if (path === 'changelog') return 'CHANGELOG.md';
  if (path.startsWith('changelog/')) return null; // the day of one version, not of the file
  if (/(^|\/)reference(\/|$)/.test(path)) return null;
  const candidates = [`${path}.mdx`, `${path}.md`, join(path, 'index.mdx')].map((p) => `${DOCS}/${p}`);
  return candidates.find((p) => existsSync(join(REPO, p))) ?? null;
}
