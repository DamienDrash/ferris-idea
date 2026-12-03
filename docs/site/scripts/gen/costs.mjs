// Checks src/data/costs.json against docs/COMPARISON.md: every quote must still be there, and the
// three-year sums the calculator computes must equal the comparison's table. Then copies it.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO, SITE, writeJson, fail } from './paths.mjs';
import { total, money } from '../../src/lib/costs.mjs';

export function genCosts() {
  const data = JSON.parse(readFileSync(join(SITE, 'src', 'data', 'costs.json'), 'utf8'));
  const comparison = readFileSync(join(REPO, data.source), 'utf8');
  const problems = [];
  for (const p of data.products) {
    for (const q of p.quotes) if (!comparison.includes(q)) problems.push(`${p.id}: "${q}" is not in ${data.source}`);
  }
  for (const c of data.threeYearChecks) {
    const p = data.products.find((x) => x.id === c.product);
    const got = money(total(p, { who: c.who, seats: c.seats, years: 3, from2027: c.from2027, ai: c.ai }), p.currency);
    if (got !== c.expect) problems.push(`${c.product} ${c.who} ×${c.seats}${c.ai ? ' with AI' : ''}${c.from2027 ? ' (2027)' : ''}: computed ${got}, the comparison says ${c.expect}`);
    if (!comparison.includes(c.expect)) problems.push(`${c.expect} is not in ${data.source}`);
  }
  if (problems.length) fail('costs.json differs from the comparison:\n  ' + problems.join('\n  '));
  writeJson('costs.json', data);
  return `${data.products.length} products, ${data.threeYearChecks.length} sums checked`;
}
