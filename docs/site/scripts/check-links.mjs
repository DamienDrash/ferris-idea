// Checks the built site (dist/): every internal link and image resolves to a file, every #anchor
// exists on its page, every page carries the Content-Security-Policy, and no page loads a script,
// style sheet, font or frame from another origin. External links are not fetched (the check
// stays offline and repeatable).
//
//   node scripts/check-links.mjs dist [base]      base defaults to SITE_BASE or /ferris-idea
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, posix } from 'node:path';

const dist = process.argv[2] ?? 'dist';
const base = (process.argv[3] ?? process.env.SITE_BASE ?? '/ferris-idea').replace(/\/$/, '');

function* walk(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else yield p;
  }
}

const pages = new Map(); // site path -> html
for (const file of walk(dist)) {
  if (!file.endsWith('.html')) continue;
  const rel = '/' + file.slice(dist.length).replace(/^\/+/, '').split('\\').join('/');
  pages.set(rel, readFileSync(file, 'utf8'));
}
const ids = new Map();
const idsOf = (path) => {
  if (!ids.has(path)) {
    const html = pages.get(path) ?? '';
    ids.set(path, new Set([...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])));
  }
  return ids.get(path);
};

// A site path ("/ferris-idea/guides/x/") -> the file in dist that serves it, or null.
function target(pathname) {
  if (base && !pathname.startsWith(base + '/') && pathname !== base) return null;
  let p = decodeURIComponent(pathname.slice(base.length)) || '/';
  const candidates = p.endsWith('/') ? [p + 'index.html'] : [p, p + '/index.html', p + '.html'];
  for (const c of candidates) {
    const f = join(dist, c);
    if (existsSync(f) && statSync(f).isFile()) return c;
  }
  return null;
}

const problems = [];
let links = 0;
for (const [page, html] of pages) {
  if (!/<meta http-equiv="Content-Security-Policy"/.test(html)) problems.push(`${page}: no Content-Security-Policy`);
  for (const m of html.matchAll(/<(script|iframe|embed|object)\b[^>]*\bsrc="(https?:)?\/\//gi)) problems.push(`${page}: <${m[1]}> from another origin`);
  for (const m of html.matchAll(/<link\b[^>]*>/gi)) {
    if (/rel="(stylesheet|preload|modulepreload|preconnect|dns-prefetch)"/.test(m[0]) && /href="(https?:)?\/\//.test(m[0])) problems.push(`${page}: ${m[0]} loads from another origin`);
  }
  const dir = posix.dirname(page.endsWith('index.html') ? page.slice(0, -'index.html'.length) + 'x' : page);
  for (const m of html.matchAll(/\s(?:href|src)="([^"]+)"/g)) {
    const raw = m[1].replaceAll('&amp;', '&');
    if (/^(https?:|mailto:|data:|javascript:|tel:)/i.test(raw) || raw.startsWith('//')) continue;
    links++;
    const [pathAndQuery, anchor] = raw.split('#');
    const path = pathAndQuery.split('?')[0];
    let file;
    if (!path) file = page;
    else {
      const abs = path.startsWith('/') ? path : posix.normalize(posix.join(base + dir.replace(/^\//, '/'), path));
      file = target(abs);
      if (!file) {
        problems.push(`${page}: broken link ${raw}`);
        continue;
      }
    }
    if (anchor && file.endsWith('.html') && !idsOf(file).has(decodeURIComponent(anchor))) problems.push(`${page}: no #${anchor} on ${file}`);
  }
}
if (problems.length) {
  console.error(problems.slice(0, 200).join('\n'));
  console.error(`check-links: ${problems.length} problem(s) in ${pages.size} pages`);
  process.exit(1);
}
console.log(`check-links: ${pages.size} pages, ${links} internal links and images, all resolve; every page has its CSP`);
