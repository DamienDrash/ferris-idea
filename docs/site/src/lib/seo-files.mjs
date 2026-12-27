// After the build: the sitemap with exactly the pages that are their own original and may be
// indexed (Starlight's own lists every address), and llms.txt, the same English pages with their
// descriptions for language models (https://llmstxt.org). Both are read from the built pages, so
// they cannot say something else than the pages do.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { GUIDES } from '../sidebar.mjs';
import { lastModified, sourceOf } from './lastmod.mjs';

const unescape = (s) =>
  s.replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n))).replace(/&#x([\da-f]+);/gi, (_, n) => String.fromCodePoint(parseInt(n, 16)))
    .replaceAll('&quot;', '"').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&amp;', '&');
const first = (html, pattern) => (pattern.exec(html)?.[1] === undefined ? null : unescape(pattern.exec(html)[1]));

// What the head of a built page says to a search engine.
export function readHead(html) {
  const head = html.slice(0, html.indexOf('</head>'));
  return {
    title: first(head, /<title>([^<]*)<\/title>/),
    description: first(head, /<meta name="description" content="([^"]*)"/),
    canonical: first(head, /<link rel="canonical" href="([^"]*)"/),
    canonicals: (head.match(/<link rel="canonical"/g) ?? []).length,
    noindex: /<meta name="robots" content="[^"]*noindex/.test(head),
    alternates: [...head.matchAll(/<link rel="alternate" hreflang="([^"]*)" href="([^"]*)"/g)].map((m) => [m[1], unescape(m[2])]),
    jsonLd: [...head.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)].map((m) => m[1]),
  };
}

export function* builtPages(dist) {
  for (const entry of readdirSync(dist, { recursive: true }).sort()) {
    const file = entry.split(sep).join('/');
    if (!file.endsWith('.html')) continue;
    const html = readFileSync(join(dist, file), 'utf8');
    yield { path: file.replace(/(^|\/)index\.html$/, '$1').replace(/\/$/, ''), html, ...readHead(html) };
  }
}

const SECTIONS = [
  ['Get started', 'start/'],
  ...GUIDES.map(([label, directory]) => [label, directory + '/']),
  ['Explanation', 'explanation/'],
  ['Reference', 'reference/'],
  ['More', ''],
];

function llmsTxt(home, pages) {
  const rest = new Set(pages.filter((p) => p !== home && !p.path.startsWith('reference/mcp-tools/')));
  const lines = [`# Ferris IDEA`, '', `> ${home.description}`, ''];
  for (const [label, prefix] of SECTIONS) {
    const own = [...rest].filter((p) => p.path.startsWith(prefix));
    if (!own.length) continue;
    lines.push(`## ${label}`, '');
    for (const p of own) {
      rest.delete(p);
      lines.push(`- [${p.title.replace(/ \| Ferris IDEA$/, '')}](${p.canonical}): ${p.description}`);
    }
    lines.push('');
  }
  return lines.join('\n');
}

export function seoFiles({ site, base, locales }) {
  return {
    name: 'ferris-idea-seo-files',
    hooks: {
      'astro:build:done': ({ dir, logger }) => {
        const dist = fileURLToPath(dir);
        const root = new URL(base.replace(/\/?$/, '/'), site).href;
        const address = (path) => root + (path ? path + '/' : '');
        const originals = [...builtPages(dist)].filter((p) => !p.noindex && p.canonical === address(p.path));
        const modified = lastModified();
        let dated = 0;
        const urls = originals.map(({ path, canonical }) => {
          const source = sourceOf(path);
          const date = source && modified(source);
          if (date) dated++;
          return `<url><loc>${canonical}</loc>${date ? `<lastmod>${date}</lastmod>` : ''}</url>`;
        });
        const xml = (body) => `<?xml version="1.0" encoding="UTF-8"?>\n${body}\n`;
        const ns = 'xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"';
        writeFileSync(join(dist, 'sitemap-0.xml'), xml(`<urlset ${ns}>\n${urls.join('\n')}\n</urlset>`));
        writeFileSync(join(dist, 'sitemap-index.xml'), xml(`<sitemapindex ${ns}><sitemap><loc>${root}sitemap-0.xml</loc></sitemap></sitemapindex>`));
        const english = originals.filter((p) => !locales.includes(p.path.split('/')[0]));
        writeFileSync(join(dist, 'llms.txt'), llmsTxt(english.find((p) => p.path === ''), english));
        logger.info(`sitemap with ${urls.length} pages, ${dated} of them dated; llms.txt`);
      },
    },
  };
}
