// §5 styling: T19 `style plan`, T20 `style apply`, T27 the fields, T28 the plan's shape and order.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { attach, closedPort, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }
const ORDER = ['files', 'packages', 'appearance', 'accent', 'wallpaper', 'dock', 'desktopIcons', 'menuBarClock', 'resolution', 'services', 'run']
const SHELLS = ['sh', 'bash', 'zsh', 'dash', 'ksh', 'fish', 'osascript']

async function plan(s, home, profile, os) {
  const file = join(s.tmp(), 'profile.json')
  writeFileSync(file, typeof profile === 'string' ? profile : JSON.stringify(profile))
  const args = ['style', 'plan', file]
  if (os) args.push('--os', os)
  args.push('--json')
  return twin(args, { home })
}

async function planOk(s, home, profile, os) {
  const r = ok(await plan(s, home, profile, os))
  const out = json(r)
  assert.ok(Array.isArray(out.steps), 'steps is an array')
  return { out, raw: r.stdout }
}

const action = (step) => JSON.stringify(step.argv ?? { put: step.put })

function assertStepShape(step) {
  assert.equal(typeof step.id, 'string', `step id: ${JSON.stringify(step)}`)
  assert.equal(typeof step.what, 'string', `step what: ${JSON.stringify(step)}`)
  const hasArgv = step.argv !== undefined
  const hasPut = step.put !== undefined
  assert.ok(hasArgv !== hasPut, `a step has argv or put, one of them: ${JSON.stringify(step)}`)
  if (hasArgv) {
    assert.ok(Array.isArray(step.argv) && step.argv.length > 0, 'argv is a non-empty array')
    for (const a of step.argv) assert.equal(typeof a, 'string', 'argv holds strings')
  }
}

// Scripts handed to a shell or osascript must not carry profile text.
function assertNoProfileTextInScripts(steps, values) {
  for (const step of steps) {
    if (!step.argv) continue
    if (!SHELLS.includes(basename(step.argv[0]))) continue
    const script = step.argv.slice(1).join(' ')
    for (const v of values) assert.ok(!script.includes(v), `step ${step.id} builds a script from profile text ${JSON.stringify(v)}: ${JSON.stringify(step.argv)}`)
  }
}

const MAC_FIELDS = {
  packages: ['jq', 'tree'],
  appearance: 'dark',
  accent: 'blue',
  wallpaper: { color: '#1e1e2e' },
  dock: { autohide: true, size: 48 },
  desktopIcons: false,
  menuBarClock: false,
  resolution: { width: 1920, height: 1080 },
  services: ['spotlight'],
  run: [['defaults', 'write', 'com.apple.finder', 'AppleShowAllFiles', '-bool', 'true'], ['/usr/bin/true', 'twin-probe-arg']],
}

test('style-plan: output is {os, steps} and each step has id, what and argv or put', T, async (t) => {
  const s = scope(t)
  const { out } = await planOk(s, s.tmp(), { appearance: 'dark', dock: { autohide: true, size: 48 }, run: [['/usr/bin/true']] }, 'macos')
  assert.equal(out.os, 'macos')
  assert.ok(out.steps.length >= 3)
  out.steps.forEach(assertStepShape)
  assert.deepEqual(Object.keys(out).sort(), ['os', 'steps'])
})

test('style-plan: os defaults to macos', T, async (t) => {
  const s = scope(t)
  const { out } = await planOk(s, s.tmp(), { appearance: 'light' })
  assert.equal(out.os, 'macos')
})

test('style-plan: an empty profile has no steps', T, async (t) => {
  const s = scope(t)
  const { out } = await planOk(s, s.tmp(), {}, 'macos')
  assert.deepEqual(out.steps, [])
})

test('style-plan: the same profile gives byte-identical output', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const a = await planOk(s, home, MAC_FIELDS, 'macos')
  const b = await planOk(s, home, MAC_FIELDS, 'macos')
  assert.equal(a.raw, b.raw)
})

