// T2-T8: the home, the twin records, attach, list, show, open, rm.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { chmodSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, failsWith, json, ok, scope, startProcess, twin, twinEnv } from './lib/proc.mjs'

const T = { timeout: 30000 }
const STATES = ['running', 'stopped', 'unknown']
const record = (home, name) => JSON.parse(readFileSync(join(home, 'twins', name, 'twin.json'), 'utf8'))

test('records: attach writes twin.json with version, name, engine, os, screen and agent', T, async (t) => {
  const home = scope(t).tmp()
  const screen = 'vnc://:secret@127.0.0.1:5900'
  const agent = 'tcp://127.0.0.1:7000'
  await attach(home, 'demo', screen, { agent })
  const rec = record(home, 'demo')
  assert.equal(rec.version, 1)
  assert.equal(rec.name, 'demo')
  assert.equal(rec.engine, 'attach')
  assert.equal(rec.os, 'macos', 'os defaults to macos')
  assert.equal(rec.screen, screen)
  assert.equal(rec.agent, agent)
})

test('records: --os linux is recorded', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'box', 'vnc://127.0.0.1:5901', { os: 'linux' })
  assert.equal(record(home, 'box').os, 'linux')
})

test('records: TWIN_HOME is created on first use', T, async (t) => {
  const base = scope(t).tmp()
  const home = join(base, 'nested', 'home')
  await attach(home, 'demo', 'vnc://127.0.0.1:5900')
  assert.ok(existsSync(join(home, 'twins', 'demo', 'twin.json')))
})

test('records: without TWIN_HOME the home is ~/.localix-twin', T, async (t) => {
  const fakeHome = scope(t).tmp()
  const env = twinEnv(fakeHome)
  delete env.TWIN_HOME
  ok(await twin(['attach', 'demo', '--screen', 'vnc://127.0.0.1:5900', '--json'], { env }))
  assert.ok(existsSync(join(fakeHome, '.localix-twin', 'twins', 'demo', 'twin.json')))
})

// The record holds the screen's password: no other account of this Mac reads it (T2, T4).
const mode = (path) => (statSync(path).mode & 0o777).toString(8)

test('records: a home twin makes is its user\'s alone, and so is a record in any home', T, async (t) => {
  const s = scope(t)
  const made = join(s.tmp(), 'home')
  await attach(made, 'demo', 'vnc://:secret@127.0.0.1:5900')
  assert.equal(mode(made), '700')
  assert.equal(mode(join(made, 'twins', 'demo', 'twin.json')), '600')
  const opened = s.tmp()
  chmodSync(opened, 0o755)
  await attach(opened, 'demo', 'vnc://:secret@127.0.0.1:5900')
  assert.equal(mode(opened), '755', 'a TWIN_HOME that was there keeps the mode its owner gave it')
  assert.equal(mode(join(opened, 'twins', 'demo', 'twin.json')), '600')
})

test('records: a record an older twin left open in any home is closed when it is read', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const open = (name, file, text) => {
    const path = join(home, 'twins', name, file)
    writeFileSync(path, JSON.stringify(text))
    chmodSync(path, 0o644)
    return path
  }
  for (const name of ['shown', 'listed']) {
    mkdirSync(join(home, 'twins', name, 'vm'), { recursive: true })
    const path = open(name, 'twin.json', { version: 1, name, engine: 'attach', os: 'macos', screen: 'vnc://:secret@127.0.0.1:5900' })
    ok(await twin(name === 'shown' ? ['show', name, '--json'] : ['list', '--json'], { home }))
    assert.equal(mode(path), '600', name)
  }
  // The run's record of a machine whose runner an older twin started, which holds no lock.
  open('listed', 'twin.json', { version: 1, name: 'listed', engine: 'vz', os: 'linux', screen: 'vnc://127.0.0.1:1' })
  const { pid } = startProcess(s, '/bin/sh', ['-c', 'read line; exit', 'twin', 'run', 'listed'])
  const run = open('listed', 'vm/run.json', { pid, screen: 'vnc://:secret@127.0.0.1:1', agent: 'unix:/none', suspendable: true })
  assert.equal(json(ok(await twin(['show', 'listed', '--json'], { home }))).state, 'running')
  assert.equal(mode(run), '600')
})

test('records: the default home an older twin left open is closed at the next command', T, async (t) => {
  const user = scope(t).tmp()
  const home = join(user, '.localix-twin')
  mkdirSync(home)
  chmodSync(home, 0o755)
  const env = twinEnv(user)
  delete env.TWIN_HOME
  ok(await twin(['list', '--json'], { env }))
  assert.equal(mode(home), '700')
})

test('records: an existing name is exists, exit 1', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'demo', 'vnc://127.0.0.1:5900')
  failsWith(await twin(['attach', 'demo', '--screen', 'vnc://127.0.0.1:5901', '--json'], { home }), 'exists', 1)
  assert.equal(record(home, 'demo').screen, 'vnc://127.0.0.1:5900', 'the first record is kept')
})

