// The Ferris IDEA documentation website (ADR-0039). Static output only: no server, no analytics,
// no cookies, no request to a third party at run time. Fonts, search and scripts are served from
// the site itself.
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { satteri } from '@astrojs/markdown-satteri';
import { baseLinks } from './src/lib/base-links.mjs';
import { cspIntegration } from './src/lib/csp.mjs';
import { LOCALES, starlightLocales } from './src/lib/locales.mjs';
import { seoFiles } from './src/lib/seo-files.mjs';
import { sidebar } from './src/sidebar.mjs';

// GitHub Pages of the public repository serves the site under /ferris-idea/. A custom domain
// later sets SITE_URL to its origin and SITE_BASE to "/".
const site = process.env.SITE_URL ?? 'https://damiendrash.github.io';
const base = process.env.SITE_BASE ?? '/ferris-idea';

export default defineConfig({
  site,
  base,
  trailingSlash: 'always',
  // Images are served as they are committed (optimised once by the media pipeline), so the build
  // needs no native image library.
  image: { service: { entrypoint: 'astro/assets/services/noop' } },
  // Code blocks are highlighted by Expressive Code (Starlight) with classes, not inline styles.
  markdown: { processor: satteri({ hastPlugins: [baseLinks(base)] }), syntaxHighlight: false },
  integrations: [
    starlight({
      title: 'Ferris IDEA',
      description:
        'Documentation of Ferris IDEA, a Rust-native IDE with a built-in SQL client, where you and the AI you choose build software together.',
      logo: { dark: '../design/assets/idecraft-symbol.svg', light: '../design/assets/idecraft-symbol-light.svg', alt: 'Ferris IDEA' },
      favicon: '/favicon.svg',
      // The card that X, Mastodon, chat apps and search results show for a link to the site: the
      // social preview of the repository (docs/design/assets/idecraft-social-preview.png).
      head: [
        { tag: 'meta', attrs: { property: 'og:image', content: `${site}${base}/social-preview.png` } },
        { tag: 'meta', attrs: { property: 'og:image:width', content: '1280' } },
        { tag: 'meta', attrs: { property: 'og:image:height', content: '640' } },
        {
          tag: 'meta',
          attrs: { property: 'og:image:alt', content: 'Ferris IDEA. Your IDE. Your database. Your model.' },
        },
        { tag: 'meta', attrs: { name: 'twitter:image', content: `${site}${base}/social-preview.png` } },
      ],
      social: [{ icon: 'github', label: 'Ferris IDEA on GitHub', href: 'https://github.com/DamienDrash/ferris-idea' }],
      editLink: { baseUrl: 'https://github.com/DamienDrash/ferris-idea/edit/main/docs/site/' },
      // English is the root locale and canonical; a translation adds its folder under
      // src/content/docs/ and its file under src/locales/ (docs/TRANSLATIONS.md). A page without a
      // translation is shown in English with Starlight's notice that it is not translated yet.
      defaultLocale: 'root',
      locales: {
        root: { label: 'English', lang: 'en' },
        ...starlightLocales,
      },
      lastUpdated: false,
      // Canonical address, languages, titles and structured data of every page.
      routeMiddleware: './src/route-data.ts',
      credits: false,
      customCss: [
        '@fontsource-variable/inter/index.css',
        '@fontsource/jetbrains-mono/400.css',
        './src/generated/tokens.css',
        './src/styles/theme.css',
        './src/styles/motion.css',
      ],
      components: {
        Banner: './src/components/overrides/Banner.astro',
        Footer: './src/components/overrides/Footer.astro',
        MarkdownContent: './src/components/overrides/MarkdownContent.astro',
        PageTitle: './src/components/overrides/PageTitle.astro',
      },
      expressiveCode: {
        themes: ['nord', 'github-light'],
        styleOverrides: { borderRadius: '6px', codeFontFamily: 'var(--sl-font-mono)' },
      },
      // A page's title is in the index twice, as its heading and as metadata, and only the heading can
      // count less on the generated pages (src/lib/search-weight.mjs), so the metadata counts 2 instead of 5.
      // Starlight's own values hardly count how often a word stands on a page and favour names that look
      // like it, so "docker" and "breakpoint" led to generated tool pages. These were measured with 25 queries.
      pagefind: { ranking: { pageLength: 0.1, termFrequency: 1, termSaturation: 1.4, termSimilarity: 3, metaWeights: { title: 2 } } },
      tableOfContents: { minHeadingLevel: 2, maxHeadingLevel: 3 },
      sidebar,
    }),
    // After Starlight, whose sitemap it replaces.
    seoFiles({ site, base, locales: Object.keys(LOCALES) }),
    // Last: a Content-Security-Policy per page with the hashes of exactly its inline scripts.
    cspIntegration(),
  ],
});
