import { defineCollection, z } from 'astro:content';
import { docsLoader, i18nLoader } from '@astrojs/starlight/loaders';
import { docsSchema, i18nSchema } from '@astrojs/starlight/schema';

// i18n-ready: a translation adds src/content/i18n/<lang>.json for the interface strings and a
// folder under src/content/docs/ for the pages (astro.config.mjs, `locales`).
export const collections = {
  docs: defineCollection({
    loader: docsLoader(),
    schema: docsSchema({
      extend: z.object({
        // The title in search results and link previews, when the page's own title is too short to
        // say there what the page is about ("Go"). The site's name is added.
        seoTitle: z.string().max(60).optional(),
        // Leave the page out of search engines and the sitemap.
        noindex: z.boolean().default(false),
      }),
    }),
  }),
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema() }),
};
