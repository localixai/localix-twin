// T9: one frame as PNG, its size, scale and region; screen errors (unreachable, auth).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, realpathSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { assertPixels, decodePng } from './lib/png.mjs'
import { blocks, gradient, startRfb } from './lib/rfb.mjs'

const T = { timeout: 30000 }

async function screen(t, options) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb(options)
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url())
  return { s, home, rfb }
}

async function shot(home, ...flags) {
  const r = ok(await twin(['screenshot', 'demo', ...flags, '--json'], { home }))
  const out = json(r)
  return { out, img: decodePng(readFileSync(out.path)) }
}

// Samples a scaled shot at points far from any block edge.
function assertBlocks(img, pattern, { scale, rx = 0, ry = 0 }) {
  let checked = 0
  assertPixels(img, (x, y) => {
    if (x % 7 !== 3 || y % 7 !== 3) return null
    const sx = rx + (x + 0.5) / scale
    const sy = ry + (y + 0.5) / scale
    if (pattern.edgeDistance(sx, sy) < 10 / scale + 2) return null
    checked++
    return pattern(Math.floor(sx), Math.floor(sy))
  }, { tolerance: 12, label: 'block colours' })
  assert.ok(checked > 20, 'enough sample points')
}

test('screenshot: --json gives path, width, height, screenWidth, screenHeight, scale and ms', T, async (t) => {
  const { home } = await screen(t, { width: 800, height: 600 })
  const { out } = await shot(home)
  assert.equal(typeof out.path, 'string')
  assert.ok(existsSync(out.path), 'the file exists')
  assert.equal(out.width, 800)
  assert.equal(out.height, 600)
  assert.equal(out.screenWidth, 800)
  assert.equal(out.screenHeight, 600)
  assert.equal(out.scale, 1)
  assert.equal(typeof out.ms, 'number')
  assert.ok(out.ms >= 0)
})

test('screenshot: the pixels are the screen\'s, exactly, at scale 1', T, async (t) => {
  const pattern = gradient(3)
  const { home } = await screen(t, { width: 640, height: 480, pattern })
  const { img } = await shot(home)
  assert.equal(img.width, 640)
  assert.equal(img.height, 480)
  assertPixels(img, pattern)
})

test('screenshot: -o writes the PNG to the given file', T, async (t) => {
  const { s, home } = await screen(t, { width: 320, height: 240 })
  const file = join(s.tmp(), 'frame.png')
  const r = ok(await twin(['screenshot', 'demo', '-o', file, '--json'], { home }))
  const out = json(r)
  assert.ok(existsSync(file), 'the file was written')
  assert.equal(realpathSync(out.path), realpathSync(file))
  const img = decodePng(readFileSync(file))
  assert.deepEqual([img.width, img.height], [320, 240])
})

test('screenshot: without -o the PNG goes into the twin\'s directory', T, async (t) => {
  const { home } = await screen(t, { width: 320, height: 240 })
  const { out, img } = await shot(home)
  const dir = realpathSync(join(home, 'twins', 'demo'))
  assert.ok(realpathSync(out.path).startsWith(`${dir}/`), `${out.path} is inside ${dir}`)
  assert.deepEqual([img.width, img.height], [320, 240])
})

test('screenshot: without --json the path is printed', T, async (t) => {
  const { home } = await screen(t, { width: 320, height: 240 })
  const r = ok(await twin(['screenshot', 'demo'], { home }))
  const path = r.stdout.trim().split('\n').pop().trim()
  assert.ok(existsSync(path), `printed path ${JSON.stringify(path)} exists`)
  decodePng(readFileSync(path))
})

test('screenshot: the default --max is 1568 (2048x1536 becomes 1568x1176)', T, async (t) => {
  const pattern = blocks(2048, 1536, 4)
  const { home } = await screen(t, { width: 2048, height: 1536, pattern })
  const { out, img } = await shot(home)
  assert.deepEqual([out.width, out.height, img.width, img.height], [1568, 1176, 1568, 1176])
  assert.deepEqual([out.screenWidth, out.screenHeight], [2048, 1536])
  assert.ok(Math.abs(out.scale - 0.765625) < 1e-6, `scale ${out.scale}`)
  assertBlocks(img, pattern, { scale: 0.765625 })
})

