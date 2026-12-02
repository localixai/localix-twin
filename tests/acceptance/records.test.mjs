// T2-T8: the home, the twin records, attach, list, show, rm.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, failsWith, json, ok, scope, twin, twinEnv } from './lib/proc.mjs'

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
