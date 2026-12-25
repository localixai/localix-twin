// T66: what interrupted installs leave on the disk, listed and removed on --yes.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdirSync, readdirSync, utimesSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { attach, json, ok, scope, twin } from './lib/proc.mjs'

const T = { timeout: 30000 }

// A home with every leftover an install cut on the way leaves, and everything that only looks
// like one.
async function homeWithLeftovers(t) {
  const home = scope(t).tmp()
  const put = (path) => {
    mkdirSync(dirname(join(home, path)), { recursive: true })
    writeFileSync(join(home, path), 'x'.repeat(8192))
  }
  const left = [
    'cache/ipsw/25A1.ipsw', // downloaded for one install, which was cut
    'cache/ipsw/25B2.ipsw.part', // a download cut
    'cache/linux/ubuntu.img.part',
    'images/.installing-tahoe',
    'images/.making-copy',
    'images/ready/warm-new',
  ]
  const kept = [
    'cache/ipsw/24Z9.ipsw', // --keep-ipsw: no mark
    'cache/ipsw/24Y8.ipsw', // our cut download, which twin 0.2.3 finished and kept
    'cache/linux/ubuntu.img',
    'cache/windows/setup.esd',
    'images/ready/disk.img',
    'images/ready-bare/on-the-way',
    'twins/tahoe-prepare/on-the-way',
  ]
  for (const path of ['cache/ipsw/25A1.ipsw', 'cache/ipsw/25B2.ipsw.part', 'cache/linux/ubuntu.img.part', 'images/.installing-tahoe/disk.img', 'images/.making-copy/disk.img', 'images/ready/warm-new/disk.img', ...kept]) put(path)
  writeFileSync(join(home, 'cache/ipsw/25A1.ipsw.once'), 'whole')
  writeFileSync(join(home, 'cache/ipsw/24Y8.ipsw.once'), '')
  // Written long ago: what is fresh may be written still.
  for (const path of readdirSync(home, { recursive: true })) utimesSync(join(home, path), 1.7e9, 1.7e9)
  await attach(home, 'demo', 'vnc://127.0.0.1:1')
  return { home, left, kept: [...kept, 'twins/demo/twin.json'] }
}

test('T66: prune lists what cut installs left and removes nothing without --yes', T, async (t) => {
  const { home, left, kept } = await homeWithLeftovers(t)
  const said = json(ok(await twin(['prune', '--json'], { home })))
  assert.equal(said.removed, false)
  assert.deepEqual(said.leftovers.map((x) => x.path).sort(), left.map((p) => join(home, p)).sort())
  assert.ok(said.leftovers.every((x) => x.bytes >= 8192), 'each with its size')
  for (const path of [...left, ...kept]) assert.ok(existsSync(join(home, path)), path)
  assert.deepEqual(said.inUse, [])
  assert.match(ok(await twin(['prune'], { home })).stdout, /twin prune --yes/)
})

// twin 0.2.3 takes no locks: its curl names the file it resumes long before it writes to it.
test('T66: prune --yes leaves what a running program writes, and names it', T, async (t) => {
  const { home } = await homeWithLeftovers(t)
  const part = join(home, 'cache/ipsw/25B2.ipsw.part')
  const curl = spawn('/bin/sh', ['-c', 'read end', 'curl', '--output', part], { stdio: ['pipe', 'ignore', 'ignore'] })
  t.after(() => curl.kill())
  await once(curl, 'spawn')
  writeFileSync(join(home, 'images/.installing-tahoe/vm.json'), '{}')
  const said = json(ok(await twin(['prune', '--yes', '--json'], { home })))
  assert.deepEqual(said.inUse.sort(), [part, join(home, 'images/.installing-tahoe')].sort())
  for (const path of said.inUse) assert.ok(existsSync(path), path)
  assert.ok(!existsSync(join(home, 'images/.making-copy')), 'the others go')
  assert.match(ok(await twin(['prune'], { home })).stdout, /left alone.*25B2\.ipsw\.part/)
})

test('T66: prune --yes removes the leftovers and never a twin, an image or a kept download', T, async (t) => {
  const { home, left, kept } = await homeWithLeftovers(t)
  assert.equal(json(ok(await twin(['prune', '--yes', '--json'], { home }))).removed, true)
  for (const path of left) assert.ok(!existsSync(join(home, path)), path)
  assert.ok(!existsSync(join(home, 'cache/ipsw/25A1.ipsw.once')), 'the mark goes with its file')
  for (const path of kept) assert.ok(existsSync(join(home, path)), path)
  assert.deepEqual(json(ok(await twin(['prune', '--json'], { home }))).leftovers, [])
})