test('style-plan: the order of keys in the profile does not change the output', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const reversed = Object.fromEntries(Object.entries(MAC_FIELDS).reverse())
  const a = await planOk(s, home, MAC_FIELDS, 'macos')
  const b = await planOk(s, home, reversed, 'macos')
  assert.equal(a.raw, b.raw)
})

test('style-plan: steps follow the fixed order files, packages, appearance, accent, wallpaper, dock, desktop, clock, resolution, services, run', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const blocks = []
  const used = {}
  for (const field of ORDER) {
    if (!(field in MAC_FIELDS)) continue
    const r = await plan(s, home, { [field]: MAC_FIELDS[field] }, 'macos')
    if (r.code !== 0 && field === 'resolution') continue
    const { out } = await planOk(s, home, { [field]: MAC_FIELDS[field] }, 'macos')
    assert.ok(out.steps.length > 0, `${field} gives steps`)
    blocks.push({ field, actions: out.steps.map(action) })
    used[field] = MAC_FIELDS[field]
  }
  const scrambled = Object.fromEntries(Object.entries(used).sort(([a], [b]) => (a < b ? 1 : -1)))
  const { out } = await planOk(s, home, scrambled, 'macos')
  const full = out.steps.map(action)
  for (const b of blocks) for (const a of b.actions) assert.ok(full.includes(a), `the full plan holds ${b.field}'s step ${a}`)
  let at = 0
  full.forEach((a, i) => {
    const owners = blocks.map((b, k) => (b.actions.includes(a) ? k : -1)).filter((k) => k >= at)
    assert.ok(owners.length > 0, `step #${i} ${a} is out of order (after ${blocks[at]?.field})`)
    at = owners[0]
  })
})

test('style-plan: run entries become steps with exactly their argv, in order, last', T, async (t) => {
  const s = scope(t)
  const run = [['echo', 'a; rm -rf /tmp/x', '$(whoami)'], ['/usr/bin/env', 'A=b c', '`id`']]
  const { out } = await planOk(s, s.tmp(), { appearance: 'dark', run }, 'macos')
  const tail = out.steps.slice(-2).map((x) => x.argv)
  assert.deepEqual(tail, run)
})

test('style-plan: packages install with Homebrew on macOS and apt on Linux, each name a whole argument', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const mac = (await planOk(s, home, { packages: ['jq', 'ripgrep'] }, 'macos')).out.steps.filter((x) => x.argv)
  assert.ok(mac.some((x) => x.argv.some((a) => basename(a) === 'brew') && x.argv.includes('jq')), `brew installs jq: ${JSON.stringify(mac)}`)
  assert.ok(mac.some((x) => x.argv.some((a) => basename(a) === 'brew') && x.argv.includes('ripgrep')))
  const linux = (await planOk(s, home, { packages: ['jq', 'ripgrep'] }, 'linux')).out
  assert.equal(linux.os, 'linux')
  const ls = linux.steps.filter((x) => x.argv)
  assert.ok(ls.some((x) => x.argv.some((a) => ['apt', 'apt-get'].includes(basename(a))) && x.argv.includes('jq')), `apt installs jq: ${JSON.stringify(ls)}`)
  assert.ok(!ls.some((x) => x.argv.some((a) => basename(a) === 'brew')), 'no Homebrew on Linux')
})

test('style-plan: no shell string is built from profile text', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const profile = { ...MAC_FIELDS, packages: ['jq-twin-probe', 'tree-twin-probe'] }
  const { out } = await planOk(s, home, profile, 'macos')
  out.steps.forEach(assertStepShape)
  assertNoProfileTextInScripts(out.steps, ['jq-twin-probe', 'tree-twin-probe', 'twin-probe-arg', 'AppleShowAllFiles'])
  const linux = await planOk(s, home, { packages: ['jq-twin-probe'], run: [['/bin/echo', 'twin-probe-arg']] }, 'linux')
  assertNoProfileTextInScripts(linux.out.steps, ['jq-twin-probe', 'twin-probe-arg'])
})

