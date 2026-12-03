// The references that come from the program itself: the MCP tools (`tools/list` of
// `ferris-idea mcp`), their capability records (`ferris-idea capabilities --json`) and the command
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

// `tools/list` over stdio, as an MCP client sees it, on an empty folder with a throwaway settings
// folder, all tool groups offered.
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
    return tools;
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

async function releaseBinary(tag) {
  const release = await github(tag ? `releases/tags/${tag}` : 'releases/latest');
  const version = release.tag_name.replace(/^v/, '');
  const dir = join(SITE, '.cache', 'release', release.tag_name);
  const platform = `${process.platform}-${process.arch}`;
  const asset = {
    'linux-x64': `ferris-idea-${version}-linux-x86_64-unsigned.tar.gz`,
    'linux-arm64': `ferris-idea-${version}-linux-aarch64-unsigned.tar.gz`,
    'darwin-arm64': `FerrisIDEA-${version}-macos-arm64.dmg`,
  }[platform];
  if (!asset) fail(`no release download for ${platform}; build the program and set FERRIS_IDEA_BIN`);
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
