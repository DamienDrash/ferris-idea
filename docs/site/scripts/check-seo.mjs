// Checks what search engines read of the built site (dist/). Fails for:
//
//   title        missing, used twice, longer than 65 characters (or 80 for a tool, whose name is given)
//   description  missing, used twice, outside 50 to 170 characters (25 for Chinese)
//   canonical    missing, more than one, or not the page itself; a page shown in English because it
//                has no translation must name the English page
//   hreflang     a page that does not exist in the language, a link that is not returned, no
//                x-default, or links on a page that is not an original
//   sitemap      an address that is not an original, is kept out of the index or is there twice; an
//                original that is missing; a date in the future
//   JSON-LD      not valid JSON, no @context or @type, an address outside the site's pages, or
//                missing on an original
//   links        an original no other page links to
//
//   node scripts/check-seo.mjs dist             base and origin from SITE_BASE and SITE_URL
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { LOCALES } from '../src/lib/locales.mjs';
import { builtPages } from '../src/lib/seo-files.mjs';

const dist = process.argv[2] ?? 'dist';
const root = new URL((process.env.SITE_BASE ?? '/ferris-idea').replace(/\/?$/, '/'), process.env.SITE_URL ?? 'https://damiendrash.github.io').href;
const address = (path) => root + (path ? path + '/' : '');
const DOCS = new URL('../src/content/docs/', import.meta.url).pathname;

const problems = [];
const problem = (page, text) => problems.push(`/${page.path ?? page}: ${text}`);
// Not the page for an address that does not exist, nor its copy below each language: noindex, no canonical address.
const all = [...builtPages(dist)].filter((p) => !/^(404\.html|[a-z-]+\/404)$/.test(p.path));
const byUrl = new Map(all.map((p) => [address(p.path), p]));

const locale = (path) => (path.split('/')[0] in LOCALES ? path.split('/')[0] : null);
const inEnglish = (path) => (locale(path) ? path.slice(locale(path).length).replace(/^\//, '') : path);
// Read from the sources, not from the page: is there a text in this page's language?
const translated = (path) => ['.mdx', '.md', '/index.mdx', '/index.md'].some((end) => existsSync(join(DOCS, path + end)));

const linked = new Set();
for (const page of all) {
  for (const m of page.html.matchAll(/<a\b[^>]*\shref="([^"#?]+)/g)) {
    const target = new URL(m[1], address(page.path)).href;
    if (target !== address(page.path)) linked.add(target);
  }
}

const originals = [];
const seen = { title: new Map(), description: new Map() };
for (const page of all) {
  const fallback = locale(page.path) && !translated(page.path);
  const expected = address(fallback ? inEnglish(page.path) : page.path);
  if (page.canonicals !== 1) problem(page, `${page.canonicals} canonical links`);
  else if (page.canonical !== expected) problem(page, `canonical ${page.canonical}, expected ${expected}`);
  if (fallback) {
    if (page.alternates.length) problem(page, 'hreflang on a page that is not translated');
    continue;
  }
  const tool = page.path.startsWith('reference/mcp-tools/');
  for (const [what, min, max] of [['title', 10, tool ? 80 : 65], ['description', locale(page.path) === 'zh-cn' || tool ? 25 : 50, 170]]) {
    const text = page[what]?.trim();
    if (!text) problem(page, `no ${what}`);
    else {
      if (text.length < min || text.length > max) problem(page, `${what} of ${text.length} characters (${min} to ${max}): ${text}`);
      if (seen[what].has(text)) problem(page, `same ${what} as /${seen[what].get(text)}`);
      seen[what].set(text, page.path);
    }
  }
  const languages = new Map(page.alternates);
  if (languages.size !== page.alternates.length) problem(page, 'a language named twice by hreflang');
  if (languages.size && languages.get('x-default') !== address(inEnglish(page.path))) problem(page, 'hreflang x-default is not the English page');
  if (languages.size && ![...languages].some(([l, url]) => l !== 'x-default' && url === address(page.path))) problem(page, 'hreflang does not name the page itself');
  if (!languages.size && (locale(page.path) || Object.keys(LOCALES).some((l) => translated([l, page.path].filter(Boolean).join('/'))))) problem(page, 'translated, but no hreflang');
  for (const [language, url] of languages) {
    const other = byUrl.get(url);
    if (!other) problem(page, `hreflang ${language} names ${url}, which does not exist`);
    else if (locale(other.path) && !translated(other.path)) problem(page, `hreflang ${language} names ${url}, which is not translated`);
    else if (language !== 'x-default') {
      if (language !== (LOCALES[locale(other.path)]?.lang ?? 'en')) problem(page, `hreflang ${language} names ${url}, which is in another language`);
      if (!other.alternates.some(([, back]) => back === address(page.path))) problem(page, `hreflang ${language}: ${url} does not link back`);
    }
  }
  if (!page.jsonLd.length) problem(page, 'no JSON-LD');
  for (const text of page.jsonLd) {
    try {
      const data = JSON.parse(text);
      if (data['@context'] !== 'https://schema.org') problem(page, 'JSON-LD without @context https://schema.org');
      for (const node of data['@graph'] ?? [data]) {
        if (!node['@type']) problem(page, 'JSON-LD without @type');
        for (const step of node.itemListElement ?? []) if (!byUrl.has(step.item) || !step.name) problem(page, `JSON-LD breadcrumb to ${step.item}`);
      }
    } catch (e) {
      problem(page, `JSON-LD is not valid: ${e.message}`);
    }
  }
  if (page.noindex) continue;
  if (page.path && !linked.has(address(page.path))) problem(page, 'no page links to it');
  originals.push(address(page.path));
}

const sitemap = readFileSync(join(dist, 'sitemap-0.xml'), 'utf8');
const entries = [...sitemap.matchAll(/<url><loc>([^<]*)<\/loc>(?:<lastmod>([^<]*)<\/lastmod>)?<\/url>/g)];
const listed = new Set();
const today = new Date().toISOString().slice(0, 10);
for (const [, url, date] of entries) {
  if (listed.has(url)) problem('sitemap', `${url} twice`);
  listed.add(url);
  if (!originals.includes(url)) problem('sitemap', `${url} is not an original that may be indexed`);
  if (date && (!/^\d{4}-\d{2}-\d{2}$/.test(date) || date > today)) problem('sitemap', `${url} changed on ${date}`);
}
for (const url of originals) if (!listed.has(url)) problem('sitemap', `${url} is missing`);

if (problems.length) {
  console.error(problems.slice(0, 200).join('\n'));
  console.error(`check-seo: ${problems.length} problem(s) in ${all.length} pages`);
  process.exit(1);
}
console.log(
  `check-seo: ${all.length} pages, ${originals.length} of them originals in the sitemap (${entries.filter((e) => e[2]).length} dated); ` +
    'titles, descriptions, canonical links, languages and structured data hold',
);
