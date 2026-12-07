// T41: what the agent may do on its screen, read and changed by nothing. The agent here runs on
// this machine, so on macOS the answers are this test's own; elsewhere there is nothing to ask.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { connectAgent, startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }
const STATES = /^(allowed|denied|ask|notRunning|error -?\d+)$/

async function withAgent(t) {
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, s.tmp())
  await attach(home, 'demo', `vnc://127.0.0.1:${await closedPort()}`, { agent: g.url })
  return { s, home, g }
}

test('permissions: accessibility, screen capture and automation of System Events and Finder', T, async (t) => {
  const { home } = await withAgent(t)
  const r = await twin(['permissions', 'demo', '--json'], { home })
  if (process.platform !== 'darwin') return failsWith(r, 'unsupported', 1)
  const out = json(ok(r))
  assert.deepEqual(Object.keys(out).sort(), ['accessibility', 'automation', 'screenCapture'])
  assert.equal(typeof out.accessibility, 'boolean')
  assert.equal(typeof out.screenCapture, 'boolean')
  assert.deepEqual(Object.keys(out.automation).sort(), ['com.apple.finder', 'com.apple.systemevents'])
  for (const v of Object.values(out.automation)) assert.match(v, STATES)
  assert.match(ok(await twin(['permissions', 'demo'], { home })).stdout, /^accessibility: (allowed|not allowed)\nscreen recording: /)
})

test('permissions: the agent answers the request on the wire under its id', T, async (t) => {
  if (process.platform !== 'darwin') return t.skip('macOS only')
  const s = scope(t)
  const g = await startGuest(s, s.tmp())
  const c = await connectAgent(s, g.url)
  const a = await c.request({ id: 'p1', op: 'permissions' })
  assert.equal(a.id, 'p1')
  assert.equal(typeof a.screenCapture, 'boolean')
  assert.equal(a.captureWithoutPicker, undefined, 'the agent cannot read the approvals; the host adds them')
})

test('permissions: a vz macOS twin says whether its captures go without the picker', T, async (t) => {
  if (process.platform !== 'darwin') return t.skip('macOS only')
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, s.tmp())
  // A vz twin's record, its agent the local one: the answer reads only the record and the twin's folder.
  const dir = join(home, 'twins', 'vm1')
  mkdirSync(join(dir, 'vm'), { recursive: true })
  const rec = { version: 1, name: 'vm1', engine: 'vz', os: 'macos', screen: `vnc://127.0.0.1:${await closedPort()}`, agent: g.url }
  writeFileSync(join(dir, 'twin.json'), JSON.stringify(rec))
  let out = json(ok(await twin(['permissions', 'vm1', '--json'], { home })))
  assert.equal(out.captureWithoutPicker, false, 'never started by this twin: not approved yet')
  assert.match(ok(await twin(['permissions', 'vm1'], { home })).stdout, /screen capture without the picker: not approved.*twin down/)
  writeFileSync(join(dir, 'vm', 'capture-approved'), '')
  out = json(ok(await twin(['permissions', 'vm1', '--json'], { home })))
  assert.equal(out.captureWithoutPicker, true)
  assert.match(ok(await twin(['permissions', 'vm1'], { home })).stdout, /screen capture without the picker: approved$/m)
})

test('permissions: a twin without an agent is unsupported; a missing one not_found', T, async (t) => {
  const home = scope(t).tmp()
  await attach(home, 'bare', `vnc://127.0.0.1:${await closedPort()}`)
  failsWith(await twin(['permissions', 'bare', '--json'], { home }), 'unsupported', 1)
  failsWith(await twin(['permissions', 'ghost', '--json'], { home }), 'not_found', 3)
})