test('screenshot: --max n scales the longer side to n', T, async (t) => {
  const pattern = blocks(800, 600, 4)
  const { home } = await screen(t, { width: 800, height: 600, pattern })
  const { out, img } = await shot(home, '--max', '400')
  assert.deepEqual([img.width, img.height, out.width, out.height], [400, 300, 400, 300])
  assert.equal(out.scale, 0.5)
  assertBlocks(img, pattern, { scale: 0.5 })
})

test('screenshot: a screen smaller than --max is not scaled up', T, async (t) => {
  const { home } = await screen(t, { width: 400, height: 300 })
  const { out, img } = await shot(home, '--max', '1000')
  assert.deepEqual([img.width, img.height], [400, 300])
  assert.equal(out.scale, 1)
})

test('screenshot: --scale wins over --max', T, async (t) => {
  const pattern = blocks(800, 600, 4)
  const { home } = await screen(t, { width: 800, height: 600, pattern })
  const { out, img } = await shot(home, '--scale', '0.25', '--max', '700')
  assert.deepEqual([img.width, img.height], [200, 150])
  assert.equal(out.scale, 0.25)
  assertBlocks(img, pattern, { scale: 0.25 })
})

test('screenshot: --region is cut in screen pixels', T, async (t) => {
  const pattern = gradient(5)
  const { home } = await screen(t, { width: 800, height: 600, pattern })
  const { out, img } = await shot(home, '--region', '100,50,200,120')
  assert.deepEqual([img.width, img.height, out.width, out.height], [200, 120, 200, 120])
  assert.deepEqual([out.screenWidth, out.screenHeight], [800, 600])
  assertPixels(img, (x, y) => pattern(x + 100, y + 50))
})

test('screenshot: --region is cut before scaling', T, async (t) => {
  const pattern = blocks(1600, 1200, 4)
  const { home } = await screen(t, { width: 1600, height: 1200, pattern })
  const { out, img } = await shot(home, '--region', '200,100,800,600', '--scale', '0.5')
  assert.deepEqual([img.width, img.height], [400, 300])
  assert.equal(out.scale, 0.5)
  assertBlocks(img, pattern, { scale: 0.5, rx: 200, ry: 100 })
})

test('screenshot: --region is read in the last full shot\'s pixels and answered in screen pixels', T, async (t) => {
  const pattern = gradient(5)
  const { home } = await screen(t, { width: 800, height: 600, pattern })
  ok(await twin(['screenshot', 'demo', '--max', '400', '--json'], { home }))
  const { out, img } = await shot(home, '--region', '50,25,100,60', '--scale', '1')
  assert.deepEqual(out.region, { x: 100, y: 50, w: 200, h: 120 })
  assert.deepEqual([img.width, img.height], [200, 120])
  assertPixels(img, (x, y) => pattern(x + 100, y + 50))
})

test('screenshot: --region with --space screen is in screen pixels whatever the last shot', T, async (t) => {
  const pattern = gradient(5)
  const { home } = await screen(t, { width: 800, height: 600, pattern })
  ok(await twin(['screenshot', 'demo', '--max', '400', '--json'], { home }))
  const { out, img } = await shot(home, '--region', '100,50,200,120', '--space', 'screen')
  assert.deepEqual(out.region, { x: 100, y: 50, w: 200, h: 120 })
  assertPixels(img, (x, y) => pattern(x + 100, y + 50))
})

test('screenshot: a screen that does not answer is unreachable, exit 1', T, async (t) => {
  const home = scope(t).tmp()
  const port = await closedPort()
  await attach(home, 'demo', `vnc://:secret@127.0.0.1:${port}`)
  failsWith(await twin(['screenshot', 'demo', '--json'], { home }), 'unreachable', 1)
})

test('screenshot: a wrong password is auth, exit 1', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ password: 'secret' })
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url('wrong'))
  failsWith(await twin(['screenshot', 'demo', '--json'], { home }), 'auth', 1)
})

test('screenshot: a screen without a password (security None) is read', T, async (t) => {
  const pattern = gradient(9)
  const { home } = await screen(t, { width: 256, height: 128, password: null, pattern })
  const { img } = await shot(home)
  assertPixels(img, pattern)
})
