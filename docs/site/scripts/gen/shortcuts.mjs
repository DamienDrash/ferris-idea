// Keyboard shortcuts of the bundled keymaps, for the shortcut finder.
//
// macOS: the "Ferris IDEA shortcuts" column of docs/research/KEYMAP_COVERAGE.md, which
// scripts/keymap-coverage.py derives from the bundled keymap files and macos-deviations.json and
// checks for currency; plus the deviations of actions that table does not list.
// Linux and Windows: crates/ui/keymaps/$default.xml for the same actions, plus the shortcuts
// `Keymap::bundled_default` in crates/ui/src/keymap.rs adds (`add_if_free`, `add_shared`).
// The inline-suggestion keys that function adds are not read; the page says so.
// Names: the menu labels of crates/ui/src/menus.rs; an action without a menu entry shows its id.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO, writeJson, fail } from './paths.mjs';

const KEYMAPS = join(REPO, 'crates', 'ui', 'keymaps');

function parseXmlKeymap(text) {
  const actions = new Map();
  const actionRe = /<action id="([^"]+)"\s*(\/>|>([\s\S]*?)<\/action>)/g;
  for (const m of text.matchAll(actionRe)) {
    const body = m[3] ?? '';
    const keys = [];
    for (const k of body.matchAll(/<keyboard-shortcut first-keystroke="([^"]+)"(?:\s+second-keystroke="([^"]+)")?/g)) {
      keys.push(k[2] ? `${k[1]}, ${k[2]}` : k[1]);
    }
    for (const g of body.matchAll(/<keyboard-gesture-shortcut keystroke="([^"]+)" modifier="dblClick"/g)) {
      // "shift SHIFT" with dblClick: the key pressed twice.
      const key = g[1].split(' ').pop();
      keys.push(`${key}, ${key}`);
    }
    actions.set(decode(m[1]), keys);
  }
  return actions;
}

const decode = (s) => s.replaceAll('&amp;', '&').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&quot;', '"');

// The shortcuts `bundled_default` adds on Linux and Windows.
function defaultAdditions() {
  const text = readFileSync(join(REPO, 'crates', 'ui', 'src', 'keymap.rs'), 'utf8');
  const start = text.indexOf('pub fn bundled_default()');
  const end = text.indexOf('pub fn upstream_macos()', start);
  if (start < 0 || end < 0) fail('crates/ui/src/keymap.rs: bundled_default not found');
  const added = [];
  for (const m of text.slice(start, end).matchAll(/add_(?:if_free|shared)\(\s*"([^"]+)",\s*"([^"]+)"\s*\)/g)) added.push([m[1], m[2]]);
  return added;
}

// "gesture: dblClick shift SHIFT" (the coverage table's form of a double press) -> "SHIFT, SHIFT"
const normalize = (k) => k.replace(/^gesture: dblClick (?:\S+ )?(\S+)$/, '$1, $1');

function parseCoverage(text) {
  const start = text.indexOf('## Every action the reference');
  if (start < 0) fail('KEYMAP_COVERAGE.md: the table "Every action …" is missing');
  const rows = new Map();
  for (const line of text.slice(start).split('\n')) {
    const cells = line.split('|').map((c) => c.trim());
    if (cells.length < 8 || !cells[1].startsWith('`')) continue;
    const [, action, area, , ferrisAction, ferrisKeys, result] = cells;
    rows.set(action.replaceAll('`', ''), {
      area,
      present: result !== 'action missing',
      mapped: ferrisAction !== 'same id' && ferrisAction !== '—' ? ferrisAction.replaceAll('`', '') : null,
      keys: ferrisKeys === '—' ? [] : ferrisKeys.split('<br>').map((k) => normalize(k.replaceAll('`', '').trim())).filter(Boolean),
    });
  }
  return rows;
}

function menuLabels() {
  const text = readFileSync(join(REPO, 'crates', 'ui', 'src', 'menus.rs'), 'utf8');
  const unescape = (s) => s.replace(/\\(.)/g, '$1').replace(/…$/, '');
  const labels = new Map();
  // The menu bar: names along the nesting give the path ("Code › Folding › Expand All").
  const start = text.indexOf('pub const MENUS');
  const end = text.indexOf('\n];', start);
  if (start >= 0 && end > start) {
    const stack = [];
    let pending = null;
    const token = /Sub\(\s*"((?:[^"\\]|\\.)*)"|A\("((?:[^"\\]|\\.)*)",\s*"([^"]+)"\)|&\[|\]|^\s*"([^"]+)",\s*$/gm;
    for (const m of text.slice(start, end).matchAll(token)) {
      if (m[1] !== undefined) pending = unescape(m[1]);
      else if (m[4] !== undefined) pending = unescape(m[4]);
      else if (m[2] !== undefined) {
        if (!labels.has(m[3])) labels.set(m[3], [...stack.filter(Boolean), unescape(m[2])].join(' › '));
      } else if (m[0] === '&[') { stack.push(pending); pending = null; }
      else if (m[0] === ']') stack.pop();
    }
  }
  // Other menus (tool window list, settings button): the label alone.
  for (const m of text.matchAll(/A\("((?:[^"\\]|\\.)*)",\s*"([^"]+)"\)/g)) {
    if (!labels.has(m[2])) labels.set(m[2], unescape(m[1]));
  }
  return labels;
}

// "EditorSelectWord" -> "Editor select word"; "$Copy" -> "Copy"
function humanize(id) {
  const words = id.replace(/^\$/, '').split(/[._]/).pop()
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2').replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2').toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export function genShortcuts() {
  const coverage = parseCoverage(readFileSync(join(REPO, 'docs', 'research', 'KEYMAP_COVERAGE.md'), 'utf8'));
  const linux = parseXmlKeymap(readFileSync(join(KEYMAPS, '$default.xml'), 'utf8'));
  const deviations = JSON.parse(readFileSync(join(KEYMAPS, 'macos-deviations.json'), 'utf8'));
  const labels = menuLabels();

  const entries = new Map();
  for (const [id, row] of coverage) {
    if (!row.present) continue;
    entries.set(id, { id, area: row.area, mac: row.keys, linux: linux.get(id) ?? [] });
  }
  for (const d of deviations) {
    if (d.change !== 'add') continue;
    const e = entries.get(d.action) ?? { id: d.action, area: 'other', mac: [], linux: linux.get(d.action) ?? [] };
    if (!e.mac.includes(d.shortcut)) e.mac.push(d.shortcut);
    entries.set(d.action, e);
  }
  for (const [id, key] of defaultAdditions()) {
    const e = entries.get(id) ?? { id, area: 'other', mac: [], linux: [] };
    if (!e.linux.includes(key)) e.linux.push(key);
    entries.set(id, e);
  }
  // Keyboard only: mouse shortcuts (button1 …) are left out.
  const keyboard = (keys) => keys.filter((k) => !/button\d|wheel/i.test(k));
  const list = [...entries.values()]
    .map((e) => ({ ...e, mac: keyboard(e.mac), linux: keyboard(e.linux) }))
    .filter((e) => e.mac.length || e.linux.length)
    .map((e) => ({ ...e, name: labels.get(e.id) ?? humanize(e.id), menu: labels.has(e.id) }))
    .sort((a, b) => a.name.localeCompare(b.name));
  if (list.length < 100) fail(`only ${list.length} shortcuts found; did KEYMAP_COVERAGE.md change its format?`);
  writeJson('shortcuts.json', { source: 'crates/ui/keymaps, docs/research/KEYMAP_COVERAGE.md, crates/ui/src/menus.rs', count: list.length, shortcuts: list });
  return `${list.length} actions with shortcuts`;
}
