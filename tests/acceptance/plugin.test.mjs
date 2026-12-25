// §8 the plugin, the engine's first client: T35 the dual package in plugin/ (Agent Plugins
// Extended §18.3), the repository's marketplace pointing at it; T36 the launcher plugin/scripts/twin-mcp.
// The launcher is started exactly as each MCP file declares it, with the placeholders expanded.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { ROOT, runProcess, scope, until } from './lib/proc.mjs'

const T = { timeout: 30000 }
const PLUGIN = join(ROOT, 'plugin')
const read = (p) => JSON.parse(readFileSync(join(PLUGIN, p), 'utf8'))
const readRoot = (p) => JSON.parse(readFileSync(join(ROOT, p), 'utf8'))
const NODE_DIR = dirname(process.execPath)

test('plugin: both manifests name localix-twin with the same version and description', T, () => {
  const core = read('plugin.json')
  const claude = read('.claude-plugin/plugin.json')
  assert.equal(core.name, 'localix-twin')
  assert.equal(claude.name, 'localix-twin')
  assert.equal(typeof core.version, 'string')
  assert.equal(core.version, claude.version)
  assert.equal(typeof core.description, 'string')
  assert.ok(core.description.length > 0)
  assert.equal(core.description, claude.description)
})

test('plugin: the core files carry the core $schema, the Claude Code files none', T, () => {
  assert.match(read('plugin.json').$schema ?? '', /^https:\/\/agent-plugins\.org\/schemas\/[0-9.]+\/plugin\.schema\.json$/)
  assert.match(read('mcp.json').$schema ?? '', /^https:\/\/agent-plugins\.org\/schemas\/[0-9.]+\/mcp\.schema\.json$/)
  assert.equal(read('.claude-plugin/plugin.json').$schema, undefined)
})

test('plugin: the repository is a marketplace whose entry is plugin/', T, () => {
  const m = readRoot('.claude-plugin/marketplace.json')
  assert.equal(typeof m.name, 'string')
  const entry = (m.plugins ?? []).find((p) => p.name === 'localix-twin')
  assert.ok(entry, 'an entry for localix-twin')
  const source = typeof entry.source === 'string' ? entry.source : ''
  assert.ok(['./plugin', './plugin/'].includes(source), `the entry's source is plugin/: ${JSON.stringify(entry.source)}`)
})

test('plugin: .mcp.json and mcp.json declare the server twin started by scripts/twin-mcp', T, () => {
  const claude = read('.mcp.json').mcpServers?.twin
  const core = read('mcp.json').mcpServers?.twin
  assert.ok(claude, '.mcp.json declares twin')
  assert.ok(core, 'mcp.json declares twin')
  const cs = JSON.stringify(claude)
  const ks = JSON.stringify(core)
  assert.ok(cs.includes('scripts/twin-mcp') && cs.includes('${CLAUDE_PLUGIN_ROOT}'), cs)
  assert.ok(ks.includes('scripts/twin-mcp') && !ks.includes('CLAUDE_'), ks)
  assert.ok(!('cwd' in claude) && !('cwd' in core), 'no cwd: the server does not depend on its working directory')
  const exe = statSync(join(PLUGIN, 'scripts', 'twin-mcp'))
  assert.ok(exe.mode & 0o111, 'scripts/twin-mcp is executable')
})

