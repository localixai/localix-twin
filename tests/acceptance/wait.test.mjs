// T16: wait until the screen has not changed for --idle ms, or time out (exit 4).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { attach, failsWith, ok, scope, twin } from './lib/proc.mjs'
import { startRfb } from './lib/rfb.mjs'

const T = { timeout: 30000 }

async function screen(t, options = {}) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 320, height: 240, ...options })
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url())
  return { home, rfb }
}

test('wait: a still screen returns after --idle', T, async (t) => {
  const { home } = await screen(t)
  const r = ok(await twin(['wait', 'demo', '--idle', '300', '--json'], { home }))
  assert.ok(r.ms >= 300, `returned after ${r.ms} ms, before the idle time`)
  assert.ok(r.ms < 3000, `returned after ${r.ms} ms`)
})

test('wait: a screen that says its unchanged size again and again is still (QEMU)', T, async (t) => {
  const { home } = await screen(t, { sameSizeEvery: 100 })
  const r = ok(await twin(['wait', 'demo', '--idle', '300', '--timeout', '5000', '--json'], { home }))
  assert.ok(r.ms >= 300, `returned after ${r.ms} ms, before the idle time`)
  assert.ok(r.ms < 3000, `returned after ${r.ms} ms`)
})

test('wait: the default idle is 500 ms', T, async (t) => {
  const { home } = await screen(t)
  const r = ok(await twin(['wait', 'demo', '--json'], { home }))
  assert.ok(r.ms >= 500, `returned after ${r.ms} ms, before 500`)
  assert.ok(r.ms < 3500, `returned after ${r.ms} ms`)
})

test('wait: a screen that keeps changing times out, exit 4, code timeout', T, async (t) => {
  const { home } = await screen(t, { changes: { every: 100 } })
  const r = await twin(['wait', 'demo', '--idle', '400', '--timeout', '1500', '--json'], { home })
  failsWith(r, 'timeout', 4)
  assert.ok(r.ms >= 1480, `gave up after ${r.ms} ms, before the timeout`)
  assert.ok(r.ms < 5000, `gave up after ${r.ms} ms`)
})

test('wait: a screen that settles returns after its last change plus the idle time', T, async (t) => {
  const { home, rfb } = await screen(t, { changes: { every: 100, until: 1000 } })
  const t0 = performance.now()
  const r = ok(await twin(['wait', 'demo', '--idle', '500', '--timeout', '8000', '--json'], { home }))
  const end = t0 + r.ms
  assert.ok(rfb.lastChangeAt !== undefined, 'the screen changed')
  assert.ok(end - rfb.lastChangeAt >= 480, `returned ${Math.round(end - rfb.lastChangeAt)} ms after the last change, before the idle time`)
  assert.ok(r.ms >= 1200, `returned after ${r.ms} ms, while the screen was still changing`)
  assert.ok(r.ms < 5000, `returned after ${r.ms} ms`)
})

test('wait: waiting follows the screen\'s updates, not repeated full frames', T, async (t) => {
  const { home, rfb } = await screen(t, { changes: { every: 100, until: 800 } })
  ok(await twin(['wait', 'demo', '--idle', '400', '--timeout', '8000', '--json'], { home }))
  const full = rfb.messages('request').filter((m) => !m.incremental).length
  const incremental = rfb.messages('request').filter((m) => m.incremental).length
  assert.ok(full <= 1, `${full} full-frame requests`)
  assert.ok(incremental >= 3, `${incremental} incremental requests: the client asks for updates`)
})
