// The references that come from the program itself: the MCP tools (their names from `tools/list` of
// `ferris-idea mcp`, their full texts and schemas from `find_tools` with `describe`, because the
// list cuts long ones), their capability records (`ferris-idea capabilities --json`) and the command
// line (`ferris-idea --help`). The program is FERRIS_IDEA_BIN, or the latest public release (or
// FERRIS_IDEA_RELEASE), downloaded once into .cache/ and checked against the release's SHA256SUMS.
import { spawn, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, cpSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { OUT, SITE, writeJson, fail } from './paths.mjs';

const REPO_SLUG = 'DamienDrash/ferris-idea';
const FILES = ['mcp-tools.json', 'cli.json', 'program.json'];

export async function genProgram({ offline }) {
  if (offline) {
    const have = FILES.every((f) => existsSync(join(OUT, f)));
    if (!have) {
      writeJson('program.json', { version: null, note: 'offline build: the references were not generated' });
      writeJson('mcp-tools.json', { count: 0, tools: [] });
      writeJson('cli.json', { forms: [] });
    }
    return have ? 'offline, kept the earlier output' : 'offline, empty references (never publish this build)';
  }
  const { bin, source } = process.env.FERRIS_IDEA_BIN
    ? { bin: process.env.FERRIS_IDEA_BIN, source: 'FERRIS_IDEA_BIN' }
    : await releaseBinary(process.env.FERRIS_IDEA_RELEASE);
  const version = run(bin, ['--version']).trim();
  const cli = cliReference(bin);
  const tools = await mcpTools(bin);
  const caps = JSON.parse(run(bin, ['capabilities', '--json'])).capabilities;
  const byTool = new Map(caps.map((c) => [c.tool, c]));
  const merged = tools.map((t) => {
    const c = byTool.get(t.name) ?? {};
    return {
      name: t.name,
      id: c.id ?? null,
      domain: c.id ? c.id.split('.')[0] : 'other',
      access: c.access ?? (t.annotations?.readOnlyHint ? 'read' : 'change'),
      changes: c.changes ?? [],
      reaches: c.reaches ?? [],
      rights: c.rights ?? [],
      dryRun: c.dry_run ?? null,
      description: t.description,
      inputSchema: t.inputSchema,
    };
  });
  merged.sort((a, b) => a.name.localeCompare(b.name));
  if (merged.length < 100) fail(`only ${merged.length} tools listed by ${bin}`);
  writeJson('program.json', { version, source });
  writeJson('mcp-tools.json', { version, count: merged.length, tools: merged });
  writeJson('cli.json', { version, ...cli });
  return `${version}: ${merged.length} tools, ${cli.forms.length} command forms (${source})`;
}

function run(bin, args, env = {}) {
  return execFileSync(bin, args, { encoding: 'utf8', maxBuffer: 64 << 20, env: { ...process.env, ...env } });
}

function cliReference(bin) {
  const help = run(bin, ['--help']);
  const forms = help.split('\n').map((l) => l.replace(/^(usage:)?\s+/, '').trim()).filter((l) => l.startsWith('ferris-idea'));
  const commands = [...new Set(forms.map((f) => f.split(/\s+/)[1]).filter((c) => /^[a-z]/.test(c)))];
  const details = {};
  for (const c of commands) {
    try {
      details[c] = run(bin, [c, '--help']).trim();
    } catch (e) {
      details[c] = String(e.stdout ?? '').trim();
    }
  }
  return { forms, commands, details };
}

// --- the tools' texts ----------------------------------------------------------------------------

// What a text cut by `tools/list` points with; in backticks it is only quoted.
const CUT = /(?<!`)\(More: find_tools\b/;

// References to the specifications in brackets say nothing to a reader of the site.
const SPEC = '`?SPEC-\\d{4}`?(?: v\\d+)?(?:\\s+behaviours? \\d+(?:(?:, | and )\\d+)*)?';
const SPEC_REFERENCES = [
  [new RegExp(` ?\\(${SPEC}\\)`, 'g'), ''],
  [new RegExp(`\\(${SPEC}(?:, |; )`, 'g'), '('],
  [new RegExp(`(?:, |; )${SPEC}\\)`, 'g'), ')'],
];
const readable = (text) => SPEC_REFERENCES.reduce((t, [pattern, by]) => t.replace(pattern, by), text.replaceAll('\n', ' '));

// A schema without what repeats its type or its `required` list: a `minimum` of 0 on an integer, a
// `default` of null, the null type of an optional property.
function readableSchema(node) {
  if (Array.isArray(node)) return node.map(readableSchema);
  if (!node || typeof node !== 'object') return node;
  const out = {};
  for (const [key, value] of Object.entries(node)) {
    if (key === 'minimum' && value === 0 && [node.type].flat().includes('integer')) continue;
    if (key === 'default' && value === null) continue;
    if (key === 'properties') {
      out[key] = Object.fromEntries(Object.entries(value).map(([name, p]) => {
        const property = readableSchema(p);
        if (Array.isArray(property?.type) && !node.required?.includes(name)) {
          const types = property.type.filter((t) => t !== 'null');
          if (types.length) property.type = types.length === 1 ? types[0] : types;
        }
        return [name, property];
      }));
    } else if (key === '$defs' || key === 'definitions') {
      out[key] = Object.fromEntries(Object.entries(value).map(([name, d]) => [name, readableSchema(d)]));
    } else {
      // Values, not schemas: kept as they are.
      out[key] = ['default', 'const', 'enum', 'examples'].includes(key) ? value : readableSchema(value);
    }
  }
  return out;
}

// No page may show a cut text: every string of the tool is checked.
function checkWhole(tool) {
  const visit = (value, where) => {
    if (typeof value === 'string' && CUT.test(value)) throw new Error(`${where} is cut: "${value.slice(0, 120)}"`);
    if (value && typeof value === 'object') for (const [k, v] of Object.entries(value)) visit(v, `${where}.${k}`);
  };
  visit(tool, tool.name);
  return tool;
}

// Every tool over stdio, as an MCP client sees it, on an empty folder with a throwaway settings
// folder, all tool groups offered: the list for the names, `find_tools` for each tool in full.
async function mcpTools(bin) {
  const scratch = mkdtempSync(join(tmpdir(), 'ferris-idea-docs-'));
  const workspace = join(scratch, 'workspace');
  mkdirSync(workspace);
  const child = spawn(bin, ['mcp', workspace, '--tools', 'all'], {
    env: { ...process.env, FERRIS_IDEA_CONFIG_DIR: join(scratch, 'config') },
    stdio: ['pipe', 'pipe', 'pipe'],
  });
  let buffer = '';
  const waiting = new Map();
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    buffer += chunk;
    let nl;
    while ((nl = buffer.indexOf('\n')) >= 0) {
      const line = buffer.slice(0, nl);
      buffer = buffer.slice(nl + 1);
      if (!line.trim()) continue;
      const msg = JSON.parse(line);
      waiting.get(msg.id)?.(msg);
    }
  });
  let id = 0;
  const call = (method, params) =>
    new Promise((resolve, reject) => {
      const n = ++id;
      const timer = setTimeout(() => reject(new Error(`${method}: no answer in 60 s`)), 60000);
      waiting.set(n, (msg) => {
        clearTimeout(timer);
        msg.error ? reject(new Error(`${method}: ${msg.error.message}`)) : resolve(msg.result);
      });
      child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: n, method, params }) + '\n');
    });
  try {
    await call('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'ferris-idea-docs', version: '1' } });
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n');
    const tools = [];
    let cursor;
    do {
      const page = await call('tools/list', cursor ? { cursor } : {});
      tools.push(...page.tools);
      cursor = page.nextCursor;
    } while (cursor);
    const whole = [];
    for (const { name, annotations } of tools) {
      const answer = await call('tools/call', { name: 'find_tools', arguments: { describe: name } });
      const text = answer.content?.find((c) => c.type === 'text')?.text;
      if (answer.isError || !text) throw new Error(`find_tools does not describe ${name}: ${text ?? 'no text'}`);
      const full = JSON.parse(text);
      if (full.name !== name || !full.description || !full.input_schema) throw new Error(`find_tools describes ${name} without its text or schema`);
      whole.push(checkWhole({ name, annotations, description: readable(full.description), inputSchema: readableSchema(full.input_schema) }));
    }
    return whole;
  } finally {
    child.stdin.end();
    child.kill();
    rmSync(scratch, { recursive: true, force: true });
  }
}

// --- the released program ----------------------------------------------------------------------

async function github(path) {
  const headers = { accept: 'application/vnd.github+json', 'user-agent': 'ferris-idea-docs-build' };
  if (process.env.GITHUB_TOKEN) headers.authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  const r = await fetch(`https://api.github.com/repos/${REPO_SLUG}/${path}`, { headers });
  if (!r.ok) fail(`GitHub API ${path}: ${r.status}`);
  return r.json();
}

async function download(url, file) {
  const r = await fetch(url, { headers: { 'user-agent': 'ferris-idea-docs-build' }, redirect: 'follow' });
  if (!r.ok) fail(`download ${url}: ${r.status}`);
  writeFileSync(file, Buffer.from(await r.arrayBuffer()));
}

// The release's download for a computer, or the reason why there is none. The DMG for Intel Macs is
// not part of every release: it counts only when its file is there.
export function releaseAsset(release, platform) {
  const version = release.tag_name.replace(/^v/, '');
  const own = 'build the program and set FERRIS_IDEA_BIN';
  const asset = {
    'linux-x64': `ferris-idea-${version}-linux-x86_64-unsigned.tar.gz`,
    'linux-arm64': `ferris-idea-${version}-linux-aarch64-unsigned.tar.gz`,
    'darwin-arm64': `FerrisIDEA-${version}-macos-arm64.dmg`,
    'darwin-x64': `FerrisIDEA-${version}-macos-x86_64.dmg`,
  }[platform];
  if (!asset) return { missing: `no release download for ${platform}; ${own}` };
  if (platform === 'darwin-x64' && !release.assets.some((a) => a.name === asset)) {
    return { missing: `release ${release.tag_name} has no download for Intel Macs (${asset}); ${own}` };
  }
  return { asset };
}

async function releaseBinary(tag) {
  const release = await github(tag ? `releases/tags/${tag}` : 'releases/latest');
  const dir = join(SITE, '.cache', 'release', release.tag_name);
  const { asset, missing } = releaseAsset(release, `${process.platform}-${process.arch}`);
  if (missing) fail(missing);
  const binPath = join(dir, 'bin', process.platform === 'darwin' ? 'FerrisIDEA.app/Contents/MacOS/ferris-idea' : 'ferris-idea');
  if (existsSync(binPath)) return { bin: binPath, source: `release ${release.tag_name} (${asset})` };

  mkdirSync(dir, { recursive: true });
  const url = (name) => release.assets.find((a) => a.name === name)?.browser_download_url ?? fail(`release ${release.tag_name} has no ${name}`);
  await download(url('SHA256SUMS'), join(dir, 'SHA256SUMS'));
  await download(url(asset), join(dir, asset));
  const want = readFileSync(join(dir, 'SHA256SUMS'), 'utf8').split('\n').find((l) => l.trim().endsWith(asset))?.split(/\s+/)[0];
  const got = createHash('sha256').update(readFileSync(join(dir, asset))).digest('hex');
  if (!want || want !== got) fail(`${asset}: SHA-256 ${got} does not match SHA256SUMS (${want ?? 'no line'})`);

  mkdirSync(join(dir, 'bin'), { recursive: true });
  if (asset.endsWith('.tar.gz')) {
    execFileSync('tar', ['-xzf', join(dir, asset), '-C', join(dir, 'bin')]);
    const found = findFile(join(dir, 'bin'), 'ferris-idea');
    if (!found) fail(`${asset}: no ferris-idea inside`);
    if (found !== binPath) cpSync(found, binPath);
  } else {
    // macOS: the signed app bundle is copied whole; the binary alone loses its signature context.
    const mount = mkdtempSync(join(tmpdir(), 'ferris-idea-dmg-'));
    execFileSync('hdiutil', ['attach', '-nobrowse', '-readonly', '-mountpoint', mount, join(dir, asset)], { stdio: 'ignore' });
    try {
      execFileSync('ditto', [join(mount, 'FerrisIDEA.app'), join(dir, 'bin', 'FerrisIDEA.app')]);
    } finally {
      execFileSync('hdiutil', ['detach', mount], { stdio: 'ignore' });
    }
  }
  return { bin: binPath, source: `release ${release.tag_name} (${asset}, SHA-256 checked)` };
}

function findFile(dir, name) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, entry.name);
    if (entry.isFile() && entry.name === name) return p;
    if (entry.isDirectory()) {
      const found = findFile(p, name);
      if (found) return found;
    }
  }
  return null;
}
