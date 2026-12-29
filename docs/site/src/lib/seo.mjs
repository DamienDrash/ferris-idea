// What search engines read of a page: its title, canonical address, languages and structured data.
// Pure functions, used by the route middleware (src/route-data.ts) for every page and by the tool
// pages; scripts/check-seo.mjs checks the result in the built site.

export const SITE_NAME = 'Ferris IDEA';
const REPOSITORY = 'https://github.com/DamienDrash/ferris-idea';

// The <title>: the page's `seoTitle` (else its title) with the site's name once.
export const pageTitle = (title) => (title.includes(SITE_NAME) ? title : `${title} | ${SITE_NAME}`);

// Open Graph wants language_TERRITORY ("de_DE"); a tag without a region gets the most likely one.
export function ogLocale(tag) {
  const locale = new Intl.Locale(tag);
  return `${locale.language}_${(locale.region ?? locale.maximize().region)}`;
}

// Text cut to `max` characters, at the end of a sentence if at least `min` are left, else of a word.
export function shorten(text, max = 160, min = 90) {
  if (text.length <= max) return text;
  const sentences = [...text.slice(0, max).matchAll(/[.!?](?=\s)/g)].map((m) => m.index + 1).filter((i) => i >= min);
  if (sentences.length) return text.slice(0, sentences.at(-1));
  const cut = text.slice(0, max - 1);
  return cut.slice(0, cut.lastIndexOf(' ')).replace(/[\s,;:(–-]+$/, '') + '…';
}

// Pages that have a page above them in the address space of the site; the others are directly
// below the home page. Only pages that exist: a sidebar group has no address.
const PARENTS = [
  [/^reference\/mcp-tools\/./, 'reference/mcp-tools', 'MCP tools'],
  [/^changelog\/./, 'changelog', 'Changelog'],
  [/^guides\/databases\/(?!sql-client$)/, 'guides/databases/sql-client', 'SQL client'],
  [/^guides\/languages\/(?!overview$)/, 'guides/languages/overview', 'Language support'],
];

// JSON-LD of a page, only facts the page or its footer shows. `path` is the page's address without
// base and locale ("" for the home page); `url(path)` gives the absolute address in its language.
export function structuredData({ path, title, description, lang, url }) {
  if (path !== '') {
    const parent = PARENTS.find(([pattern]) => pattern.test(path));
    const trail = [[SITE_NAME, url('')], ...(parent && lang === 'en' ? [[parent[2], url(parent[1])]] : []), [title, url(path)]];
    return {
      '@context': 'https://schema.org',
      '@type': 'BreadcrumbList',
      itemListElement: trail.map(([name, item], i) => ({ '@type': 'ListItem', position: i + 1, name, item })),
    };
  }
  return {
    '@context': 'https://schema.org',
    '@graph': [
      { '@type': 'WebSite', '@id': `${url('')}#website`, name: SITE_NAME, url: url(''), description, inLanguage: lang },
      {
        '@type': 'SoftwareApplication',
        '@id': `${url('')}#software`,
        name: SITE_NAME,
        description,
        url: url(''),
        applicationCategory: 'DeveloperApplication',
        applicationSubCategory: 'Integrated development environment',
        // The desktop systems of the install page: macOS, Linux, and Windows as a preview.
        operatingSystem: 'macOS (Apple Silicon and Intel), Linux, Windows 11 (preview)',
        offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
        isAccessibleForFree: true,
        license: 'https://www.apache.org/licenses/LICENSE-2.0',
        downloadUrl: `${REPOSITORY}/releases/latest`,
        sameAs: REPOSITORY,
      },
    ],
  };
}

// "<" never appears in the script element, so no text can close it.
export const jsonLd = (data) => JSON.stringify(data).replaceAll('<', '\\u003c');

// --- MCP tool pages ------------------------------------------------------------------------------

// A page on a tool is worth finding when it says something of its own. Its own words are the
// tool's description and those of its arguments, not the parts every tool page shares.
export const MIN_TOOL_WORDS = 60;
export function toolWords(tool) {
  const texts = [tool.description];
  const visit = (node) => {
    if (!node || typeof node !== 'object') return;
    for (const [key, value] of Object.entries(node)) {
      if (key === 'description' && typeof value === 'string') texts.push(value);
      else visit(value);
    }
  };
  visit(tool.inputSchema);
  return texts.join(' ').split(/\s+/).filter(Boolean).length;
}

// Tools to read next: those the description names, then those of the same area that share the
// most words of the name (`git_branch_delete` and `git_branch_rename`).
export function relatedTools(tool, tools, limit = 6) {
  const words = new Set(tool.name.split('_'));
  const names = new Set(tool.description.match(/\b[a-z]+(?:_[a-z0-9]+)+\b/g) ?? []);
  return tools
    .filter((other) => other.name !== tool.name)
    .map((other) => {
      const shared = other.name.split('_').filter((w) => words.has(w)).length;
      return { other, score: names.has(other.name) ? 100 : other.domain === tool.domain ? shared : 0 };
    })
    .filter(({ score }) => score > 0)
    .sort((a, b) => b.score - a.score || a.other.name.localeCompare(b.other.name))
    .slice(0, limit)
    .map(({ other }) => other);
}