test('plugin: skills live in skills/<name>/SKILL.md with only the portable frontmatter', T, () => {
  const dir = join(PLUGIN, 'skills')
  const names = readdirSync(dir).filter((n) => statSync(join(dir, n)).isDirectory())
  assert.ok(names.length >= 1, 'at least one skill')
  const allowed = ['name', 'description', 'license', 'compatibility', 'metadata', 'allowed-tools']
  for (const n of names) {
    assert.match(n, /^[a-z0-9]+(-[a-z0-9]+)*$/)
    const text = readFileSync(join(dir, n, 'SKILL.md'), 'utf8')
    const m = /^---\n([\s\S]*?)\n---\n/.exec(text)
    assert.ok(m, `${n}/SKILL.md opens with frontmatter`)
    const keys = m[1].split('\n').filter((l) => /^[A-Za-z][\w-]*:/.test(l)).map((l) => l.slice(0, l.indexOf(':')))
    for (const k of keys) assert.ok(allowed.includes(k), `${n}: frontmatter key ${k} is not portable`)
    assert.ok(keys.includes('name') && keys.includes('description'), `${n}: name and description`)
    assert.match(m[1], new RegExp(`^name:\\s*["']?${n}["']?\\s*$`, 'm'), `${n}: name is the directory's`)
    const body = text.slice(m[0].length)
    assert.ok(!/\$ARGUMENTS|\$\{CLAUDE_|\$[0-9]/.test(body), `${n}: no Claude Code expansion in the body`)
  }
})

test('plugin: claude plugin validate --strict passes for plugin/ and the marketplace', { timeout: 60000 }, async () => {
  for (const target of ['plugin', '.']) {
    const r = await runProcess('claude', ['plugin', 'validate', target, '--strict'], { cwd: ROOT, timeout: 25000 })
    assert.equal(r.code, 0, `claude plugin validate ${target} --strict:\n${(r.stdout + r.stderr).slice(-3000)}`)
  }
})

// The launch of the server `twin` as a client would do it, from `.mcp.json` (claude) or `mcp.json`
// (core), for a plugin root.
function launch(form, root, data) {
  const file = form === 'claude' ? '.mcp.json' : 'mcp.json'
  const entry = JSON.parse(readFileSync(join(PLUGIN, file), 'utf8')).mcpServers.twin
  const vars = form === 'claude' ? { CLAUDE_PLUGIN_ROOT: root, CLAUDE_PLUGIN_DATA: data } : { PLUGIN_ROOT: root, PLUGIN_DATA: data }
  const expand = (s) => s.replace(/\$\{([A-Z_]+)\}/g, (all, k) => vars[k] ?? all)
  let command = expand(entry.command)
  if (form === 'core' && command.startsWith('./')) command = resolve(root, command)
  const args = (entry.args ?? []).map(expand)
  return { command, args, vars }
}

// A plugin root holding only the launcher (no ../target/ to fall back on).
function bareRoot(s) {
  const root = s.tmp('plugin-')
  cpSync(join(PLUGIN, 'scripts'), join(root, 'scripts'), { recursive: true })
  return root
}

// A stand-in `twin` that records its pid and arguments, then answers on stdout.
function fakeTwin(dir, tag) {
  mkdirSync(dir, { recursive: true })
  const file = join(dir, 'twin')
  writeFileSync(file, `#!/bin/sh\necho $$ > "${dir}/pid"\nfor a in "$@"; do echo "$a"; done > "${dir}/args"\necho "fake:${tag}"\n`)
  chmodSync(file, 0o755)
  return file
}

async function runLauncher(s, form, root, { twinBin, pathDirs = [], home = s.tmp() } = {}) {
  const { command, args, vars } = launch(form, root, s.tmp('data-'))
  const env = { PATH: [...pathDirs, NODE_DIR, '/usr/bin', '/bin'].join(':'), HOME: home, TZ: 'UTC', ...vars }
  if (twinBin) env.TWIN_BIN = twinBin
  const cwd = form === 'core' ? root : s.tmp('cwd-')
  return runProcess(command, args, { env, cwd, timeout: 15000, input: '' })
}

test('launcher: $TWIN_BIN is exec\'d as `twin mcp`', T, async (t) => {
  const s = scope(t)
  const fake = join(s.tmp(), 'bin-env')
  const bin = fakeTwin(fake, 'env')
  const r = await runLauncher(s, 'claude', bareRoot(s), { twinBin: bin })
  assert.equal(r.code, 0, r.stderr)
  assert.equal(r.stdout.trim(), 'fake:env')
  assert.equal(readFileSync(join(fake, 'args'), 'utf8'), 'mcp\n')
  assert.equal(Number(readFileSync(join(fake, 'pid'), 'utf8')), r.pid, 'the launcher execs the binary (same process)')
})

test('launcher: twin on PATH is used when TWIN_BIN is unset', T, async (t) => {
  const s = scope(t)
  const dir = join(s.tmp(), 'on-path')
  fakeTwin(dir, 'path')
  const r = await runLauncher(s, 'claude', bareRoot(s), { pathDirs: [dir] })
  assert.equal(r.code, 0, r.stderr)
  assert.equal(r.stdout.trim(), 'fake:path')
  assert.equal(readFileSync(join(dir, 'args'), 'utf8'), 'mcp\n')
})

test('launcher: $TWIN_BIN wins over PATH', T, async (t) => {
  const s = scope(t)
  const envDir = join(s.tmp(), 'e')
  const pathDir = join(s.tmp(), 'p')
  const bin = fakeTwin(envDir, 'env')
  fakeTwin(pathDir, 'path')
  const r = await runLauncher(s, 'claude', bareRoot(s), { twinBin: bin, pathDirs: [pathDir] })
  assert.equal(r.stdout.trim(), 'fake:env')
  assert.ok(!existsSync(join(pathDir, 'args')), 'the PATH one did not run')
})

test('launcher: a twin where install.sh puts it is found without PATH', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  fakeTwin(join(home, '.local', 'bin'), 'installed')
  const r = await runLauncher(s, 'claude', bareRoot(s), { home })
  assert.equal(r.code, 0, r.stderr)
  assert.equal(r.stdout.trim(), 'fake:installed')
  const dir = join(s.tmp(), 'on-path')
  fakeTwin(dir, 'path')
  assert.equal((await runLauncher(s, 'claude', bareRoot(s), { home, pathDirs: [dir] })).stdout.trim(), 'fake:path', 'PATH comes first')
})

