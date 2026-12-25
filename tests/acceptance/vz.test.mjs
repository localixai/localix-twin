// T12, only what needs no virtual machine: the commands exist and fail cleanly without an image.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { failsWith, json, ok, scope, twin } from './lib/proc.mjs'

const T = { timeout: 30000 }

test('vz: create without --from is usage, exit 2', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['create', 'vm', '--json'], { home }), 'usage', 2)
})

test('vz: create from a folder that is no image fails cleanly and records nothing', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const empty = s.tmp('image-')
  failsWith(await twin(['create', 'vm', '--from', empty, '--json'], { home }), ['unsupported', 'engine'], 1)
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [], 'no twin recorded')
})

test('vz: up and down of a missing twin are not_found, exit 3', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['up', 'ghost', '--json'], { home }), 'not_found', 3)
  failsWith(await twin(['down', 'ghost', '--json'], { home }), 'not_found', 3)
})

// An image as `image install` leaves one, with empty disks: enough to clone, never to boot.
function fakeImage(home, name, display = { width: 1920, height: 1200, ppi: 144 }) {
  const dir = join(home, 'images', name)
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, 'disk.img'), '')
  writeFileSync(join(dir, 'aux.img'), '')
  writeFileSync(join(dir, 'vm.json'), JSON.stringify({ version: 1, os: 'macos', cpus: 4, memoryMib: 4096, display, hardwareModel: 'aHc=', machineId: 'aWQ=', mac: '02:00:00:00:00:01' }))
}

test('vz: create --display sets the clone\'s display, at 254 ppi unless @ppi says', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['create', 'a', '--from', 'img', '--display', '3024x1964', '--json'], { home }))
  assert.deepEqual(json(ok(await twin(['show', 'a', '--json'], { home }))).machine.display, { width: 3024, height: 1964, ppi: 254 })
  ok(await twin(['create', 'b', '--from', 'img', '--display', '2048x1280@220', '--json'], { home }))
  assert.deepEqual(json(ok(await twin(['show', 'b', '--json'], { home }))).machine.display, { width: 2048, height: 1280, ppi: 220 })
  ok(await twin(['create', 'c', '--from', 'img', '--json'], { home }))
  assert.deepEqual(json(ok(await twin(['show', 'c', '--json'], { home }))).machine.display, { width: 1920, height: 1200, ppi: 144 }, 'the source\'s without --display')
})

test('vz: a stopped twin cloned with --display gets the new display', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['create', 'a', '--from', 'img', '--json'], { home }))
  ok(await twin(['create', 'b', '--from', 'a', '--display', '3024x1964', '--json'], { home }))
  assert.deepEqual(json(ok(await twin(['show', 'b', '--json'], { home }))).machine.display, { width: 3024, height: 1964, ppi: 254 })
})

test('vz: image make --display, and image list shows each image\'s display', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['image', 'make', 'big', '--from', 'img', '--display', '3024x1964', '--json'], { home }))
  const list = json(ok(await twin(['image', 'list', '--json'], { home })))
  assert.deepEqual(list.find((i) => i.name === 'big').display, { width: 3024, height: 1964, ppi: 254 })
  assert.match(ok(await twin(['image', 'list'], { home })).stdout, /big .*display 3024x1964 at 254 ppi/)
})

test('vz: a malformed or zero --display is usage, exit 2, and records nothing', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  for (const bad of ['3024', '0x100', '100x100@0', 'wide']) {
    failsWith(await twin(['create', 'a', '--from', 'img', '--display', bad, '--json'], { home }), 'usage', 2)
  }
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [], 'no twin recorded')
})

// T43, what needs no virtual machine: the arguments, and a source that is no install leaves nothing.
test('vz: image prepare without --from is usage; a missing source not_found; an existing name exists', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['image', 'prepare', 'ready', '--json'], { home }), 'usage', 2)
  failsWith(await twin(['image', 'prepare', 'ready', '--from', 'ghost', '--json'], { home }), 'not_found', 3)
  fakeImage(home, 'img')
  failsWith(await twin(['image', 'prepare', 'img', '--from', 'img', '--json'], { home }), 'exists', 1)
  failsWith(await twin(['image', 'prepare', 'ready', '--from', 'img', '--display', 'wide', '--json'], { home }), 'usage', 2)
  for (const gone of ['--dev', '--lean']) {
    failsWith(await twin(['image', 'prepare', 'ready', '--from', 'img', gone, '--json'], { home }), 'usage', 2)
  }
})

