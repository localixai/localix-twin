// T12, T54, T55: making an image, cut or asked for twice. No machine runs and nothing is downloaded:
// curl is sent to a proxy of the test's own, which holds its connection, so a making stands where a
// person's Ctrl-C or a second command would meet it.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, truncateSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:net'
import { join } from 'node:path'
import { BIN, failsWith, json, ok, scope, startProcess, twin, twinEnv, until } from './lib/proc.mjs'

const T = { timeout: 60000 }

// An image as an install leaves one, with empty disks: enough to clone, never to boot.
function fakeImage(home, name, os = 'linux') {
  const dir = join(home, 'images', name)
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, 'disk.img'), '')
  writeFileSync(join(dir, 'aux.img'), '')
  const mac = { hardwareModel: 'aHc=', machineId: 'aWQ=' }
  writeFileSync(join(dir, 'vm.json'), JSON.stringify({ version: 1, os, cpus: 4, memoryMib: 4096, display: { width: 1280, height: 800, ppi: 96 }, mac: '02:00:00:00:00:02', ...(os === 'macos' ? mac : {}) }))
}

// A proxy that takes every connection and answers none; `drop` ends those it holds.
async function holdingProxy(s) {
  const held = new Set()
  let count = 0
  const server = createServer((c) => {
    count += 1
    held.add(c)
    c.on('error', () => {})
    c.on('close', () => held.delete(c))
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const drop = () => held.forEach((c) => c.destroy())
  s.defer(() => {
    drop()
    server.close()
  })
  return { url: `http://127.0.0.1:${server.address().port}`, count: () => count, drop }
}

function making(s, home, proxy) {
  const agent = join(home, 'agent')
  writeFileSync(agent, '')
  const env = twinEnv(home, { https_proxy: proxy.url, no_proxy: '', TWIN_GUEST_LINUX: agent })
  return (name) => startProcess(s, BIN, ['create', name, '--os', 'linux', '--json'], { env })
}

test('image: a second create --os linux waits for the image the first one makes, and uses it', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const proxy = await holdingProxy(s)
  const create = making(s, home, proxy)
  const first = create('a')
  await until(() => proxy.count() === 1, 15000, 'the first download')
  const second = create('b')
  await until(() => second.errors().includes('waiting'), 15000, 'the second to wait')
  assert.equal(proxy.count(), 1, 'one download')
  // What the first would have put in place.
  fakeImage(home, 'ubuntu')
  const ended = new Promise((done) => second.on('close', done))
  proxy.drop()
  assert.equal(await ended, 0, second.output() + second.errors())
  assert.equal(JSON.parse(second.output()).from, 'ubuntu')
  await until(() => first.exitCode !== null, 15000, 'the first to end')
  assert.equal(proxy.count(), 1, 'still one download')
})

test('image: a download that outlives its killed twin is not written by a second one', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const proxy = await holdingProxy(s)
  const create = making(s, home, proxy)
  const first = create('a')
  await until(() => proxy.count() === 1, 15000, 'the first download')
  first.kill('SIGKILL')
  await until(() => first.signalCode !== null, 5000, 'the first to die')
  const second = create('b')
  await until(() => second.errors().includes('waiting'), 15000, 'the second to wait')
  assert.equal(proxy.count(), 1, 'one download')
  proxy.drop()
  await until(() => proxy.count() === 2, 15000, 'the second to download')
})

test('image: prepare goes on after one that was cut, and leaves nothing', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'mac', 'macos')
  ok(await twin(['create', 'ready-prepare', '--from', 'mac', '--json'], { home }))
  writeFileSync(join(home, 'twins', 'ready-prepare', 'on-the-way'), '')
  mkdirSync(join(home, 'images', '.installing-ready'))
  // The disk holds no macOS, so this one fails too, but at its own first step.
  failsWith(await twin(['image', 'prepare', 'ready', '--from', 'mac', '--json'], { home }), 'engine', 1)
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [], 'no twin left')
  assert.deepEqual(readdirSync(join(home, 'images')).filter((n) => !n.startsWith('.lock-')), ['mac'])
})