test('launcher: the checkout\'s target/release/twin is the last resort', T, async (t) => {
  const s = scope(t)
  const init = `${JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 't', version: '0' } } })}\n`
  const { command, args, vars } = launch('claude', PLUGIN, s.tmp('data-'))
  const env = { PATH: [NODE_DIR, '/usr/bin', '/bin'].join(':'), HOME: s.tmp(), TZ: 'UTC', TWIN_HOME: s.tmp(), ...vars }
  const r = await runProcess(command, args, { env, cwd: s.tmp(), input: init, timeout: 15000 })
  const first = r.stdout.split('\n').find((l) => l.trim())
  assert.ok(first, `an answer on stdout; stderr: ${r.stderr.slice(0, 400)}`)
  const msg = JSON.parse(first)
  assert.equal(msg.id, 1)
  assert.equal(msg.result?.serverInfo?.name, 'localix-twin')
})

test('launcher: with no binary it says how to install on stderr and exits 1', T, async (t) => {
  const s = scope(t)
  const r = await runLauncher(s, 'claude', bareRoot(s))
  assert.equal(r.code, 1, `exit 1; stderr: ${r.stderr}`)
  assert.equal(r.stdout, '', 'nothing on stdout (it is the MCP channel)')
  assert.match(r.stderr, /curl -fsSL https:\/\/\S+\/install\.sh \| sh/)
})

test('launcher: the core form (mcp.json) starts the same server', T, async (t) => {
  const s = scope(t)
  const fake = join(s.tmp(), 'core')
  const bin = fakeTwin(fake, 'core')
  const r = await runLauncher(s, 'core', bareRoot(s), { twinBin: bin })
  assert.equal(r.code, 0, r.stderr)
  assert.equal(r.stdout.trim(), 'fake:core')
  await until(() => existsSync(join(fake, 'args')), 2000, 'the args file')
  assert.equal(readFileSync(join(fake, 'args'), 'utf8'), 'mcp\n')
})
