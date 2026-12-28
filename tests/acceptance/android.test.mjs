// T60: Android twins, on a stand-in SDK (lib/fake-android.mjs): made from a device without
// changing it, started headless, driven through the screen twin serves (frames from the
// emulator's stream, the pointer and keys into its input stream), commands through the agent,
// stopped, suspended and started again from the saved state.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BIN, failsWith, json, ok, runProcess, scope, sleep, startProcess, twin, twinEnv, until } from './lib/proc.mjs'
import { startAndroid } from './lib/fake-android.mjs'
import { startMcp, texts } from './lib/mcp.mjs'

const T = { timeout: 60000 }

function events(state) {
  const f = join(state, 'events.jsonl')
  return existsSync(f) ? readFileSync(f, 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : []
}

const setup = (t, extra) => startAndroid(scope(t), BIN, extra)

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

test('android: create refuses a size and another OS, and leaves nothing', T, async (t) => {
  // No Xcode either, so that no case can make a real iPhone device.
  const { env } = setup(t, { DEVELOPER_DIR: '/var/empty' })
  for (const size of [['--cpus', '4'], ['--memory', '8192'], ['--display', '1080x2400']]) {
    failsWith(await twin(['create', 'droid', '--os', 'android', ...size, '--json'], { env }), 'unsupported', 1)
    failsWith(await twin(['create', 'droid', '--os', 'ios', ...size, '--json'], { env }), 'unsupported', 1)
  }
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  failsWith(await twin(['create', 'copy', '--from', 'droid', '--cpus', '4', '--json'], { env }), 'unsupported', 1)
  for (const os of ['linux', 'ios']) {
    const r = await twin(['create', 'copy', '--os', os, '--from', 'droid', '--json'], { env })
    assert.match(failsWith(r, 'usage', 2).message, new RegExp(`android.*${os}`))
  }
  assert.deepEqual(json(ok(await twin(['list', '--json'], { env }))).map((r) => r.name), ['droid'])
})

test('T55: a source of another OS than --os is usage, whichever the two, and nothing is left', T, async (t) => {
  const { home, env } = setup(t, { DEVELOPER_DIR: '/var/empty' })
  const record = (dir, file, value) => {
    mkdirSync(join(home, dir), { recursive: true })
    writeFileSync(join(home, dir, file), JSON.stringify({ version: 1, ...value }))
  }
  const machine = { cpus: 4, memoryMib: 4096, display: { width: 1280, height: 800, ppi: 96 }, mac: '02:00:00:00:00:01' }
  record('images/box', 'vm.json', { os: 'linux', ...machine })
  record('images/mac', 'vm.json', { os: 'macos', ...machine, hardwareModel: 'aHc=', machineId: 'aWQ=' })
  for (const name of ['iphone', 'phone']) record(`twins/${name}`, 'twin.json', { name, engine: 'simulator', os: 'ios', screen: 'vnc://127.0.0.1:1' })
  const create = (os, from) => twin(['create', 'droid', '--os', os, '--from', from, '--json'], { env })
  for (const [os, from, is] of [
    ['android', 'box', 'linux'], ['android', 'iphone', 'ios'], ['ios', 'box', 'linux'], ['ios', 'mac', 'macos'],
    ['linux', 'iphone', 'ios'], ['macos', 'iphone', 'ios'], ['linux', 'mac', 'macos'], ['macos', 'box', 'linux'],
  ]) {
    assert.match(failsWith(await create(os, from), 'usage', 2).message, new RegExp(`${from}.*${is}.*${os}`))
  }
  const names = async () => json(ok(await twin(['list', '--json'], { env }))).map((r) => r.name)
  assert.deepEqual(await names(), ['iphone', 'phone'])
  // `phone` is a device of this Mac as well, and --os android says which is meant.
  assert.equal(json(ok(await create('android', 'phone'))).from, 'phone')
  assert.deepEqual(await names(), ['droid', 'iphone', 'phone'])
})

test('android: twin_up with wait counts the boot in the time it says', T, async (t) => {
  const s = scope(t)
  const { home, fake, env } = startAndroid(s, BIN, { FAKE_HOLD_BOOT: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const mcp = startMcp(s, home, { env })
  await mcp.init()
  const up = mcp.callOk('twin_up', { name: 'droid', wait: true }, { timeout: 30000 })
  await until(() => existsSync(join(home, 'twins', 'droid', 'vm', 'emulator.pid')), 5000, 'the emulator to be noted')
  await sleep(1000)
  writeFileSync(join(fake.state, 'boot'), '')
  const said = /ready in ([0-9.]+) s/.exec(texts(await up))
  assert.ok(Number(said?.[1]) >= 1, `at least the second the boot was held: ${said?.[0]}`)
})

test('android: up serves the screen, the pointer and keys reach the device, commands run', T, async (t) => {
  const { fake, env } = setup(t)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const up = json(ok(await twin(['up', 'droid', '--wait', '--json'], { env, timeout: 30000 })))
  assert.equal(up.state, 'running')
  assert.match(up.screen, /^vnc:\/\/:[a-z0-9]{8}@127\.0\.0\.1:\d+$/)
  const started = events(fake.state).find((e) => e.emulator)
  assert.ok(started.emulator.includes('-no-window') && started.emulator.includes('-no-snapshot-load'), JSON.stringify(started))
  assert.ok(started.adbKey, 'adb has its key before the device starts, which trusts no later one')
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

// The encoder is macOS's.
test('android: record films the device on this Mac from its screen', { ...T, skip: process.platform !== 'darwin' && 'no encoder here' }, async (t) => {
  const { fake, env } = setup(t)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  const { path } = json(ok(await twin(['record', 'start', 'droid', '--to', join(fake.state, 'videos'), '--json'], { env })))
  ok(await twin(['click', 'droid', '10', '20', '--space', 'screen', '--json'], { env }))
  const done = json(ok(await twin(['record', 'stop', 'droid', '--json'], { env })))
  assert.equal(done.path, path)
  assert.equal(readFileSync(path).subarray(4, 8).toString('latin1'), 'ftyp', 'an MP4 file')
  assert.ok(done.frames >= 1)
  const { screen, acts } = JSON.parse(readFileSync(done.acts, 'utf8'))
  assert.deepEqual(screen, [40, 30])
  assert.ok(acts.some((a) => a.k === 'press'), 'the tap is kept for the camera')
})

test('android: a running twin is no source of a clone; a stopped one is', T, async (t) => {
  const { home, env } = setup(t)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  const mode = statSync(join(home, 'twins', 'droid', 'vm', 'run.json')).mode & 0o777
  assert.equal(mode, 0o600, 'the run\'s record holds the screen\'s password')
  const r = await twin(['create', 'copy', '--os', 'android', '--from', 'droid', '--json'], { env })
  failsWith(r, 'engine', 1)
  assert.match(r.stdout, /running/)
  assert.ok(!existsSync(join(home, 'twins', 'copy')), 'nothing is left')
  ok(await twin(['down', 'droid', '--json'], { env, timeout: 30000 }))
  ok(await twin(['create', 'copy', '--os', 'android', '--from', 'droid', '--json'], { env }))
})

test('android: a twin that still boots is no source of a clone', T, async (t) => {
  const { home, fake, env } = setup(t, { FAKE_HOLD_BOOT: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const vm = join(home, 'twins', 'droid', 'vm')
  const up = twin(['up', 'droid', '--json'], { env, timeout: 30000 })
  await until(() => existsSync(join(vm, 'emulator.pid')), 5000, 'the emulator to be noted')
  const r = await twin(['create', 'copy', '--os', 'android', '--from', 'droid', '--json'], { env })
  assert.ok(!existsSync(join(vm, 'run.json')), 'it still boots')
  assert.match(failsWith(r, 'engine', 1).message, /running/)
  assert.ok(!existsSync(join(home, 'twins', 'copy')), 'nothing is left')
  writeFileSync(join(fake.state, 'boot'), '')
  ok(await up)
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

test('android: a state that cannot be saved leaves the twin running', T, async (t) => {
  const { home, fake, env } = setup(t, { FAKE_SAVE_FAILS: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  const r = await twin(['down', 'droid', '--suspend', '--json'], { env, timeout: 30000 })
  assert.match(failsWith(r, 'engine').message, /no space left; the twin runs on/)
  assert.ok(runs(emulator(fake)))
  ok(await twin(['screenshot', 'droid', '--json'], { env }))
  assert.ok(!existsSync(join(home, 'twins', 'droid', 'vm', 'device.avd', 'snapshots', 'twin')), 'half a state is no state')
  ok(await twin(['down', 'droid', '--json'], { env, timeout: 30000 }))
})

test('android: a saved state is loaded once, and never after the device has moved on', T, async (t) => {
  const { home, fake, env } = setup(t)
  const up = async (...flags) => {
    ok(await twin(['up', 'droid', ...flags, '--json'], { env, timeout: 30000 }))
    return events(fake.state).filter((e) => e.emulator).at(-1).emulator.join(' ')
  }
  const down = async (...flags) => ok(await twin(['down', 'droid', ...flags, '--json'], { env, timeout: 30000 }))
  const saved = join(home, 'twins', 'droid', 'vm', 'device.avd', 'snapshots', 'twin')
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  await up()
  await down('--suspend')
  assert.match(await up(), /-snapshot twin/)
  assert.ok(!existsSync(saved), 'the state is gone once it is loaded')
  await down()
  assert.match(await up(), /-no-snapshot-load/, 'work done after the resume is kept')

  await down('--suspend')
  assert.match(await up('--fresh'), /-no-snapshot-load/)
  await down()
  assert.match(await up(), /-no-snapshot-load/, 'work done after a fresh start is kept')
})

test('android: a start that fails after the saved state loaded keeps it for the next one', T, async (t) => {
  const { home, fake, env } = setup(t)
  const up = (extra = {}) => twin(['up', 'droid', '--json'], { env: { ...env, ...extra }, timeout: 30000 })
  const started = () => events(fake.state).filter((e) => e.emulator)
  const saved = join(home, 'twins', 'droid', 'vm', 'device.avd', 'snapshots', 'twin')
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await up())
  ok(await twin(['down', 'droid', '--suspend', '--json'], { env, timeout: 30000 }))
  for (const [extra, says] of [[{ FAKE_NO_TOKEN: '1' }, /token/], [{ FAKE_PUSH_FAILS: '1' }, /No space left/]]) {
    assert.match(failsWith(await up(extra), 'engine').message, says)
    assert.ok(existsSync(saved), 'the state is there for another try')
  }
  ok(await up())
  assert.match(started().at(-1).emulator.join(' '), /-snapshot twin/)
  assert.ok(!existsSync(saved), 'and is gone once the twin is up')
})

test('android: without the Linux agent, up fails before the emulator starts', T, async (t) => {
  const { fake, env } = setup(t)
  // A twin alone in its folder: no agent beside it, as a release has, and none built.
  const alone = join(scope(t).tmp(), 'twin')
  copyFileSync(BIN, alone)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const r = await runProcess(alone, ['up', 'droid', '--json'], { env: { ...env, TWIN_GUEST_LINUX: '' }, timeout: 30000 })
  assert.match(failsWith(r, 'engine').message, /no Linux agent/)
  assert.deepEqual(events(fake.state).filter((e) => e.emulator), [])
})

test('android: a frame call that ends while the device runs is opened again', T, async (t) => {
  const { home, env } = setup(t, { FAKE_FRAMES_END: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  const before = readFileSync(json(ok(await twin(['screenshot', 'droid', '--json'], { env }))).path)
  const log = join(home, 'twins', 'droid', 'vm', 'run.log')
  await until(() => readFileSync(log, 'utf8').includes('frames: the stream ended; opened again'), 5000, 'the new call')
  ok(await twin(['click', 'droid', '10', '20', '--space', 'screen', '--json'], { env }))
  ok(await twin(['wait', 'droid', '--idle', '300', '--json'], { env }))
  const after = json(ok(await twin(['screenshot', 'droid', '--json'], { env })))
  assert.notDeepEqual(readFileSync(after.path), before, 'the picture after the click is shown')
})

// The fake emulator's process, and whether it runs.
const emulator = (fake) => JSON.parse(readFileSync(join(fake.state, 'emulator.json'), 'utf8')).pid
function runs(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

test('android: an emulator whose runner died is ended by down, up and rm', T, async (t) => {
  const { home, fake, env } = setup(t)
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const left = async () => {
    ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
    const pid = emulator(fake)
    const runner = JSON.parse(readFileSync(join(home, 'twins', 'droid', 'vm', 'run.json'), 'utf8')).pid
    process.kill(runner, 'SIGKILL')
    await until(() => !runs(runner), 5000, 'the runner to die')
    assert.ok(runs(pid), 'the emulator outlives its runner')
    return pid
  }
  const ended = (pid, what) => until(() => !runs(pid), 5000, `${what} to end the emulator`)

  const first = await left()
  failsWith(await twin(['down', 'droid', '--suspend', '--json'], { env }), 'engine')
  assert.ok(runs(first), 'a state that cannot be saved is not thrown away')
  ok(await twin(['down', 'droid', '--json'], { env, timeout: 30000 }))
  await ended(first, 'down')

  const second = await left()
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  await ended(second, 'up')
  assert.ok(runs(emulator(fake)), 'the new one runs')
  ok(await twin(['down', 'droid', '--json'], { env, timeout: 30000 }))

  const third = await left()
  ok(await twin(['rm', 'droid', '--json'], { env, timeout: 30000 }))
  await ended(third, 'rm')
})

test('android: an up that fails after the emulator started leaves none running', T, async (t) => {
  const { fake, env } = setup(t, { FAKE_NO_TOKEN: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  assert.match(failsWith(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }), 'engine').message, /token/)
  await until(() => !runs(emulator(fake)), 5000, 'the emulator to end')
})

// An `up` whose caller gave up while the device boots: its runner goes on.
async function abandonedUp(t) {
  const { home, fake, env } = setup(t, { FAKE_HOLD_BOOT: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const up = startProcess(scope(t), BIN, ['up', 'droid', '--json'], { env })
  await until(() => existsSync(join(home, 'twins', 'droid', 'vm', 'emulator.pid')), 5000, 'the emulator to be noted')
  up.kill('SIGKILL')
  return {
    env,
    fake,
    boot: () => writeFileSync(join(fake.state, 'boot'), ''),
    starts: () => events(fake.state).filter((e) => e.emulator).length,
  }
}

test('android: up asked again while the twin still boots starts no second one', T, async (t) => {
  const { env, boot, starts } = await abandonedUp(t)
  const ups = [1, 2].map(() => twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  await sleep(500)
  boot()
  for (const r of await Promise.all(ups)) ok(r)
  assert.equal(starts(), 1, 'one emulator for three ups')
  assert.equal(json(ok(await twin(['show', 'droid', '--json'], { env }))).state, 'running')
})

test('android: down of a twin that still boots stops it once it has', T, async (t) => {
  const { env, fake, boot } = await abandonedUp(t)
  const down = twin(['down', 'droid', '--json'], { env, timeout: 30000 })
  await sleep(500)
  boot()
  ok(await down)
  assert.equal(json(ok(await twin(['show', 'droid', '--json'], { env }))).state, 'stopped')
  assert.ok(!runs(emulator(fake)), 'it does not come up after it was said to be down')
})

test('android: down --force ends a twin that still boots, and it starts again', T, async (t) => {
  const { home, fake, env } = setup(t, { FAKE_HOLD_BOOT: '1' })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  const up = twin(['up', 'droid', '--json'], { env, timeout: 30000 })
  await until(() => existsSync(join(home, 'twins', 'droid', 'vm', 'emulator.pid')) && existsSync(join(fake.state, 'emulator.json')), 5000, 'the emulator to start')
  const first = emulator(fake)
  ok(await twin(['down', 'droid', '--force', '--json'], { env, timeout: 30000 }))
  failsWith(await up, 'engine')
  await until(() => !runs(first), 5000, 'the emulator to end')
  writeFileSync(join(fake.state, 'boot'), '')
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
})
