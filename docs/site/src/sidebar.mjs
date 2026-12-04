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

const DOCS = fileURLToPath(new URL('./content/docs/', import.meta.url));
const dev = process.argv.includes('dev');

function published(directory) {
  const dir = join(DOCS, directory);
  if (!existsSync(dir)) return false;
  return readdirSync(dir, { recursive: true })
    .filter((f) => /\.mdx?$/.test(f))
    .some((f) => !/^---[\s\S]*?^draft:\s*true\s*$[\s\S]*?^---/m.test(readFileSync(join(dir, f), 'utf8')));
}

// Labels in the other languages of the site (astro.config.mjs, `locales`), by English label.
const ZH = {
  'Work in a project': '在项目中工作',
  Languages: '编程语言',
  Databases: '数据库',
  'Run, test and debug': '运行、测试和调试',
  Profiling: '性能分析',
  'Version control': '版本控制',
  'HTTP client': 'HTTP 客户端',
  Terminal: '终端',
  'Remote, containers and WSL': '远程、容器和 WSL',
  'Team and pairing': '团队和配对',
  'AI chat and agents': 'AI 聊天和智能体',
  'Project management': '项目管理',
  Plugins: '插件',
  'Settings and keymaps': '设置和键位映射',
  'Get started': '快速开始',
  Guides: '指南',
  Reference: '参考',
  Explanation: '原理说明',
  'Questions and answers': '常见问题',
  Changelog: '更新日志',
};
const translations = (label) => (ZH[label] ? { 'zh-CN': ZH[label] } : {});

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
  { label: 'Changelog', translations: translations('Changelog'), link: '/changelog/' },
];
