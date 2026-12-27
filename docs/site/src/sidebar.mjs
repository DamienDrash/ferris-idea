// The information architecture: groups by what a visitor wants to do. A page's address is its file
// and never changes; its place in the menu is the list below, so one group may take pages from
// several folders. docs/site/CONTRIBUTING-CONTENT.md says how to write the pages.
//
// - A page named here that does not exist yet, or has `draft: true`, is left out of the published
//   menu, and a group without a published page with it. `astro dev` shows drafts.
// - A published page that is not named here goes to the end of the group of its folder (`folders`),
//   by its `sidebar.order`; a page no group takes stops the build.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { LOCALES, sidebarTranslations } from './lib/locales.mjs';

const DOCS = fileURLToPath(new URL('./content/docs/', import.meta.url));
const dev = process.argv.includes('dev');

const GROUPS = [
  {
    label: 'Start here',
    folders: ['start'],
    open: true,
    pages: [
      'start/try-it',
      'start/install',
      'start/first-ten-minutes',
      'start/first-project',
      'start/window-tour',
      'start/connect-an-agent',
      'start/update-and-uninstall',
      'start/windows-preview',
      'start/status-and-limits',
    ],
  },
  {
    label: 'AI and agents',
    folders: ['guides/ai'],
    pages: [
      'guides/ai/mcp-server',
      'guides/ai/rights',
      'guides/ai/agents',
      'guides/ai/review-changes',
      'guides/ai/memory-and-history',
      'guides/ai/ai-chat',
      'guides/ai/inline-completion',
      'guides/ai/schedules-and-budgets',
      'guides/ai/vault',
      'guides/databases/agents',
    ],
  },
  {
    label: 'Code',
    folders: ['guides/project'],
    pages: [
      'guides/project/navigate-and-search',
      'guides/project/find-and-replace',
      'guides/project/files-and-structure',
      'guides/project/edit-code',
      'guides/project/code-completion',
      'guides/project/inspections',
      'guides/project/edit-and-refactor',
      'guides/settings/code-style',
      'guides/project/bookmarks-and-todo',
      'guides/project/local-history',
    ],
  },
  {
    label: 'Languages',
    folders: ['guides/languages'],
    pages: [
      'guides/languages/overview',
      'guides/languages/python',
      'guides/languages/java-kotlin',
      'guides/languages/javascript-typescript',
      'guides/languages/rust',
      'guides/languages/go',
      'guides/languages/more-languages',
    ],
  },
  {
    label: 'Databases',
    folders: ['guides/databases'],
    pages: [
      'guides/databases/sql-client',
      'guides/databases/connect',
      'guides/databases/query-and-edit',
      'guides/databases/write-sql',
      'guides/databases/export',
      'guides/databases/schema',
      'guides/databases/compare-and-plan',
      'guides/databases/er-diagram',
      'guides/databases/systems',
    ],
  },
  {
    label: 'Run, debug and profile',
    folders: ['guides/run-debug', 'guides/profiling'],
    pages: [
      'guides/run-debug/run-configurations',
      'guides/run-debug/tests',
      'guides/run-debug/debug',
      'guides/run-debug/attach-and-hot-swap',
      'guides/profiling/profile',
    ],
  },
  {
    label: 'Git',
    folders: ['guides/vcs'],
    pages: [
      'guides/vcs/git',
      'guides/vcs/branches',
      'guides/vcs/merge-and-rebase',
      'guides/vcs/history',
      'guides/vcs/line-authors',
      'guides/vcs/undo-git-actions',
      'guides/vcs/remotes',
    ],
  },
  {
    label: 'HTTP client and terminal',
    folders: ['guides/http', 'guides/terminal'],
    pages: [
      'guides/http/http-client',
      'guides/http/environments',
      'guides/http/scripts',
      'guides/http/endpoints',
      'guides/terminal/terminal',
    ],
  },
  {
    label: 'Tickets and planning',
    folders: ['guides/planning'],
    pages: ['guides/planning/tickets', 'guides/planning/boards', 'guides/planning/tracker-sync', 'guides/planning/cockpit'],
  },
  {
    label: 'Remote and containers',
    folders: ['guides/remote'],
    pages: [
      'guides/remote/ssh',
      'guides/remote/debug-and-ports',
      'guides/remote/containers',
      'guides/remote/dev-containers',
      'guides/remote/windows-and-wsl',
      'guides/remote/pair-a-host',
      'guides/remote/paired-devices',
      'guides/remote/phone-and-tablet',
      'guides/remote/security',
    ],
  },
  {
    label: 'Self-hosting',
    folders: ['guides/self-hosting'],
    pages: [
      'guides/self-hosting/install-the-server',
      'guides/self-hosting/people-and-sign-in',
      'guides/self-hosting/workspaces',
      'guides/self-hosting/back-up-and-upgrade',
    ],
  },
  {
    label: 'Work together',
    folders: ['guides/team'],
    pages: ['guides/team/share-a-project', 'guides/team/join-a-project', 'guides/team/work-together'],
  },
  {
    label: 'Customize',
    folders: ['guides/settings', 'guides/plugins'],
    pages: [
      'guides/settings/settings',
      'guides/settings/keymaps',
      'guides/settings/themes-and-fonts',
      'guides/settings/import-from-other-ides',
      'guides/plugins/plugins',
      'guides/plugins/write-a-plugin',
    ],
  },
  {
    label: 'Reference',
    folders: ['reference'],
    pages: [
      'reference/mcp-tools',
      'reference/cli',
      'reference/commands-and-sdk',
      'reference/keyboard-shortcuts',
      'reference/file-formats',
    ],
  },
  {
    label: 'About',
    folders: ['explanation', ''],
    pages: [
      'whats-new',
      'changelog',
      'explanation/comparison',
      'explanation/other-ides',
      'explanation/parity',
      'explanation/architecture',
      'explanation/agent-calls',
      'explanation/remote-model',
      'explanation/security-and-privacy',
      'explanation/privacy',
      'faq',
      'translate',
    ],
  },
];