test('style-plan: a wallpaper colour is rendered to an image and put in', T, async (t) => {
  const s = scope(t)
  const { out } = await planOk(s, s.tmp(), { wallpaper: { color: '#1e1e2e' } }, 'macos')
  assert.ok(out.steps.some((x) => x.put !== undefined), `a put step: ${JSON.stringify(out.steps).slice(0, 400)}`)
  assert.ok(out.steps.some((x) => x.argv), 'and a step that sets it')
})

test('style-plan: a wallpaper path is copied in from the host', T, async (t) => {
  const s = scope(t)
  const dir = s.tmp()
  const image = join(dir, 'wall.png')
  writeFileSync(image, Buffer.from('89504e470d0a1a0a', 'hex'))
  const { out } = await planOk(s, s.tmp(), { wallpaper: { path: image } }, 'macos')
  const puts = out.steps.filter((x) => x.put !== undefined)
  assert.ok(puts.some((x) => JSON.stringify(x.put).includes(image)), `a put step from ${image}: ${JSON.stringify(puts)}`)
})

test('style-plan: an unknown field is usage, exit 2', T, async (t) => {
  const s = scope(t)
  const e = failsWith(await plan(s, s.tmp(), { apperance: 'dark' }, 'macos'), 'usage', 2)
  assert.ok(e.message.includes('apperance'), `the message names the field: ${e.message}`)
})

test('style-plan: a bad appearance or colour is usage, exit 2', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  failsWith(await plan(s, home, { appearance: 'blue' }, 'macos'), 'usage', 2)
  failsWith(await plan(s, home, { wallpaper: { color: 'navy' } }, 'macos'), 'usage', 2)
  failsWith(await plan(s, home, { wallpaper: { color: '#12345' } }, 'macos'), 'usage', 2)
})

test('style-plan: macOS does every field of the documented profile but resolution', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  for (const field of ['packages', 'appearance', 'accent', 'wallpaper', 'dock', 'desktopIcons', 'menuBarClock', 'services', 'run']) {
    const { out } = await planOk(s, home, { [field]: MAC_FIELDS[field] }, 'macos')
    assert.ok(out.steps.length > 0, `${field} gives steps on macOS`)
  }
})

test('style-plan: a field Linux cannot do is unsupported and names it', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  for (const field of ['appearance', 'accent', 'wallpaper', 'dock', 'desktopIcons', 'menuBarClock', 'resolution', 'services']) {
    const r = await plan(s, home, { [field]: MAC_FIELDS[field] }, 'linux')
    if (r.code === 0) {
      assert.ok(json(r).steps.length > 0, `${field} on Linux: steps or unsupported`)
    } else {
      const e = failsWith(r, 'unsupported')
      assert.ok(e.message.includes(field), `the message names ${field}: ${e.message}`)
    }
  }
  const { out } = await planOk(s, home, { run: [['/bin/true']] }, 'linux')
  assert.deepEqual(out.steps.map((x) => x.argv), [['/bin/true']])
})

// T45: services the ready image turned off come back through the image's own lean.sh.
test('style-plan: services go back on as one argv of the guest lean.sh; an unknown one is usage', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const { out } = await planOk(s, home, { services: ['spotlight', 'siri'], run: [['/usr/bin/true']] }, 'macos')
  assert.deepEqual(out.steps.map((x) => x.argv), [
    ['/usr/local/share/localix-twin/lean.sh', 'on', 'spotlight', 'siri'],
    ['/usr/bin/true'],
  ])
  const e = failsWith(await plan(s, home, { services: ['bluetooth'] }, 'macos'), 'usage', 2)
  assert.match(e.message, /bluetooth/)
})

async function applyTwin(t) {
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, s.tmp())
  const port = await closedPort()
  await attach(home, 'demo', `vnc://127.0.0.1:${port}`, { agent: g.url })
  return { s, home }
}

test('style-apply: runs the steps in order through the agent', T, async (t) => {
  const { s, home } = await applyTwin(t)
  const dir = s.tmp()
  const log = join(dir, 'log')
  const profile = { run: [['/bin/sh', '-c', `echo one >> ${log}`], ['/bin/sh', '-c', `echo two >> ${log}`], ['/bin/sh', '-c', `echo three >> ${log}`]] }
  const file = join(dir, 'profile.json')
  writeFileSync(file, JSON.stringify(profile))
  ok(await twin(['style', 'apply', 'demo', file, '--json'], { home }))
  assert.equal(readFileSync(log, 'utf8'), 'one\ntwo\nthree\n')
})

