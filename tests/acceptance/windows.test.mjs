// T55, T57-T64: Windows on the `qemu` engine, as far as fakes reach: the request's checks, the
// catalog served from this Mac's loopback, the programs found on PATH, and a fake QEMU serving
// QMP for create, up and down. The install itself and a real guest are the end-to-end run's.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { failsWith, json, ok, scope, twin, twinEnv } from './lib/proc.mjs'
import { commands, fakeTools, fakeWindowsImage, serveCatalog, sha1, starts } from './lib/windows.mjs'

const T = { timeout: 60000 }

// The environment of an install or a start: fake programs, a local catalog, a stub agent and drivers.
function env(s, home, { tools = fakeTools(s), catalog } = {}) {
  const stub = join(s.tmp('stub-'), 'stub')
  writeFileSync(stub, 'stub')
  return twinEnv(home, {
    PATH: tools.path,
    FAKE_QEMU_LOG: tools.log,
    TWIN_GUEST_WINDOWS: stub,
    TWIN_VIRTIO_WIN: stub,
    ...(catalog ? { TWIN_WINDOWS_CATALOG: catalog } : {}),
  })
}

const cacheFiles = (home) => (existsSync(join(home, 'cache', 'windows')) ? readdirSync(join(home, 'cache', 'windows')) : [])

test('windows: attach --os windows records a windows twin (T5)', T, async (t) => {
  const home = scope(t).tmp()
  ok(await twin(['attach', 'w', '--screen', 'vnc://:pw@127.0.0.1:5999', '--os', 'windows', '--json'], { home }))
  assert.equal(json(ok(await twin(['show', 'w', '--json'], { home }))).os, 'windows')
})

test('windows: image install refuses a malformed --lang, --edition or --key as usage before asking anything (T58)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const server = await serveCatalog(s)
  const e = env(s, home, { catalog: server.url })
  // Each message says what is wrong with the value; a key is never echoed, it may be a real one.
  for (const [flag, value, says] of [['--lang', 'english', /--lang.*english/], ['--edition', 'ultimate', /--edition.*ultimate/], ['--key', 'ABCDE-FGHIJ', /--key.*five groups of five/]]) {
    const err = failsWith(await twin(['image', 'install', 'windows-11', '--os', 'windows', flag, value, '--json'], { env: e }), 'usage', 2)
    assert.match(err.message, says)
    assert.ok(flag !== '--key' || !err.message.includes(value), 'the key is not echoed')
  }
  assert.deepEqual(server.requests, [], 'the catalog was never asked')
})

test('windows: image install of an existing name is exists before anything is downloaded (T58)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  fakeWindowsImage(home, 'windows-11')
  const server = await serveCatalog(s)
  failsWith(await twin(['image', 'install', 'windows-11', '--os', 'windows', '--json'], { env: env(s, home, { catalog: server.url }) }), 'exists', 1)
  assert.deepEqual(server.requests, [])
})

test('windows: a catalog neither over https nor on this Mac\'s loopback is engine (T58)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const e = env(s, home, { catalog: 'http://catalog.invalid/products.cab' })
  failsWith(await twin(['image', 'install', 'windows-11', '--os', 'windows', '--json'], { env: e }), 'engine', 1)
  assert.deepEqual(json(ok(await twin(['image', 'list', '--json'], { env: e }))), [])
})

test('windows: with QEMU or wimlib missing and no brew, engine naming the brew install (T58)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const server = await serveCatalog(s)
  const e = env(s, home, { tools: fakeTools(s, { missing: true }), catalog: server.url })
  const err = failsWith(await twin(['image', 'install', 'windows-11', '--os', 'windows', '--json'], { env: e }), 'engine', 1)
  assert.match(err.message, /brew install qemu wimlib/)
})

test('windows: a language the catalog lacks is usage naming those it has; the ESD is never asked (T58)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const server = await serveCatalog(s, { files: () => [{ lang: 'fr-fr' }, { lang: 'en-us' }, { lang: 'ja-jp', arch: 'x64' }] })
  const err = failsWith(await twin(['image', 'install', 'windows-11', '--os', 'windows', '--lang', 'de-de', '--json'], { env: env(s, home, { catalog: server.url }) }), 'usage', 2)
  assert.match(err.message, /en-us, fr-fr/)
  assert.doesNotMatch(err.message, /ja-jp/, 'only the Arm64 consumer files count')
  assert.deepEqual(server.requests, ['/products.xml'])
})

test('windows: an ESD whose SHA-1 is not the catalog\'s is engine and leaves nothing in the cache (T58)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const esd = Buffer.from('not the image the catalog describes '.repeat(1000))
  const server = await serveCatalog(s, { esd, files: (base) => [{ lang: 'en-us', url: `${base}/w.esd`, size: esd.length, sha1: sha1(Buffer.from('other')) }] })
  const e = env(s, home, { catalog: server.url })
  const err = failsWith(await twin(['image', 'install', 'windows-11', '--os', 'windows', '--lang', 'en-us', '--json'], { env: e, timeout: 40000 }), 'engine', 1)
  assert.match(err.message, /SHA-1/)
  assert.ok(server.requests.includes('/w.esd'), 'the ESD was downloaded')
  assert.deepEqual(cacheFiles(home), [], 'no file and no part of one is left')
  assert.deepEqual(json(ok(await twin(['image', 'list', '--json'], { env: e }))), [])
})

