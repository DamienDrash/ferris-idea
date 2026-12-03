// Content links are written from the site root ("/guides/databases/"); this Markdown plugin
// prefixes the configured base path, so the same pages work under /ferris-idea/ on GitHub Pages
// and under "/" on a custom domain. Links that already carry the base, and every other kind of
// link, stay as they are.
export function baseLinks(base = '/') {
  const prefix = base.replace(/\/$/, '');
  const fix = (value) =>
    typeof value === 'string' && prefix && value.startsWith('/') && !value.startsWith('//') && !value.startsWith(prefix + '/')
      ? prefix + value
      : null;
  return {
    name: 'ferris-idea-base-links',
    element: [
      {
        filter: ['a', 'img', 'source'],
        visit(node, ctx) {
          for (const key of ['href', 'src']) {
            const fixed = fix(node.properties?.[key]);
            if (fixed) ctx.setProperty(node, key, fixed);
          }
        },
      },
    ],
  };
}

// For components: the same rule as a function.
export function withBase(path) {
  const prefix = import.meta.env.BASE_URL.replace(/\/$/, '');
  if (!path.startsWith('/') || path.startsWith('//')) return path;
  return path.startsWith(prefix + '/') ? path : prefix + path;
}