test('style-apply: stops at the first failing step and names it', T, async (t) => {
  const { s, home } = await applyTwin(t)
  const dir = s.tmp()
  const profile = { run: [['/usr/bin/touch', join(dir, 'a')], ['/bin/sh', '-c', 'exit 3'], ['/usr/bin/touch', join(dir, 'c')]] }
  const file = join(dir, 'profile.json')
  writeFileSync(file, JSON.stringify(profile))
  const steps = json(ok(await twin(['style', 'plan', file, '--os', 'macos', '--json'], { home }))).steps
  const failing = steps[1]
  const r = await twin(['style', 'apply', 'demo', file, '--json'], { home })
  const e = failsWith(r, undefined, 1)
  assert.ok(e.message.includes(failing.id) || e.message.includes(failing.what), `the message names step ${failing.id}: ${e.message}`)
  assert.ok(existsSync(join(dir, 'a')), 'the first step ran')
  assert.ok(!existsSync(join(dir, 'c')), 'the step after the failure did not run')
})

// T42, T44: `twin guest display` against this Mac's own display, changing nothing (--dry-run):
// of the modes of the asked points the HiDPI one wins. Skipped where there is no display to ask.
test('guest-display: lists the modes and the current one, each with its scale', T, async (t) => {
  const r = await twin(['guest', 'display', '--json'])
  if (process.platform !== 'darwin') return failsWith(r, 'unsupported', 1)
  if (r.code !== 0 && /unsupported/.test(r.stdout)) return t.skip('no display here')
  const out = json(ok(r))
  assert.ok(out.modes.length > 0)
  for (const m of [out.current, ...out.modes]) {
    assert.deepEqual(Object.keys(m).sort(), ['height', 'pixelHeight', 'pixelWidth', 'scale', 'width'])
    assert.equal(m.scale, m.pixelWidth / m.width)
  }
  assert.ok(out.modes.some((m) => m.width === out.current.width && m.pixelWidth === out.current.pixelWidth), 'the current mode is one of them')
})

test('guest-display: --set --dry-run picks the HiDPI mode of the asked points and changes nothing', T, async (t) => {
  const listed = await twin(['guest', 'display', '--json'])
  if (listed.code !== 0) return t.skip('no display here')
  const { current, modes } = json(listed)
  const byPoints = new Map()
  for (const m of modes) byPoints.set(`${m.width}x${m.height}`, [...(byPoints.get(`${m.width}x${m.height}`) ?? []), m])
  for (const [size, of] of [...byPoints].slice(0, 6)) {
    const { set } = json(ok(await twin(['guest', 'display', '--set', size, '--dry-run', '--json'])))
    assert.equal(`${set.width}x${set.height}`, size)
    const two = of.find((m) => m.pixelWidth === 2 * m.width && m.pixelHeight === 2 * m.height)
    const best = two ?? of.reduce((a, b) => (b.pixelWidth > a.pixelWidth ? b : a))
    assert.equal(set.pixelWidth, best.pixelWidth, `${size}: ${JSON.stringify(of)}`)
  }
  failsWith(await twin(['guest', 'display', '--set', '7x5', '--dry-run', '--json']), 'usage', 2)
  failsWith(await twin(['guest', 'display', '--set', 'wide', '--json']), 'usage', 2)
  assert.deepEqual(json(ok(await twin(['guest', 'display', '--json']))).current, current, 'nothing changed')
})

test('style-plan: resolution is one step, the guest agent setting the HiDPI mode', T, async (t) => {
  const s = scope(t)
  const { out } = await planOk(s, s.tmp(), { resolution: { width: 1512, height: 982 } }, 'macos')
  assert.deepEqual(out.steps.map((x) => x.argv), [['/usr/local/bin/twin', 'guest', 'display', '--set', '1512x982']])
})