// Pages whose name in the menu is translated although the page itself may be shown in English.
const NAMED = { 'whats-new': "What's new", changelog: 'Changelog', translate: 'Translate Ferris IDEA' };

// Every English page: its address -> is it shown, and its `sidebar.order`.
function readPages() {
  const pages = new Map();
  for (const entry of readdirSync(DOCS, { recursive: true })) {
    const file = entry.split(sep).join('/');
    if (!/\.mdx?$/.test(file) || file.split('/')[0] in LOCALES) continue;
    const front = /^---\r?\n([\s\S]*?)\r?\n---/.exec(readFileSync(join(DOCS, file), 'utf8'))?.[1] ?? '';
    const page = file.replace(/\.mdx?$/, '').replace(/(^|\/)index$/, '');
    pages.set(page, { shown: dev || !/^draft:\s*true\s*$/m.test(front), order: Number(/^\s+order:\s*(\d+)/m.exec(front)?.[1] ?? 99) });
  }
  return pages;
}

const pages = readPages();
export const isPublished = (page) => pages.get(page)?.shown === true;

function assemble() {
  // The home page has the logo, 404 is for addresses that do not exist, and the versions of the changelog are listed on its first page.
  // The overview of self-hosting stays at its address, and leaves the menu once the group has its pages.
  const placed = new Set(['', '404', ...(isPublished('guides/self-hosting/install-the-server') ? ['guides/remote/self-host'] : []), ...[...pages.keys()].filter((p) => p.startsWith('changelog/')), ...GROUPS.flatMap((g) => g.pages)]);
  const rest = [...pages].filter(([page, { shown }]) => shown && !placed.has(page));
  const groups = GROUPS.map((group) => {
    const own = rest
      .filter(([page]) => group.folders.includes(page.split('/').slice(0, -1).join('/')))
      .sort(([a, x], [b, y]) => x.order - y.order || a.localeCompare(b))
      .map(([page]) => page);
    for (const page of own) placed.add(page);
    return { ...group, pages: [...group.pages.filter(isPublished), ...own] };
  });
  const lost = rest.filter(([page]) => !placed.has(page)).map(([page]) => page);
  if (lost.length) throw new Error(`src/sidebar.mjs: no group takes ${lost.join(', ')}`);
  return groups.filter((group) => group.pages.length);
}

// [{ label, pages, open }]: the published groups, also the sections of llms.txt.
export const MENU = assemble();

export const sidebar = MENU.map(({ label, pages: own, open }) => ({
  label,
  translations: sidebarTranslations(label),
  collapsed: !open,
  items: own.map((slug) => (NAMED[slug] ? { slug, label: NAMED[slug], translations: sidebarTranslations(NAMED[slug]) } : { slug })),
}));
