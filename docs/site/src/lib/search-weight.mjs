// How much a page's words count in the site's search (Pagefind: text counts 1, a page's title 7,
// at most 10). A page that is not named here keeps the normal weight.
const WEIGHTS = [
  // The 500 generated tool pages and the release notes name every topic of the guides, so at full
  // weight they stand above the page that explains it. They stay findable: a search for a tool's
  // own name (`run_sql`) or a version still leads to them, because no guide is named that.
  [/^reference\/mcp-tools\/./, { title: 1, text: 0.05 }],
  [/^changelog\/./, { title: 1, text: 0.02 }],
  // Pages for a word that others use too: "windows" counts as "window", "install" is said of servers,
  // "permission" of databases. The page a visitor means counts more, the other one less.
  [/^start\/windows-preview$/, { title: 10, heading: 7, text: 2.5 }],
  [/^start\/install$/, { title: 7, heading: 7, text: 3 }],
  [/^guides\/self-hosting\/install-the-server$/, { title: 10, heading: 7, text: 2 }],
  [/^guides\/remote\/windows-and-wsl$/, { title: 5, heading: 4, text: 0.6 }],
  [/^guides\/databases\/agents$/, { title: 4, heading: 4, text: 0.7 }],
  [/^guides\/ai\/rights$/, { title: 10, heading: 7, text: 3 }],
];
export const searchWeight = (path) => WEIGHTS.find(([pattern]) => pattern.test(path))?.[1];

// The address of a page below the base and the language: "/ferris-idea/de/changelog/1-16/" -> "changelog/1-16".
export const pagePath = (url, base, locale) =>
  url.pathname
    .slice(base.replace(/\/?$/, '/').length)
    .replace(new RegExp(`^${locale ?? '(?!)'}/`), '')
    .replace(/\/$/, '');
