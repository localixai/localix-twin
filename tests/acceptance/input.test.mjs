// T10 click, T11 type, T13 key, T14 scroll, T15 drag: what reaches the screen as RFB events.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { attach, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { gradient, pointerPresses, startRfb } from './lib/rfb.mjs'
import { KEYSYM, assertChord, assertTyped } from './lib/keys.mjs'

const T = { timeout: 30000 }
const LEFT = 1
const MIDDLE = 2
const RIGHT = 4
const WHEEL_UP = 8
const WHEEL_DOWN = 16
const WHEEL_LEFT = 32
const WHEEL_RIGHT = 64

async function screen(t, options = {}) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 800, height: 600, ...options })
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url())
  // Runs one command and returns the events of the connections it opened.
  const run = async (args, type) => {
    const before = rfb.conns.length
    ok(await twin([...args, '--json'], { home }))
    await rfb.allClosed()
    return rfb.conns.slice(before).flatMap((c) => c.messages.filter((m) => m.type === type))
  }
  return { s, home, rfb, run }
}

function assertClick(events, bit, x, y, times = 1) {
  const { presses, releases, lastMask } = pointerPresses(events, bit)
  assert.equal(presses.length, times, `${times} press(es) of button bit ${bit}: ${JSON.stringify(events)}`)
  assert.equal(releases.length, times, 'each press released')
  for (const p of [...presses, ...releases]) assert.deepEqual(p, { x, y }, `pressed and released at (${x},${y})`)
  assert.equal(lastMask, 0, 'no button left down')
}

test('click: --space screen presses and releases the left button at the point', T, async (t) => {
  const { run } = await screen(t)
  const ev = await run(['click', 'demo', '321', '123', '--space', 'screen'], 'pointer')
  assertClick(ev, LEFT, 321, 123)
  assert.equal(pointerPresses(ev, RIGHT).presses.length + pointerPresses(ev, MIDDLE).presses.length, 0, 'no other button')
})

test('click: --button right and middle press their own buttons', T, async (t) => {
  const { run } = await screen(t)
  const right = await run(['click', 'demo', '10', '20', '--button', 'right', '--space', 'screen'], 'pointer')
  assertClick(right, RIGHT, 10, 20)
  assert.equal(pointerPresses(right, LEFT).presses.length, 0)
  const middle = await run(['click', 'demo', '30', '40', '--button', 'middle', '--space', 'screen'], 'pointer')
  assertClick(middle, MIDDLE, 30, 40)
  assert.equal(pointerPresses(middle, LEFT).presses.length, 0)
})

test('click: --double clicks twice at the point', T, async (t) => {
  const { run } = await screen(t)
  assertClick(await run(['click', 'demo', '400', '300', '--double', '--space', 'screen'], 'pointer'), LEFT, 400, 300, 2)
})

test('click: the default space maps the last screenshot\'s pixels through its scale', T, async (t) => {
  const { run } = await screen(t)
  await run(['screenshot', 'demo', '--max', '400'], 'pointer')
  assertClick(await run(['click', 'demo', '100', '50'], 'pointer'), LEFT, 200, 100)
})

test('click: a region shot never becomes the click space; the last full shot stays it', T, async (t) => {
  const { run } = await screen(t)
  await run(['screenshot', 'demo', '--max', '400'], 'pointer')
  await run(['screenshot', 'demo', '--region', '10,20,100,50', '--scale', '0.5'], 'pointer')
  assertClick(await run(['click', 'demo', '100', '50'], 'pointer'), LEFT, 200, 100)
})

test('click: answers the screen pixel and the space it read the point in', T, async (t) => {
  const { home, rfb } = await screen(t)
  const before = json(ok(await twin(['click', 'demo', '30', '40', '--json'], { home })))
  assert.deepEqual(before, { x: 30, y: 40, space: 'screen' }, 'no shot yet: screen pixels')
  ok(await twin(['screenshot', 'demo', '--max', '400', '--json'], { home }))
  const after = json(ok(await twin(['click', 'demo', '30', '40', '--json'], { home })))
  assert.deepEqual(after, { x: 60, y: 80, space: 'shot' })
  await rfb.allClosed()
})

