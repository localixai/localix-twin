// T46 move and glides, T47 paced typing, T48 do: what reaches the screen, and when.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { attach, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { pointerPresses, startRfb } from './lib/rfb.mjs'
import { assertTyped } from './lib/keys.mjs'
import { images, startMcp, texts } from './lib/mcp.mjs'

const T = { timeout: 30000 }
const LEFT = 1

async function screen(t) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 800, height: 600 })
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url())
  const run = async (args, type, input) => {
    const before = rfb.conns.length
    const r = await twin([...args, '--json'], { home, input })
    ok(r)
    await rfb.allClosed()
    return { out: json(r), ev: rfb.conns.slice(before).flatMap((c) => c.messages.filter((m) => m.type === type)) }
  }
  return { home, run }
}

test('move: without --glide the pointer goes at once, with no button', T, async (t) => {
  const { run } = await screen(t)
  const { out, ev } = await run(['move', 'demo', '100', '200', '--space', 'screen'], 'pointer')
  assert.deepEqual(ev.map((e) => [e.mask, e.x, e.y]), [[0, 100, 200]])
  assert.deepEqual([out.x, out.y], [100, 200])
})

test('move --glide: from the last point, eased, a frame apart, arriving on time', T, async (t) => {
  const { run } = await screen(t)
  await run(['move', 'demo', '100', '100', '--space', 'screen'], 'pointer')
  const { out, ev } = await run(['move', 'demo', '700', '500', '--glide', '500', '--space', 'screen'], 'pointer')
  assert.equal(ev.length, 30, '500 ms at 60 Hz')
  assert.deepEqual([ev.at(-1).x, ev.at(-1).y], [700, 500], 'ends at the point')
  assert.ok(ev.every((e) => e.mask === 0), 'no button')
  const steps = ev.slice(1).map((e, i) => e.x - ev[i].x)
  const mid = steps[Math.floor(steps.length / 2)]
  assert.ok(ev[0].x - 100 < mid && steps.at(-1) < mid, `eased: ${steps}`)
  const span = ev.at(-1).at - ev[0].at
  assert.ok(span > 400 && span < 900, `the glide takes about 500 ms, took ${span}`)
  assert.ok(out.ms >= 450, `answers its time: ${out.ms}`)
})

test('move --glide: the first glide on a twin starts at the screen centre', T, async (t) => {
  const { run } = await screen(t)
  const { ev } = await run(['move', 'demo', '400', '0', '--glide', '100', '--space', 'screen'], 'pointer')
  assert.equal(ev[0].x, 400)
  assert.ok(ev[0].y < 300 && ev[0].y > 200, `starts near the centre: ${JSON.stringify(ev[0])}`)
})

test('click --glide: glides there with no button, then clicks once at the point', T, async (t) => {
  const { run } = await screen(t)
  await run(['move', 'demo', '10', '10', '--space', 'screen'], 'pointer')
  const { ev } = await run(['click', 'demo', '300', '200', '--glide', '200', '--space', 'screen'], 'pointer')
  const { presses, releases, lastMask } = pointerPresses(ev, LEFT)
  assert.deepEqual(presses, [{ x: 300, y: 200 }])
  assert.deepEqual(releases, [{ x: 300, y: 200 }])
  assert.equal(lastMask, 0)
  assert.ok(ev.filter((e) => e.mask === 0).length >= 12, 'moves before the press')
})

test('drag --glide: the button is held all the way from start to end', T, async (t) => {
  const { run } = await screen(t)
  const { ev } = await run(['drag', 'demo', '100', '100', '500', '400', '--glide', '200', '--space', 'screen'], 'pointer')
  const { presses, releases } = pointerPresses(ev, LEFT)
  assert.deepEqual(presses, [{ x: 100, y: 100 }])
  assert.deepEqual(releases, [{ x: 500, y: 400 }])
  const held = ev.filter((e) => e.mask === LEFT)
  assert.ok(held.length >= 12, `moves with the button held: ${held.length}`)
})

test('type --cps: the same keys, spread over about the time the rate gives', T, async (t) => {
  const { run } = await screen(t)
  const { out, ev } = await run(['type', 'demo', 'Hello, World', '--cps', '20'], 'key')
  assertTyped(ev, 'Hello, World')
  const span = ev.at(-1).at - ev[0].at
  assert.ok(span > 400 && span < 1200, `12 characters at 20 cps take about 600 ms, took ${span}`)
  assert.equal(out.typed, 12)
})

test('type --cps: a rate out of range is usage', T, async (t) => {
  const { home } = await screen(t)
  failsWith(await twin(['type', 'demo', 'x', '--cps', '0', '--json'], { home }), 'usage', 2)
})

test('do: runs the steps in order in one session and answers each', T, async (t) => {
  const { run } = await screen(t)
  const steps = JSON.stringify([
    { move: [50, 60], space: 'screen' },
    { click: [70, 80], space: 'screen' },
    { type: 'ab' },
    { key: 'return' },
    { pause: 50 },
  ])
  const { out, ev } = await run(['do', 'demo', '-'], 'pointer', steps)
  assert.deepEqual(out.steps.map((s) => s.step), [0, 1, 2, 3, 4])
  assert.deepEqual(pointerPresses(ev, LEFT).presses, [{ x: 70, y: 80 }])
  assert.ok(typeof out.ms === 'number')
})

test('do: a wrong step is usage before anything reaches the screen', T, async (t) => {
  const { home } = await screen(t)
  const bad = JSON.stringify([{ move: [1, 2], space: 'screen' }, { fly: true }])
  const r = await twin(['do', 'demo', '-', '--json'], { home, input: bad })
  failsWith(r, 'usage', 2)
  assert.match(json(r).error.message, /step 1/)
})

test('MCP: twin_move and twin_do are listed; twin_do answers its steps and the last screenshot', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 800, height: 600 })
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url())
  const mcp = startMcp(s, home)
  await mcp.init()
  const list = await mcp.request('tools/list', {})
  const names = list.result.tools.map((x) => x.name)
  for (const n of ['twin_move', 'twin_do']) assert.ok(names.includes(n), `${n} is listed`)
  const moved = await mcp.callOk('twin_move', { name: 'demo', x: 20, y: 30, glide: 50, space: 'screen' })
  assert.match(texts(moved), /moved to screen 20,30/)
  const done = await mcp.callOk('twin_do', {
    name: 'demo',
    steps: [{ click: [40, 50], glide: 50, space: 'screen' }, { type: 'ok', cps: 50 }, { screenshot: { max: 400 } }],
  })
  assert.deepEqual(JSON.parse(texts(done)).steps.map((x) => x.step), [0, 1, 2])
  assert.equal(images(done).length, 1, 'the last screenshot comes back')
})
