// The languages of the site besides English (docs/TRANSLATIONS.md). One file per locale in
// src/locales/<locale>.json, named after the locale's folder under src/content/docs/, so adding a
// language adds files and changes none:
//
//   label         the language's name in itself (the language picker)
//   lang          its BCP 47 tag
//   dir           "ltr" or "rtl"
//   review        "needed" until a native speaker reviewed the translation, then "done"
//   notice        the footer's independence notice in the language, saying English applies
//   reviewNotice  the banner over every translated page while review is "needed"
//   sidebar       labels of the sidebar groups, by English label
//
// Read with the file system here (astro.config.mjs and the sidebar run in Node); components read
// the same files with import.meta.glob.
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

const DIR = fileURLToPath(new URL('../locales/', import.meta.url));
const REQUIRED = ['label', 'lang', 'dir', 'review', 'notice', 'reviewNotice', 'sidebar'];

export const LOCALES = Object.fromEntries(
  readdirSync(DIR)
    .filter((f) => f.endsWith('.json'))
    .sort()
    .map((f) => {
      const locale = f.slice(0, -'.json'.length);
      const data = JSON.parse(readFileSync(join(DIR, f), 'utf8'));
      const missing = REQUIRED.filter((key) => !(key in data));
      if (missing.length) throw new Error(`src/locales/${f}: missing ${missing.join(', ')}`);
      if (!['ltr', 'rtl'].includes(data.dir)) throw new Error(`src/locales/${f}: dir must be ltr or rtl`);
      if (!['needed', 'done'].includes(data.review)) throw new Error(`src/locales/${f}: review must be needed or done`);
      return [locale, data];
    }),
);

// Starlight's `locales` entries for the translated languages.
export const starlightLocales = Object.fromEntries(
  Object.entries(LOCALES).map(([locale, { label, lang, dir }]) => [locale, { label, lang, dir }]),
);

// Starlight's `translations` of one sidebar label: { [lang]: label } for each locale that has it.
export const sidebarTranslations = (label) =>
  Object.fromEntries(
    Object.values(LOCALES)
      .filter(({ sidebar }) => sidebar[label])
      .map(({ lang, sidebar }) => [lang, sidebar[label]]),
  );