test('click: a last shot of a screen of another size is usage, exit 2, and presses nothing', T, async (t) => {
  const { home, rfb, run } = await screen(t)
  await run(['screenshot', 'demo', '--max', '400'], 'pointer')
  rfb.resize(1024, 768, gradient(2))
  const before = rfb.conns.length
  failsWith(await twin(['click', 'demo', '10', '10', '--json'], { home }), 'usage', 2)
  await rfb.allClosed()
  const presses = rfb.conns.slice(before).flatMap((c) => c.messages.filter((m) => m.type === 'pointer'))
  assert.deepEqual(presses, [], 'no pointer event sent')
  assertClick(await run(['click', 'demo', '10', '10', '--space', 'screen'], 'pointer'), LEFT, 10, 10)
})

test('type: lowercase, digits and unshifted punctuation are sent without Shift', T, async (t) => {
  const { run } = await screen(t)
  const text = "hello world 42-=[];',./`\\"
  assertTyped(await run(['type', 'demo', text], 'key'), text)
})

test('type: characters that need Shift on a US layout are sent with Shift held', T, async (t) => {
  const { run } = await screen(t)
  const text = 'Hello World!@#$%^&*()_+{}|:"<>?~'
  assertTyped(await run(['type', 'demo', text], 'key'), text)
})

// A Virtualization screen loses keys sent at once: they come one by one, and a click sent after
// the command returned comes after the last of them.
test('type: a Virtualization screen gets its keys spaced, and whole', T, async (t) => {
  const { run } = await screen(t, { name: 'Virtualization' })
  const text = 'abcdefghijklmnopqrstuvwxyz0123456789'
  const start = performance.now()
  assertTyped(await run(['type', 'demo', text], 'key'), text)
  const least = text.length * 2 * 2
  assert.ok(performance.now() - start >= least, `72 key events take at least ${least} ms`)
})

test('type: a newline is Return and a tab is Tab', T, async (t) => {
  const { run } = await screen(t)
  const text = 'a\tb\nc'
  assertTyped(await run(['type', 'demo', text], 'key'), text)
})

test('type: text an iPhone screen has no keys for is refused before the first key', T, async (t) => {
  const { home, rfb } = await screen(t, { name: 'twin ios' })
  const refused = async (args, input) => {
    const e = failsWith(await twin([...args, '--json'], { home, input }), 'unsupported')
    assert.ok(e.message.includes('\u044f'), e.message)
  }
  await refused(['type', 'demo', 'a\u044f'])
  await refused(['type', 'demo', 'a\u044f', '--cps', '50'])
  await refused(['do', 'demo', '-'], JSON.stringify([{ type: 'ok' }, { click: [1, 1], space: 'screen' }, { type: 'a\u044f' }]))
  await rfb.allClosed()
  assert.deepEqual([...rfb.messages('key'), ...rfb.messages('pointer')], [])
})

test('type: Unicode characters are sent as their keysyms', T, async (t) => {
  const { run } = await screen(t)
  const text = 'é ж✓'
  assertTyped(await run(['type', 'demo', text], 'key'), text, { 'ж': [0x1000436, 0x6d6], '✓': [0x1002713, 0xaf3] })
})

test('key: named keys send their keysyms', T, async (t) => {
  const { run } = await screen(t)
  for (const name of ['return', 'escape', 'tab', 'space', 'delete', 'up', 'f5']) {
    assertChord(await run(['key', 'demo', name], 'key'), KEYSYM[name], [])
  }
})

test('key: cmd+t holds Command around t', T, async (t) => {
  const { run } = await screen(t)
  assertChord(await run(['key', 'demo', 'cmd+t'], 'key'), [0x74], ['cmd'])
})

test('key: cmd+shift+4 holds Command and Shift around 4', T, async (t) => {
  const { run } = await screen(t)
  assertChord(await run(['key', 'demo', 'cmd+shift+4'], 'key'), [0x34, 0x24], ['cmd', 'shift'])
})