test('image: a person\'s own twin named like the work stays, and the failure names it', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'mac', 'macos')
  ok(await twin(['create', 'ready-prepare', '--from', 'mac', '--json'], { home }))
  const e = failsWith(await twin(['image', 'prepare', 'ready', '--from', 'mac', '--json'], { home }), 'exists', 1)
  assert.match(e.message, /twin rm ready-prepare/)
  assert.ok(existsSync(join(home, 'twins', 'ready-prepare', 'twin.json')))
})

test('image: install goes on from the bare image an earlier one left, and keeps a person\'s own', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, 'tahoe-bare', 'macos')
  // Its disk holds no macOS: preparing fails, with nothing installed or downloaded before it.
  const r = await twin(['image', 'install', 'tahoe', '--json'], { home })
  const e = failsWith(r, 'engine', 1)
  assert.match(r.stderr, /going on from tahoe-bare/)
  assert.match(e.message, /twin image prepare tahoe --from tahoe-bare/)
  assert.ok(existsSync(join(home, 'images', 'tahoe-bare', 'vm.json')))
})

test('image: an image half made is not listed and starts no twin', T, async (t) => {
  const home = scope(t).tmp()
  fakeImage(home, '.installing-tahoe', 'macos')
  assert.deepEqual(json(ok(await twin(['image', 'list', '--json'], { home }))), [])
  failsWith(await twin(['create', 'a', '--os', 'macos', '--json'], { home }), 'not_found', 3)
})

test('image: a bare image named with --from stays, though the ready one it was for is there', T, async (t) => {
  const home = scope(t).tmp()
  const bare = join(home, 'images', 'mac-bare')
  fakeImage(home, 'mac', 'macos')
  writeFileSync(join(home, 'images', '.lock-mac'), '')
  for (const args of [['image', 'make', 'other'], ['image', 'prepare', 'another']]) {
    fakeImage(home, 'mac-bare', 'macos')
    writeFileSync(join(bare, 'on-the-way'), '')
    const r = await twin([...args, '--from', 'mac-bare', '--json'], { home })
    // Its disk holds no macOS: preparing fails, but past the source.
    if (args[1] === 'make') ok(r)
    else failsWith(r, 'engine', 1)
    assert.ok(existsSync(join(bare, 'vm.json')), r.stderr)
    ok(await twin(['image', 'make', `after-${args[1]}`, '--from', 'mac', '--json'], { home }))
    assert.ok(existsSync(join(bare, 'vm.json')), 'nor does a later making remove it')
  }
})

test('image: install refuses a --disk or an --ipsw the bare image it would go on from does not have', T, async (t) => {
  const home = scope(t).tmp()
  for (const os of ['macos', 'linux']) {
    fakeImage(home, `${os}-bare`, os)
    truncateSync(join(home, 'images', `${os}-bare`, 'disk.img'), 64 * 2 ** 30)
    const e = failsWith(await twin(['image', 'install', os, '--os', os, '--disk', '200', '--json'], { home }), 'exists', 1)
    assert.match(e.message, /200 GiB.*twin image rm \w+-bare.*--disk/)
  }
  const install = (...more) => twin(['image', 'install', 'macos', ...more, '--json'], { home })
  const e = failsWith(await install('--ipsw', '/other.ipsw'), 'exists', 1)
  assert.match(e.message, /other\.ipsw.*twin image rm macos-bare.*--ipsw/)
  // What it does have is no reason to refuse: the same command again goes on.
  writeFileSync(join(home, 'images', 'macos-bare', 'on-the-way'), '/mine.ipsw')
  const r = await install('--ipsw', '/mine.ipsw', '--disk', '64')
  failsWith(r, 'engine', 1)
  assert.match(r.stderr, /going on from macos-bare/)
})
