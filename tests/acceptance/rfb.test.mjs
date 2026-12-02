// T33, T34: what the RFB client announces, and how it keeps the framebuffer.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { attach, json, ok, scope, sleep, twin } from './lib/proc.mjs'
import { assertPixels, decodePng } from './lib/png.mjs'
import { ENC_CURSOR, ENC_DESKTOP_SIZE, ENC_EXT_DESKTOP_SIZE, ENC_RAW, gradient, startRfb } from './lib/rfb.mjs'
import { images, startMcp } from './lib/mcp.mjs'

const T = { timeout: 30000 }

async function screen(t, options) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb(options)
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url())
  return { s, home, rfb }
}

test('rfb: the client asks for 32-bit true colour', T, async (t) => {
  const { home, rfb } = await screen(t, { width: 200, height: 100 })
  ok(await twin(['screenshot', 'demo', '--json'], { home }))
  const formats = rfb.messages('setPixelFormat')
  assert.ok(formats.length >= 1, 'a SetPixelFormat was sent')
  const pf = formats.at(-1).format
  assert.equal(pf.bpp, 32)
  assert.equal(pf.trueColour, 1)
})

test('rfb: the client announces Raw, the cursor and the desktop-size pseudo-encodings', T, async (t) => {
  const { home, rfb } = await screen(t, { width: 200, height: 100 })
  ok(await twin(['screenshot', 'demo', '--json'], { home }))
  const sets = rfb.messages('setEncodings')
  assert.ok(sets.length >= 1, 'a SetEncodings was sent')
  const list = sets[0].encodings
  assert.ok(list.includes(ENC_RAW), `Raw in ${list}`)
  assert.ok(list.includes(ENC_CURSOR), `cursor (-239) in ${list}`)
  assert.ok(list.includes(ENC_DESKTOP_SIZE) || list.includes(ENC_EXT_DESKTOP_SIZE), `desktop size (-223 or -308) in ${list}`)
})

test('rfb: a server that drops clients without the cursor encoding still serves every command', T, async (t) => {
  const pattern = gradient(11)
  const { home, rfb } = await screen(t, { width: 300, height: 200, pattern, requireCursor: true })
  const { path } = json(ok(await twin(['screenshot', 'demo', '--json'], { home })))
  assertPixels(decodePng(readFileSync(path)), pattern)
  ok(await twin(['click', 'demo', '5', '5', '--space', 'screen', '--json'], { home }))
  ok(await twin(['key', 'demo', 'return', '--json'], { home }))
  await rfb.allClosed()
  assert.equal(rfb.conns.filter((c) => c.closedByServer).length, 0, 'no connection was dropped')
  for (const c of rfb.conns) {
    if (c.authOk) assert.ok(c.encodings.includes(ENC_CURSOR), `connection ${c.id} announced the cursor encoding: ${c.encodings}`)
  }
})

test('rfb: a frame in several rectangles with a cursor shape is assembled', T, async (t) => {
  const pattern = gradient(13)
  const { home } = await screen(t, { width: 500, height: 333, pattern, bands: 7, cursor: 24 })
  const { path } = json(ok(await twin(['screenshot', 'demo', '--json'], { home })))
  assertPixels(decodePng(readFileSync(path)), pattern)
})

test('rfb: a desktop-size change before the first frame is followed', T, async (t) => {
  const after = gradient(21)
  const { home } = await screen(t, { width: 800, height: 600, resizeOnFirstRequest: { width: 640, height: 400, pattern: after } })
  const { out, img } = await (async () => {
    const o = json(ok(await twin(['screenshot', 'demo', '--json'], { home })))
    return { out: o, img: decodePng(readFileSync(o.path)) }
  })()
  assert.deepEqual([out.screenWidth, out.screenHeight, img.width, img.height], [640, 400, 640, 400])
  assertPixels(img, after)
})

async function mcpShot(mcp, args = {}) {
  const res = await mcp.callOk('twin_screenshot', { name: 'demo', ...args })
  const [image] = images(res)
  assert.ok(image, 'an image item')
  return decodePng(Buffer.from(image.data, 'base64'))
}

test('rfb: a live session keeps its frame up to date from incremental updates', T, async (t) => {
  const pattern = gradient(1)
  const { s, home, rfb } = await screen(t, { width: 400, height: 300, pattern })
  const mcp = startMcp(s, home)
  await mcp.init()
  assertPixels(await mcpShot(mcp), pattern, { label: 'first frame' })
  const patch = () => [255, 0, 128]
  rfb.change(40, 30, 60, 50, patch)
  await sleep(400)
  const img = await mcpShot(mcp)
  assertPixels(img, (x, y) => (x >= 40 && x < 100 && y >= 30 && y < 80 ? [255, 0, 128] : pattern(x, y)), { label: 'after the update' })
})

test('rfb: a live session does not ask for a new full frame for its next screenshot', T, async (t) => {
  const pattern = gradient(2)
  const { s, home, rfb } = await screen(t, { width: 400, height: 300, pattern })
  const mcp = startMcp(s, home)
  await mcp.init()
  await mcpShot(mcp)
  rfb.change(0, 0, 10, 10, () => [1, 2, 3])
  await sleep(300)
  const before = rfb.messages('request').filter((m) => !m.incremental).length
  const conns = rfb.conns.length
  await mcpShot(mcp)
  await mcpShot(mcp)
  const after = rfb.messages('request').filter((m) => !m.incremental).length
  assert.equal(rfb.conns.length, conns, 'the session kept its connection')
  assert.equal(after, before, 'no non-incremental FramebufferUpdateRequest for the held frame')
})

test('rfb: a live session follows a desktop-size change', T, async (t) => {
  const { s, home, rfb } = await screen(t, { width: 400, height: 300 })
  const mcp = startMcp(s, home)
  await mcp.init()
  await mcpShot(mcp)
  const bigger = gradient(33)
  rfb.resize(640, 480, bigger)
  await sleep(500)
  const res = await mcp.callOk('twin_screenshot', { name: 'demo' })
  const img = decodePng(Buffer.from(images(res)[0].data, 'base64'))
  assert.deepEqual([img.width, img.height], [640, 480])
  assertPixels(img, bigger)
})
