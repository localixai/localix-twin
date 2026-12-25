// T68: a running twin's screen live on standard output, on the stand-in Android SDK
// (lib/fake-android.mjs), whose screen changes with each input. The pictures are this Mac's own
// encoder's, so the cases that need one run on macOS alone.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { BIN, attach, closedPort, ok, scope, sleep, twin, until } from './lib/proc.mjs'
import { startAndroid } from './lib/fake-android.mjs'
import { startView } from './lib/view.mjs'

const T = { timeout: 60000 }
const MAC = { ...T, skip: process.platform === 'darwin' ? false : 'the encoder is a Mac\'s' }

const events = (state) => readFileSync(join(state, 'events.jsonl'), 'utf8').trim().split('\n').map((l) => JSON.parse(l))

// Nothing but the stream ever goes to standard output, so a failure is on standard error alone.
function refuses(r, exit, why) {
  assert.equal(r.code, exit, r.stderr)
  assert.equal(r.stdout, '')
  assert.match(r.stderr, why)
}

test('T68: view starts nothing and says why on standard error alone', T, async (t) => {
  const s = scope(t)
  const { home, env } = startAndroid(s, BIN)
  refuses(await twin(['view', 'nobody', '--json'], { env }), 3, /not_found/)
  await attach(home, 'theirs', `vnc://:secret@127.0.0.1:${await closedPort()}`)
  const theirs = await twin(['view', 'theirs'], { env })
  refuses(theirs, 1, /unsupported/)
  assert.ok(!theirs.stderr.includes('secret'))
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  refuses(await twin(['view', 'droid'], { env }), 1, /engine: droid does not run/)
})

async function begin(t, extra = {}) {
  const s = scope(t)
  const { home, fake, env } = startAndroid(s, BIN, { FAKE_SCREEN: '320x240', ...extra })
  ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
  ok(await twin(['up', 'droid', '--json'], { env, timeout: 30000 }))
  return { s, home, fake, env }
}

test('T68: a config, a key picture, then one picture for each change and nothing for none', MAC, async (t) => {
  const { s, home, fake, env } = await begin(t)
  assert.equal(statSync(join(home, 'twins', 'droid', 'vm', 'view.sock')).mode & 0o777, 0o600)
  const v = startView(s, 'droid', env)
  const config = await v.next()
  assert.match(config.codec, /^avc1\.64[0-9a-f]{4}$/)
  assert.deepEqual([config.type, config.width, config.height, config.os, config.name], [1, 320, 240, 'android', 'droid'])
  assert.deepEqual([config.screen.width, config.screen.height], [320, 240])
  assert.equal(Buffer.from(config.description, 'base64')[0], 1, 'an avcC record')
  const key = await v.next()
  assert.deepEqual([key.type, key.number], [2, 1])
  assert.ok(Math.abs(Date.now() - key.made) < 30000, `made ${key.made}`)
  v.say(17, { number: 1 })
  await sleep(500)
  assert.equal(v.waiting(), 0, 'a still screen sends nothing')

  // The device takes the finger and shows something new, and that is the next picture.
  v.say(21, { id: 0, phase: 'down', x: 0.5, y: 0.5 })
  const delta = await v.next()
  assert.deepEqual([delta.type, delta.number], [3, 2])
  assert.deepEqual(events(fake.state).find((e) => e.touch).touch, { x: 160, y: 120, down: true })

  // Two are out at most: of many changes one more comes, then none until they are drawn.
  for (let i = 0; i < 6; i++) v.say(21, { id: 0, phase: 'move', x: i / 10, y: 0.5 })
  assert.equal((await v.next()).number, 3)
  await sleep(500)
  assert.equal(v.waiting(), 0, 'the newest waits')
  v.say(17, { number: 3 })
  assert.equal((await v.next()).number, 4)
  await sleep(300)
  assert.equal(v.waiting(), 0, 'and it is one')

  // The memory it shares is this user's alone, and goes with the viewer; so does what it held.
  const memory = events(fake.state).find((e) => e.shared)
  assert.equal(memory.mode, 0o600)
  v.child.stdin.end()
  assert.equal(await v.ended(), 0)
  await until(() => !existsSync(memory.shared), 5000, 'the shared memory to go')
  await until(() => events(fake.state).some((e) => e.shared === 'over'), 5000, 'the emulator to be let go')
  await until(() => events(fake.state).filter((e) => e.touch).at(-1).touch.down === false, 5000, 'the finger to lift')
})

test('T68: a paused viewer costs nothing and comes back to a key picture; another size is another config', MAC, async (t) => {
  const { s, fake, env } = await begin(t)
  const v = startView(s, 'droid', env)
  await v.next()
  await v.next()
  v.say(18)
  await until(() => events(fake.state).some((e) => e.shared === 'over'), 5000, 'the emulator to be let go')
  ok(await twin(['click', 'droid', '10', '20', '--space', 'screen', '--json'], { env }))
  await sleep(300)
  assert.equal(v.waiting(), 0)
  v.say(19)
  assert.equal((await v.next()).type, 2)
  v.say(17, { number: 1000 })
  v.say(16, { width: 160, height: 1000 })
  const config = await v.next()
  assert.deepEqual([config.type, config.width, config.height, config.screen.width], [1, 160, 120, 320])
  assert.equal((await v.next()).type, 2)
})

test('T68: text no key types is pasted, and what the device does not take is refused', MAC, async (t) => {
  const { s, fake, env } = await begin(t)
  const v = startView(s, 'droid', env)
  await v.next()
  await v.next()
  v.say(24, { text: 'при' })
  await until(() => events(fake.state).some((e) => e.key === 'v' && e.up), 5000, 'the paste')
  assert.equal(events(fake.state).find((e) => e.asked === 'setClipboard').text, 'при')
  v.say(25, { name: 'home' })
  await until(() => events(fake.state).some((e) => e.key === 'GoHome' && e.up), 5000, 'the button')
  v.say(17, { number: 1000 })
  v.say(23, { down: true, code: 'Lang1', key: 'Unidentified' })
  v.say(99, { from: 'a later version' })
  let said
  do said = await v.next()
  while (said.type !== 4)
  assert.equal(said.kind, 'refused')
})

test('T68: the view ends with the twin, saying so', MAC, async (t) => {
  const { s, fake, env } = await begin(t)
  const v = startView(s, 'droid', env)
  await v.next()
  await v.next()
  ok(await twin(['down', 'droid', '--json'], { env, timeout: 30000 }))
  assert.equal((await v.next()).kind, 'ended')
  assert.equal(await v.ended(), 0)
  assert.ok(!existsSync(events(fake.state).find((e) => e.shared).shared), 'and leaves no shared memory behind')
})
