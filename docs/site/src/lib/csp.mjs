// A strict Content-Security-Policy for every page, as a <meta> tag (GitHub Pages sets no headers).
// After the build, each HTML file gets a policy that allows exactly the inline scripts that file
// contains (by SHA-256) and scripts from the site itself; nothing from other origins. Starlight
// sets a few style attributes (icon sizes), so styles allow 'unsafe-inline'; style attributes
// cannot run code. Pagefind's search index is WebAssembly, hence 'wasm-unsafe-eval'.
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const EXECUTABLE = /^(|module|text\/javascript|application\/javascript)$/i;

export function inlineScripts(html) {
  const found = [];
  for (const m of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)) {
    const attrs = m[1];
    if (/\bsrc\s*=/.test(attrs)) continue;
    const type = /\btype\s*=\s*["']?([^"'\s>]*)/i.exec(attrs)?.[1] ?? '';
    if (!EXECUTABLE.test(type)) continue;
    found.push(m[2]);
  }
  return found;
}

export function policy(html) {
  const hashes = [...new Set(inlineScripts(html).map((s) => `'sha256-${createHash('sha256').update(s).digest('base64')}'`))];
  return [
    "default-src 'self'",
    `script-src 'self' 'wasm-unsafe-eval' ${hashes.join(' ')}`.trim(),
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data:",
    "font-src 'self' data:",
    "connect-src 'self'",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'none'",
  ].join('; ');
}

function* htmlFiles(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) yield* htmlFiles(p);
    else if (e.name.endsWith('.html')) yield p;
  }
}

export function cspIntegration() {
  return {
    name: 'ferris-idea-csp',
    hooks: {
      'astro:build:done': ({ dir, logger }) => {
        let n = 0;
        for (const file of htmlFiles(fileURLToPath(dir))) {
          const html = readFileSync(file, 'utf8').replace(/<meta http-equiv="content-security-policy"[^>]*>/gi, '');
          const meta = `<meta http-equiv="Content-Security-Policy" content="${policy(html)}">`;
          writeFileSync(file, html.replace(/<head>/i, `<head>${meta}`));
          n++;
        }
        logger.info(`Content-Security-Policy written into ${n} pages`);
      },
    },
  };
}
