// docs/design/tokens.json -> CSS custom properties. The brand tokens stay the one source of the
// site's colours and fonts (DESIGN_SYSTEM.md); theme.css maps them onto Starlight's variables.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO, OUT } from './paths.mjs';

export function genTokens() {
  const t = JSON.parse(readFileSync(join(REPO, 'docs', 'design', 'tokens.json'), 'utf8'));
  const lines = ['/* Generated from docs/design/tokens.json by scripts/gen.mjs; do not edit. */', ':root {'];
  for (const [scheme, colours] of Object.entries(t.color)) {
    for (const [name, value] of Object.entries(colours)) lines.push(`  --fi-${scheme}-${name}: ${value};`);
  }
  lines.push(`  --fi-font-sans: "Inter Variable", ${t.font.sans};`);
  lines.push(`  --fi-font-mono: ${t.font.mono};`);
  lines.push(`  --fi-space: ${t.space.unit};`);
  lines.push('}');
  writeFileSync(join(OUT, 'tokens.css'), lines.join('\n') + '\n');
  return `${Object.values(t.color).reduce((n, c) => n + Object.keys(c).length, 0)} colours`;
}