// T12: install refuses a name in use before it downloads anything, ready or bare.
test('vz: image install of an existing name is exists, with and without --bare, and changes nothing', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'tahoe')
  failsWith(await twin(['image', 'install', 'tahoe', '--json'], { home }), 'exists', 1)
  failsWith(await twin(['image', 'install', 'tahoe', '--bare', '--json'], { home }), 'exists', 1)
  assert.deepEqual(json(ok(await twin(['image', 'list', '--json'], { home }))).map((i) => i.name), ['tahoe'])
})

test('vz: image prepare of a disk that holds no macOS fails and leaves no image and no twin', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  failsWith(await twin(['image', 'prepare', 'ready', '--from', 'img', '--json'], { home }), 'engine', 1)
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [], 'no twin left')
  assert.deepEqual(json(ok(await twin(['image', 'list', '--json'], { home }))).map((i) => i.name), ['img'], 'no image made')
})

test('vz: image warm of a missing image is not_found, of a Linux one unsupported; nothing is left', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['image', 'warm', 'ghost', '--json'], { home }), 'not_found', 3)
  const dir = join(home, 'images', 'lin')
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, 'disk.img'), '')
  writeFileSync(join(dir, 'vm.json'), JSON.stringify({ version: 1, os: 'linux', cpus: 4, memoryMib: 4096, display: { width: 1280, height: 800, ppi: 96 }, mac: '02:00:00:00:00:02' }))
  failsWith(await twin(['image', 'warm', 'lin', '--json'], { home }), 'unsupported', 1)
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [], 'no twin left')
})

test('vz: up --share of a suspended twin is refused and keeps its saved state', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['create', 'a', '--from', 'img', '--json'], { home }))
  const state = join(home, 'twins', 'a', 'vm', 'state.vzvmsave')
  writeFileSync(state, 'saved')
  failsWith(await twin(['up', 'a', '--share', `x=${home}`, '--json'], { home }), 'engine', 1)
  assert.ok(existsSync(state), 'the saved state is kept')
})

test('vz: a suspended twin is no source of a clone or an image, and keeps its saved state', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['create', 'work', '--from', 'img', '--json'], { home }))
  const state = join(home, 'twins', 'work', 'vm', 'state.vzvmsave')
  writeFileSync(state, 'saved')
  const r = await twin(['create', 'copy', '--from', 'work', '--json'], { home })
  failsWith(r, 'engine', 1)
  assert.match(r.stdout, /suspended/)
  failsWith(await twin(['image', 'make', 'ready', '--from', 'work', '--json'], { home }), 'engine', 1)
  assert.ok(existsSync(state), 'the saved state is kept')
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))).map((x) => x.name), ['work'], 'no twin recorded')
  assert.deepEqual(json(ok(await twin(['image', 'list', '--json'], { home }))).map((i) => i.name), ['img'], 'no image made')
})

test('vz: a twin with a record and no bundle, as a cut create or rm leaves it, can be removed', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['create', 'box', '--from', 'img', '--json'], { home }))
  rmSync(join(home, 'twins', 'box', 'vm'), { recursive: true })
  ok(await twin(['down', 'box', '--json'], { home }))
  ok(await twin(['rm', 'box', '--json'], { home }))
  assert.ok(!existsSync(join(home, 'twins', 'box')))
})

test('vz: a record left by a dead runner, its number another program\'s by now, runs nothing', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'img')
  ok(await twin(['create', 'box', '--from', 'img', '--json'], { home }))
  const run = join(home, 'twins', 'box', 'vm', 'run.json')
  const stale = () => writeFileSync(run, JSON.stringify({ pid: process.pid, screen: 'vnc://127.0.0.1:1', agent: 'unix:/none', suspendable: true }))
  stale()
  assert.equal(json(ok(await twin(['show', 'box', '--json'], { home }))).state, 'stopped')
  ok(await twin(['down', 'box', '--json'], { home }))
  ok(await twin(['down', 'box', '--force', '--json'], { home }))
  stale()
  ok(await twin(['rm', 'box', '--json'], { home }))
})