test('key: ctrl+c and alt+left; option is alt', T, async (t) => {
  const { run } = await screen(t)
  assertChord(await run(['key', 'demo', 'ctrl+c'], 'key'), [0x63], ['ctrl'])
  assertChord(await run(['key', 'demo', 'alt+left'], 'key'), [0xff51], ['alt'])
  assertChord(await run(['key', 'demo', 'option+left'], 'key'), [0xff51], ['alt'])
})

test('key: an unknown key name is usage, exit 2, and sends nothing', T, async (t) => {
  const { home, rfb } = await screen(t)
  failsWith(await twin(['key', 'demo', 'cmd+banana', '--json'], { home }), 'usage', 2)
  failsWith(await twin(['key', 'demo', 'hyper+t', '--json'], { home }), 'usage', 2)
  await rfb.allClosed()
  assert.deepEqual(rfb.messages('key'), [], 'no key events')
})

test('scroll: a positive dy scrolls down that many notches at the point', T, async (t) => {
  const { run } = await screen(t)
  await run(['screenshot', 'demo'], 'pointer')
  const ev = await run(['scroll', 'demo', '300', '200', '3'], 'pointer')
  const down = pointerPresses(ev, WHEEL_DOWN)
  assert.equal(down.presses.length, 3, `three wheel-down notches: ${JSON.stringify(ev)}`)
  for (const p of down.presses) assert.deepEqual(p, { x: 300, y: 200 })
  assert.equal(pointerPresses(ev, WHEEL_UP).presses.length, 0)
  assert.equal(pointerPresses(ev, LEFT).presses.length, 0, 'no click')
})

test('scroll: a negative dy scrolls up', T, async (t) => {
  const { run } = await screen(t)
  await run(['screenshot', 'demo'], 'pointer')
  const ev = await run(['scroll', 'demo', '50', '60', '-2'], 'pointer')
  const up = pointerPresses(ev, WHEEL_UP)
  assert.equal(up.presses.length, 2, `two wheel-up notches: ${JSON.stringify(ev)}`)
  for (const p of up.presses) assert.deepEqual(p, { x: 50, y: 60 })
  assert.equal(pointerPresses(ev, WHEEL_DOWN).presses.length, 0)
})

test('scroll: --dx scrolls sideways, positive to the right', T, async (t) => {
  const { run } = await screen(t)
  await run(['screenshot', 'demo'], 'pointer')
  const right = await run(['scroll', 'demo', '100', '100', '0', '--dx', '2'], 'pointer')
  assert.equal(pointerPresses(right, WHEEL_RIGHT).presses.length, 2, JSON.stringify(right))
  assert.equal(pointerPresses(right, WHEEL_UP).presses.length + pointerPresses(right, WHEEL_DOWN).presses.length, 0)
  const left = await run(['scroll', 'demo', '100', '100', '0', '--dx', '-1'], 'pointer')
  assert.equal(pointerPresses(left, WHEEL_LEFT).presses.length, 1, JSON.stringify(left))
})

test('drag: presses at the first point, moves, releases at the second', T, async (t) => {
  const { run } = await screen(t)
  await run(['screenshot', 'demo'], 'pointer')
  const ev = await run(['drag', 'demo', '100', '120', '500', '400'], 'pointer')
  const { presses, releases, lastMask } = pointerPresses(ev, LEFT)
  assert.equal(presses.length, 1, `one press: ${JSON.stringify(ev)}`)
  assert.deepEqual(presses[0], { x: 100, y: 120 })
  assert.equal(releases.length, 1)
  assert.deepEqual(releases[0], { x: 500, y: 400 })
  assert.equal(lastMask, 0)
  const pressIdx = ev.findIndex((e) => e.mask & LEFT)
  const held = ev.slice(pressIdx).filter((e) => e.mask & LEFT)
  assert.ok(held.some((e) => e.x === 500 && e.y === 400), 'the pointer moved to the second point with the button held')
})