test('records: names outside ^[a-z0-9][a-z0-9-]{0,62}$ are invalid_name', T, async (t) => {
  const home = scope(t).tmp()
  for (const name of ['Demo', 'my_twin', 'a.b', 'a'.repeat(64), 'twin!']) {
    failsWith(await twin(['attach', name, '--screen', 'vnc://127.0.0.1:5900', '--json'], { home }), 'invalid_name', [1, 2])
  }
  assert.ok(!existsSync(join(home, 'twins', 'Demo')), 'nothing recorded')
})

test('records: a 63-character name and a digit-first name are accepted', T, async (t) => {
  const home = scope(t).tmp()
  const long = `a${'b-'.repeat(31)}`
  assert.equal(long.length, 63)
  await attach(home, long, 'vnc://127.0.0.1:5900')
  await attach(home, '0-twin', 'vnc://127.0.0.1:5900')
  const names = json(ok(await twin(['list', '--json'], { home }))).map((x) => x.name)
  assert.deepEqual(names, ['0-twin', long])
})

test('records: list is every twin sorted by name, with name, engine, os and state', T, async (t) => {
  const home = scope(t).tmp()
  const port = await closedPort()
  for (const name of ['charlie', 'alpha', 'bravo']) await attach(home, name, `vnc://127.0.0.1:${port}`, { os: name === 'bravo' ? 'linux' : undefined })
  const list = json(ok(await twin(['list', '--json'], { home })))
  assert.ok(Array.isArray(list))
  assert.deepEqual(list.map((x) => x.name), ['alpha', 'bravo', 'charlie'])
  for (const x of list) {
    assert.equal(x.engine, 'attach')
    assert.ok(STATES.includes(x.state), `state ${x.state}`)
  }
  assert.deepEqual(list.map((x) => x.os), ['macos', 'linux', 'macos'])
})

test('records: list of an empty home is []', T, async (t) => {
  const home = scope(t).tmp()
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [])
})

test('records: list without --json names every twin', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'first-one', 'vnc://127.0.0.1:5900')
  await attach(home, 'second-one', 'vnc://127.0.0.1:5900')
  const r = ok(await twin(['list'], { home }))
  assert.ok(r.stdout.includes('first-one') && r.stdout.includes('second-one'), r.stdout)
  const [head, row] = r.stdout.split('\n')
  assert.ok(head.startsWith('NAME') && head.includes('STATE') && head.includes('IP'), head)
  assert.equal(head.indexOf('STATE'), row.indexOf(row.split(/\s+/)[1]), 'the columns line up')
})

test('records: show gives the record and its state', T, async (t) => {
  const home = scope(t).tmp()
  const port = await closedPort()
  const screen = `vnc://:pw@127.0.0.1:${port}`
  await attach(home, 'demo', screen, { agent: 'tcp://127.0.0.1:7001', os: 'linux' })
  const out = json(ok(await twin(['show', 'demo', '--json'], { home })))
  const rec = out.record ?? out
  assert.equal(rec.name, 'demo')
  assert.equal(rec.engine, 'attach')
  assert.equal(rec.os, 'linux')
  assert.equal(rec.screen, screen)
  assert.equal(rec.agent, 'tcp://127.0.0.1:7001')
  assert.ok(STATES.includes(out.state ?? rec.state), `state ${out.state ?? rec.state}`)
})

test('records: show of a missing twin is not_found, exit 3', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['show', 'ghost', '--json'], { home }), 'not_found', 3)
})

test('records: rm removes the record; a second rm is not_found', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'demo', 'vnc://127.0.0.1:5900')
  await attach(home, 'keep', 'vnc://127.0.0.1:5900')
  ok(await twin(['rm', 'demo', '--json'], { home }))
  assert.ok(!existsSync(join(home, 'twins', 'demo', 'twin.json')))
  failsWith(await twin(['show', 'demo', '--json'], { home }), 'not_found', 3)
  failsWith(await twin(['rm', 'demo', '--json'], { home }), 'not_found', 3)
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))).map((x) => x.name), ['keep'])
})

test('records: rm removes a twin whose record is missing or cannot be read', T, async (t) => {
  const home = scope(t).tmp()
  const dir = (name) => join(home, 'twins', name)
  mkdirSync(dir('cut'), { recursive: true })
  mkdirSync(join(dir('empty'), 'vm'), { recursive: true })
  writeFileSync(join(dir('empty'), 'twin.json'), '')
  for (const name of ['cut', 'empty']) {
    ok(await twin(['rm', name, '--json'], { home }))
    assert.ok(!existsSync(dir(name)), name)
  }
  failsWith(await twin(['rm', 'cut', '--json'], { home }), 'not_found', 3)
})

