// T69, T70: what an OS's twins need, looked at and brought as states a program can show, and what is
// wrong with the twins there are, with the one thing that mends each. Nothing here downloads: the
// downloads are the unit tests' against a server of their own.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BIN, failsWith, json, ok, scope, twin, twinEnv } from './lib/proc.mjs'
import { startAndroid } from './lib/fake-android.mjs'

const T = { timeout: 60000 }
const STATES = ['waiting', 'running', 'done', 'person', 'failed']

// A person with neither an Android SDK nor the Xcode this Mac may have.
function bare(t) {
  const s = scope(t)
  const home = s.tmp()
  const env = twinEnv(home, { ANDROID_HOME: s.tmp(), ANDROID_SDK_ROOT: '', ANDROID_AVD_HOME: s.tmp(), DEVELOPER_DIR: '/var/empty' })
  return { home, env }
}

function check(setup, os, ids) {
  assert.deepEqual(Object.keys(setup).sort(), ['download', 'licenses', 'os', 'ready', 'steps'])
  assert.equal(setup.os, os)
  assert.deepEqual(setup.steps.map((s) => s.id), ids)
  for (const s of setup.steps) {
    assert.ok(STATES.includes(s.state), s.state)
    assert.ok(s.name.length > 0)
    for (const bytes of [s.received, s.size]) assert.ok(bytes === null || Number.isInteger(bytes))
    assert.equal(s.state === 'person', 'act' in s, 'a step for a person says what to press, and only that')
  }
}

for (const [os, ids] of [['linux', ['system', 'prepare']], ['android', ['tools', 'system', 'phone']], ['ios', ['xcode', 'terms', 'system']]]) {
  test(`T69: setup ${os} --check says how it stands at once and changes nothing`, T, async (t) => {
    const { home, env } = bare(t)
    ok(await twin(['setup', os, '--check', '--json'], { env })) // the first start of a new binary is macOS's
    const r = ok(await twin(['setup', os, '--check', '--json'], { env }))
    assert.ok(r.ms < 500, `under half a second, took ${r.ms} ms`)
    const { setup } = json(r)
    check(setup, os, ids)
    assert.equal(setup.ready, false)
    assert.ok(setup.licenses.every((l) => /^https:\/\//.test(l.url) && l.name))
    if (os !== 'ios') assert.ok(setup.download > 100_000_000, 'the bytes to come')
    assert.deepEqual(readdirSync(home), [], 'nothing was written')
    assert.match(ok(await twin(['setup', os, '--check'], { env })).stdout, new RegExp(setup.steps[0].name))
  })
}

test('T69: setup android brings nothing before its terms are accepted, and names them', T, async (t) => {
  const { home, env } = bare(t)
  const said = failsWith(await twin(['setup', 'android', '--json'], { env }), 'consent', 1).message
  const { setup } = json(ok(await twin(['setup', 'android', '--check', '--json'], { env })))
  assert.equal(setup.licenses.length, 2)
  for (const { url } of setup.licenses) assert.ok(said.includes(url), url)
  assert.deepEqual(readdirSync(home), [])
})

test('T69: with a device of the person\'s own, setup android has nothing to do', T, async (t) => {
  const { env, home, fake } = startAndroid(scope(t), BIN)
  const before = readdirSync(fake.sdk, { recursive: true }).sort()
  const { setup } = json(ok(await twin(['setup', 'android', '--json'], { env })))
  check(setup, 'android', ['tools', 'system', 'phone'])
  assert.deepEqual([setup.ready, setup.download, setup.licenses], [true, 0, []])
  assert.ok(!existsSync(join(home, 'android')))
  assert.deepEqual(readdirSync(fake.sdk, { recursive: true }).sort(), before)
})

test('T69: a setup that fails ends with its step failed, then the error', T, async (t) => {
  const { env } = bare(t)
  const r = await twin(['setup', 'ios', '--json'], { env })
  assert.equal(r.code, 3)
  const lines = r.stdout.trim().split('\n').map((l) => JSON.parse(l))
  const { error } = lines.pop()
  for (const { setup } of lines) check(setup, 'ios', ['xcode', 'terms', 'system'])
  const [xcode] = lines.at(-1).setup.steps
  assert.deepEqual([xcode.state, xcode.said], ['failed', error.message])
})

test('T69: setup of another OS', T, async (t) => {
  const { env } = bare(t)
  assert.match(failsWith(await twin(['setup', 'macos', '--json'], { env }), 'unsupported', 1).message, /image install/)
  failsWith(await twin(['setup', 'plan9', '--json'], { env }), 'usage', 2)
  failsWith(await twin(['setup', '--json'], { env }), 'usage', 2)
})

const doctor = async (env, ...args) => json(ok(await twin(['doctor', ...args, '--json'], { env, timeout: 50000 }))).problems

test('T70: a twin that an older twin still runs is started again by this one', T, async (t) => {
  const { env, home } = startAndroid(scope(t), BIN)
  ok(await twin(['create', 'droid', '--os', 'android'], { env }))
  assert.deepEqual(await doctor(env), [])
  ok(await twin(['up', 'droid', '--wait'], { env, timeout: 50000 }))
  assert.deepEqual(await doctor(env), [], 'run by this twin')
  const at = join(home, 'twins/droid/vm/run.version')
  const [pid] = readFileSync(at, 'utf8').split(' ')
  writeFileSync(at, `${pid} 0.1.0`)
  const [older, ...rest] = await doctor(env)
  assert.deepEqual(rest, [])
  assert.deepEqual([older.id, older.twin, older.os, older.fix], ['older:droid', 'droid', 'android', 'restart'])
  assert.match(older.said, /0\.1\.0/)
  assert.deepEqual(await doctor(env, '--fix', 'older:droid'), [])
  assert.notEqual(readFileSync(at, 'utf8').split(' ')[0], pid, 'another process runs it')
  assert.deepEqual(await doctor(env, '--fix', 'older:droid'), [], 'mended already is no error')
})

test('T70: a twin whose device is gone, and one of a newer twin, are named and not mended', T, async (t) => {
  const { env, home } = startAndroid(scope(t), BIN)
  for (const name of ['droid', 'later']) ok(await twin(['create', name, '--os', 'android'], { env }))
  rmSync(join(home, 'twins/droid/vm/device.avd'), { recursive: true })
  const record = join(home, 'twins/later/twin.json')
  writeFileSync(record, JSON.stringify({ ...JSON.parse(readFileSync(record, 'utf8')), version: 99 }))
  const found = await doctor(env)
  assert.deepEqual(found.map((p) => [p.id, p.fix]), [['broken:droid', null], ['broken:later', 'update']])
  for (const { id } of found) failsWith(await twin(['doctor', '--fix', id, '--json'], { env }), 'unsupported', 1)
  failsWith(await twin(['doctor', '--fix', 'nonsense', '--json'], { env }), 'usage', 2)
})
