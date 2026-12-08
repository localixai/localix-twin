// T60: Android twins, on a stand-in SDK (lib/fake-android.mjs): made from a device without
// changing it, started headless, driven through the screen twin serves (frames from the
// emulator's stream, the pointer and keys into its input stream), commands through the agent,
// stopped, suspended and started again from the saved state.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { BIN, failsWith, json, ok, scope, twin, twinEnv, until } from './lib/proc.mjs'
import { fakeAndroid } from './lib/fake-android.mjs'

const T = { timeout: 60000 }

function events(state) {
  const f = join(state, 'events.jsonl')
  return existsSync(f) ? readFileSync(f, 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : []
}

function setup(t) {
  const s = scope(t)
  const home = s.shortTmp()
  const fake = fakeAndroid(s.tmp('android-'), BIN)
  const env = twinEnv(home, fake.env)
  s.defer(async () => {
    await twin(['rm', 'droid', '--json'], { env })
    try {
      process.kill(JSON.parse(readFileSync(join(fake.state, 'agent.json'), 'utf8')).pid, 'SIGKILL')
    } catch {
      // no agent was started
    }
  })
  return { home, fake, env }
}

test('android: without an SDK, create --os android is not_found, exit 3', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const env = twinEnv(home, { ANDROID_HOME: s.tmp(), ANDROID_SDK_ROOT: '', ANDROID_AVD_HOME: s.tmp() })
  failsWith(await twin(['create', 'droid', '--os', 'android', '--json'], { env }), 'not_found', 3)
  assert.deepEqual(json(ok(await twin(['list', '--json'], { env }))), [])
})

test('android: create clones the newest device into the twin and leaves the device alone', T, async (t) => {
  const { home, fake, env } = setup(t)
  const made = json(ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env })))
  assert.deepEqual(made, { created: 'droid', os: 'android', from: 'phone' })
  const vm = join(home, 'twins', 'droid', 'vm')
  assert.ok(existsSync(join(vm, 'device.avd', 'config.ini')), 'the device is cloned')
  assert.ok(!existsSync(join(vm, 'device.avd', 'multiinstance.lock')), 'without its locks')
  assert.ok(existsSync(join(fake.avd, 'phone.avd', 'multiinstance.lock')), 'the person\'s device is untouched')
  const row = json(ok(await twin(['list', '--json'], { env }))).find((r) => r.name === 'droid')
  assert.equal(row.engine, 'emulator')
  assert.equal(row.os, 'android')
  failsWith(await twin(['create', 'other', '--os', 'android', '--from', 'tablet', '--json'], { env }), 'not_found', 3)
  failsWith(await twin(['image', 'install', 'a', '--os', 'android', '--json'], { env }), 'unsupported')
})

test('android: up serves the screen, the pointer and keys reach the device, commands run', T, async (t) => {
  const { fake, env } = setup(t)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const up = json(ok(await twin(['up', 'droid', '--wait', '--json'], { env, timeout: 30000 })))
  assert.equal(up.state, 'running')
  assert.match(up.screen, /^vnc:\/\/:[a-z0-9]{8}@127\.0\.0\.1:\d+$/)
  const started = events(fake.state).find((e) => e.emulator)
  assert.ok(started.emulator.includes('-no-window') && started.emulator.includes('-no-snapshot-load'), JSON.stringify(started))
  assert.ok(!events(fake.state).some((e) => e.refused), 'every call carried the token')

  const shot = json(ok(await twin(['screenshot', 'droid', '--json'], { env })))
  assert.deepEqual([shot.screenWidth, shot.screenHeight], [40, 30])
  const before = readFileSync(shot.path)

  ok(await twin(['click', 'droid', '10', '20', '--space', 'screen', '--json'], { env }))
  await until(() => events(fake.state).filter((e) => e.touch).length >= 2, 5000, 'the tap')
  const touches = events(fake.state).filter((e) => e.touch).map((e) => e.touch)
  assert.deepEqual(touches.slice(0, 2), [{ x: 10, y: 20, down: true }, { x: 10, y: 20, down: false }])

  ok(await twin(['type', 'droid', 'a\u0416', '--json'], { env }))
  ok(await twin(['key', 'droid', 'back', '--json'], { env }))
  await until(() => events(fake.state).some((e) => e.key === 'GoBack' && e.up), 5000, 'the keys')
  const keys = events(fake.state).filter((e) => e.key || e.text)
  assert.ok(keys.some((e) => e.key === 'a' && !e.up) && keys.some((e) => e.key === 'a' && e.up), JSON.stringify(keys))
  assert.ok(keys.some((e) => e.text === '\u0416'), 'a letter no key types is committed as text')

  const shot2 = json(ok(await twin(['screenshot', 'droid', '--json'], { env })))
  assert.notDeepEqual(readFileSync(shot2.path), before, 'the screen the input changed is the one shown')

  const r = json(ok(await twin(['exec', 'droid', '--json', '--', 'echo', 'hello'], { env })))
  assert.equal(r.stdout, 'hello\n')
  failsWith(await twin(['style', 'apply', 'droid', '--json', join(fake.state, 'none.json')], { env }), ['unsupported', 'usage', 'not_found'])
})

test('android: down stops it, --suspend saves its state and the next up loads it', T, async (t) => {
  const { fake, env } = setup(t)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await twin(['up', 'droid', '--wait', '--json'], { env, timeout: 30000 }))
  ok(await twin(['down', 'droid', '--suspend', '--json'], { env, timeout: 30000 }))
  assert.equal(json(ok(await twin(['show', 'droid', '--json'], { env }))).state, 'stopped')
  assert.ok(events(fake.state).some((e) => e.adb && e.adb.join(' ') === 'emu avd snapshot save twin'))
  ok(await twin(['up', 'droid', '--wait', '--json'], { env, timeout: 30000 }))
  const starts = events(fake.state).filter((e) => e.emulator)
  assert.equal(starts.length, 2)
  assert.ok(starts[1].emulator.join(' ').includes('-snapshot twin'), JSON.stringify(starts[1]))
  ok(await twin(['down', 'droid', '--json'], { env, timeout: 30000 }))
  assert.equal(json(ok(await twin(['show', 'droid', '--json'], { env }))).state, 'stopped')
})