test('records: rm keeps a twin whose record cannot be read while a runner holds it', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const vm = join(home, 'twins', 'held', 'vm')
  mkdirSync(vm, { recursive: true })
  writeFileSync(join(home, 'twins', 'held', 'twin.json'), '')
  // A runner of a `twin` older than the run lock: its command line and its record say it.
  const { pid } = startProcess(s, '/bin/sh', ['-c', 'read line; exit', 'twin', 'run', 'held'])
  writeFileSync(join(vm, 'run.json'), JSON.stringify({ pid, screen: 'vnc://127.0.0.1:1', agent: 'unix:/none', suspendable: true }))
  const r = await twin(['rm', 'held', '--json'], { home })
  failsWith(r, 'engine', 1)
  assert.match(r.stdout, new RegExp(`process ${pid}`))
  assert.ok(existsSync(vm))
})

test('records: a record in the documented form is read', T, async (t) => {
  const home = scope(t).tmp()
  mkdirSync(join(home, 'twins', 'handmade'), { recursive: true })
  writeFileSync(join(home, 'twins', 'handmade', 'twin.json'), JSON.stringify({ version: 1, name: 'handmade', engine: 'attach', os: 'macos', screen: 'vnc://:secret@127.0.0.1:5900', agent: 'tcp://127.0.0.1:7000' }))
  const list = json(ok(await twin(['list', '--json'], { home })))
  assert.deepEqual(list.map((x) => [x.name, x.engine, x.os]), [['handmade', 'attach', 'macos']])
})

test('records: a twin.json with a field the version does not know is an error', T, async (t) => {
  const home = scope(t).tmp()
  mkdirSync(join(home, 'twins', 'odd'), { recursive: true })
  writeFileSync(join(home, 'twins', 'odd', 'twin.json'), JSON.stringify({ version: 1, name: 'odd', engine: 'attach', os: 'macos', screen: 'vnc://127.0.0.1:5900', colour: 'red' }))
  failsWith(await twin(['show', 'odd', '--json'], { home }))
})

test('records: concurrent writes never corrupt a record', { timeout: 60000 }, async (t) => {
  const home = scope(t).tmp()
  const names = Array.from({ length: 10 }, (_, i) => `twin-${i}`)
  const rs = await Promise.all(names.map((n) => twin(['attach', n, '--screen', `vnc://127.0.0.1:${5900 + Number(n.slice(5))}`, '--json'], { home })))
  rs.forEach((r) => ok(r))
  const same = await Promise.all(Array.from({ length: 6 }, (_, i) => twin(['attach', 'same', '--screen', `vnc://127.0.0.1:${6000 + i}`, '--json'], { home })))
  assert.ok(same.some((r) => r.code === 0), 'one of the attaches of one name succeeds')
  const rec = record(home, 'same')
  assert.match(rec.screen, /^vnc:\/\/127\.0\.0\.1:600[0-5]$/)
  const list = json(ok(await twin(['list', '--json'], { home })))
  assert.deepEqual(list.map((x) => x.name), [...names, 'same'].sort())
  for (const n of names) assert.equal(record(home, n).screen, `vnc://127.0.0.1:${5900 + Number(n.slice(5))}`)
})

test('records: commands on a missing twin are not_found, exit 3', T, async (t) => {
  const home = scope(t).tmp()
  for (const args of [
    ['screenshot', 'ghost'],
    ['click', 'ghost', '1', '1', '--space', 'screen'],
    ['type', 'ghost', 'x'],
    ['key', 'ghost', 'return'],
    ['wait', 'ghost'],
    ['exec', 'ghost', '--', '/bin/echo', 'x'],
    ['put', 'ghost', '/etc/hosts', '/tmp/nowhere'],
  ]) {
    const dd = args.indexOf('--')
    const full = dd < 0 ? [...args, '--json'] : [...args.slice(0, dd), '--json', ...args.slice(dd)]
    const r = await twin(full, { home })
    failsWith(r, 'not_found', 3)
  }
})

test('records: a record that cannot be read is a row unknown with its reason, the others stand', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'alpha', 'vnc://127.0.0.1:5900')
  await attach(home, 'charlie', 'vnc://127.0.0.1:5900')
  mkdirSync(join(home, 'twins', 'bravo'))
  writeFileSync(join(home, 'twins', 'bravo', 'twin.json'), '')
  const list = json(ok(await twin(['list', '--json'], { home })))
  assert.deepEqual(list.map((x) => [x.name, x.state === 'unknown' && x.engine === undefined]), [['alpha', false], ['bravo', true], ['charlie', false]])
  assert.match(list[1].error, /twin\.json of bravo/)
  const table = ok(await twin(['list'], { home })).stdout
  assert.match(table, /^bravo +unknown +-.*twin\.json of bravo/m)
})

// T67. Only what opens no window is asked here: the exam runs on a person's own screen.
test('T67: open of a twin that does not exist is not_found', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['open', 'nobody', '--json'], { home }), 'not_found', 3)
})

test('T67: open of a stopped twin somebody else runs says who starts it', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'demo', `vnc://:secret@127.0.0.1:${await closedPort()}`)
  const r = await twin(['open', 'demo', '--json'], { home })
  assert.match(failsWith(r, 'unsupported', 1).message, /whoever runs it starts it/)
  assert.ok(!`${r.stdout}${r.stderr}`.includes('secret'), 'the password is not said')
})
