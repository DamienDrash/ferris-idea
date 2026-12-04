// Checks every tour manifest (src/content/tours/<id>/tour.json): each step has a frame that
// exists, alt text, a caption, and the tour names the build it was recorded with
// (DESIGN_SYSTEM.md §5: real application states, with the commit or version).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { SITE, fail } from './paths.mjs';

export function checkTours() {
  const root = join(SITE, 'src', 'content', 'tours');
  const ids = existsSync(root) ? readdirSync(root).filter((d) => existsSync(join(root, d, 'tour.json'))) : [];
  const problems = [];
  let steps = 0;
  for (const id of ids) {
    const tour = JSON.parse(readFileSync(join(root, id, 'tour.json'), 'utf8'));
    for (const key of ['title', 'build', 'recorded', 'how', 'width', 'height']) if (!tour[key]) problems.push(`${id}: "${key}" missing`);
    if (!Array.isArray(tour.steps) || tour.steps.length < 2) problems.push(`${id}: a tour has two steps or more`);
    for (const [i, s] of (tour.steps ?? []).entries()) {
      steps++;
      if (!s.frame || !existsSync(join(root, id, s.frame))) problems.push(`${id} step ${i + 1}: frame ${s.frame} missing`);
      if (!s.alt || s.alt.length < 20) problems.push(`${id} step ${i + 1}: alt text missing or too short`);
      if (!s.caption) problems.push(`${id} step ${i + 1}: caption missing`);
    }
  }
  if (problems.length) fail('tours:\n  ' + problems.join('\n  '));
  return `${ids.length} tours, ${steps} steps`;
}
