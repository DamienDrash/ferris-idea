// The information architecture (Diátaxis): Get started is learning, Guides are tasks by use case,
// Reference is looked up (and generated where a source exists), Explanation is understanding.
// Every group lists its folder, so a new page appears by being added; its place comes from
// `sidebar.order` in the page's front matter. docs/site/CONTRIBUTING-CONTENT.md has the briefs.
//
// A page with `draft: true` is left out of the published site (Starlight). A guide group whose
// pages are all drafts is left out of the published sidebar too; `astro dev` shows every group.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sidebarTranslations } from './lib/locales.mjs';

const DOCS = fileURLToPath(new URL('./content/docs/', import.meta.url));
const dev = process.argv.includes('dev');

function published(directory) {
  const dir = join(DOCS, directory);
  if (!existsSync(dir)) return false;
  return readdirSync(dir, { recursive: true })
    .filter((f) => /\.mdx?$/.test(f))
    .some((f) => !/^---[\s\S]*?^draft:\s*true\s*$[\s\S]*?^---/m.test(readFileSync(join(dir, f), 'utf8')));
}

// Labels in the other languages of the site: the `sidebar` of each src/locales/<locale>.json.
const translations = sidebarTranslations;

const group = (label, directory, collapsed = true) =>
  dev || published(directory)
    ? [{ label, translations: translations(label), collapsed, items: [{ autogenerate: { directory } }] }]
    : [];

export const GUIDES = [
  ['Work in a project', 'guides/project'],
  ['Languages', 'guides/languages'],
  ['Databases', 'guides/databases'],
  ['Run, test and debug', 'guides/run-debug'],
  ['Profiling', 'guides/profiling'],
  ['Version control', 'guides/vcs'],
  ['HTTP client', 'guides/http'],
  ['Terminal', 'guides/terminal'],
  ['Remote, containers and WSL', 'guides/remote'],
  ['Team and pairing', 'guides/team'],
  ['AI chat and agents', 'guides/ai'],
  ['Project management', 'guides/planning'],
  ['Plugins', 'guides/plugins'],
  ['Settings and keymaps', 'guides/settings'],
];

const guides = GUIDES.flatMap(([label, directory]) => group(label, directory));

export const sidebar = [
  ...group('Get started', 'start', false),
  ...(guides.length ? [{ label: 'Guides', translations: translations('Guides'), items: guides }] : []),
  ...group('Reference', 'reference', false),
  ...group('Explanation', 'explanation', false),
  { label: 'Questions and answers', translations: translations('Questions and answers'), link: '/faq/' },
  { label: 'Translate Ferris IDEA', translations: translations('Translate Ferris IDEA'), link: '/translate/' },
  { label: 'Changelog', translations: translations('Changelog'), link: '/changelog/' },
];