test('windows: create --os windows with no Windows image is not_found naming the install (T55)', T, async (t) => {
  const home = scope(t).tmp()
  const err = failsWith(await twin(['create', 'w', '--os', 'windows', '--json'], { home }), 'not_found', 3)
  assert.match(err.message, /twin image install windows-11 --os windows/)
})

test('windows: create from a Windows image makes a qemu twin holding its disk, variables and token (T62)', T, async (t) => {
  const home = scope(t).tmp()
  fakeWindowsImage(home, 'win')
  ok(await twin(['create', 'w', '--from', 'win', '--json'], { home }))
  const shown = json(ok(await twin(['show', 'w', '--json'], { home })))
  assert.equal(shown.engine, 'qemu')
  assert.equal(shown.os, 'windows')
  assert.deepEqual(shown.machine.display, { width: 2560, height: 1600, ppi: 192 })
  for (const f of ['disk.qcow2', 'vars.fd', 'agent.token']) assert.ok(existsSync(join(home, 'twins', 'w', f)), f)
})

// Creates `w` from a fake image and starts it on the fake QEMU; `rm` stops it when the case ends.
async function started(s) {
  const home = s.tmp()
  const tools = fakeTools(s)
  const e = env(s, home, { tools })
  fakeWindowsImage(home, 'win')
  ok(await twin(['create', 'w', '--from', 'win', '--json'], { env: e }))
  s.defer(() => twin(['rm', 'w', '--json'], { env: e }))
  ok(await twin(['up', 'w', '--json'], { env: e }))
  return { home, e, log: tools.log }
}

const screenOf = async (e) => new URL(json(ok(await twin(['show', 'w', '--json'], { env: e }))).screen)

test('windows: up starts QEMU as the contract says, its screen on localhost with a new password (T62, T63)', T, async (t) => {
  const { e, log } = await started(scope(t))
  const [argv] = starts(log)
  const joined = argv.join(' ')
  for (const want of ['-accel hvf', '-cpu host', 'virtio-blk-pci', 'discard=unmap,detect-zeroes=unmap', 'virtio-gpu-pci,xres=2560,yres=1600', 'usb-tablet', 'restrict=off', '-rtc base=localtime']) {
    assert.ok(joined.includes(want), `${want} in ${joined}`)
  }
  assert.ok(!joined.includes('nvme'), 'never NVMe')
  assert.ok(/edk2-aarch64-code\.fd/.test(joined), 'the firmware beside QEMU')
  const screen = await screenOf(e)
  assert.equal(screen.hostname, '127.0.0.1')
  assert.match(decodeURIComponent(screen.password), /^[A-Za-z0-9]{8}$/)
  const vnc = argv[argv.indexOf('-vnc') + 1]
  assert.equal(vnc, `127.0.0.1:${Number(screen.port) - 5900},password=on`)
  const set = commands(log).find((c) => c.execute === 'change-vnc-password')
  assert.equal(set?.arguments?.password, decodeURIComponent(screen.password), 'the password QMP was given is the record\'s')
})

test('windows: a clone\'s first up loads the saved ready state; after down it boots cold with a new password (T62, T63)', T, async (t) => {
  const { e, log } = await started(scope(t))
  const first = await screenOf(e)
  assert.deepEqual(starts(log)[0].slice(-2), ['-loadvm', 'ready'])
  ok(await twin(['down', 'w', '--json'], { env: e, timeout: 30000 }))
  assert.ok(commands(log).some((c) => c.execute === 'system_powerdown'), 'without an agent, the power button')
  ok(await twin(['up', 'w', '--json'], { env: e }))
  assert.ok(!starts(log)[1].includes('-loadvm'), 'a twin started before boots cold')
  assert.notEqual((await screenOf(e)).password, first.password)
})

test('windows: down --suspend saves the state suspend, and the next up loads it (T62)', T, async (t) => {
  const { e, log } = await started(scope(t))
  ok(await twin(['down', 'w', '--suspend', '--json'], { env: e, timeout: 30000 }))
  const saved = commands(log).filter((c) => c.execute === 'stop' || c.execute === 'human-monitor-command')
  assert.deepEqual(saved.map((c) => c.arguments?.['command-line'] ?? c.execute), ['stop', 'savevm suspend'])
  assert.equal(json(ok(await twin(['show', 'w', '--json'], { env: e }))).machine.saved, true)
  ok(await twin(['up', 'w', '--json'], { env: e }))
  assert.deepEqual(starts(log)[1].slice(-2), ['-loadvm', 'suspend'])
})

test('windows: up --wait with no agent announcing is timeout, naming what it waited for (T57)', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const e = env(s, home)
  fakeWindowsImage(home, 'win')
  ok(await twin(['create', 'w', '--from', 'win', '--json'], { env: e }))
  s.defer(() => twin(['rm', 'w', '--json'], { env: e }))
  const err = failsWith(await twin(['up', 'w', '--wait', '--timeout', '3000', '--json'], { env: e, timeout: 30000 }), 'timeout', 4)
  assert.match(err.message, /announcement/)
})
