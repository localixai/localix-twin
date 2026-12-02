// T17 exec, T18 put and get: the command line through a twin's agent (`twin guest serve` here).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }

async function withAgent(t) {
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, s.tmp())
  const port = await closedPort()
  await attach(home, 'demo', `vnc://127.0.0.1:${port}`, { agent: g.url })
  return { s, home, g }
}

const bytes = (n, seed = 1) => Buffer.from(Array.from({ length: n }, (_, i) => (i * 131 + seed * 17 + (i >> 9)) & 255))

test('exec: --json gives exit, stdout, stderr and ms', T, async (t) => {
  const { home } = await withAgent(t)
  const out = json(await twin(['exec', 'demo', '--json', '--', '/bin/sh', '-c', 'echo hi; echo there >&2; exit 5'], { home }))
  assert.equal(out.exit, 5)
  assert.equal(out.stdout, 'hi\n')
  assert.equal(out.stderr, 'there\n')
  assert.equal(typeof out.ms, 'number')
})

test('exec: without --json the output passes through and the exit code is the program\'s', T, async (t) => {
  const { home } = await withAgent(t)
  const r = await twin(['exec', 'demo', '--', '/bin/sh', '-c', 'echo out-line; echo err-line >&2; exit 3'], { home })
  assert.equal(r.code, 3)
  assert.equal(r.stdout, 'out-line\n')
  assert.ok(r.stderr.includes('err-line\n'), r.stderr)
  const zero = await twin(['exec', 'demo', '--', '/bin/echo', 'fine'], { home })
  assert.equal(zero.code, 0)
  assert.equal(zero.stdout, 'fine\n')
})

test('exec: --cwd sets the working directory', T, async (t) => {
  const { s, home } = await withAgent(t)
  const dir = s.tmp()
  const out = json(ok(await twin(['exec', 'demo', '--cwd', dir, '--json', '--', '/bin/pwd', '-P'], { home })))
  assert.equal(out.stdout, `${dir}\n`)
})

test('exec: arguments after -- are the program\'s, verbatim', T, async (t) => {
  const { home } = await withAgent(t)
  const out = json(ok(await twin(['exec', 'demo', '--json', '--', '/bin/echo', '--timeout', '5', '--json', 'a b'], { home })))
  assert.equal(out.stdout, '--timeout 5 --json a b\n')
})

test('exec: --timeout ends a long program with timeout, exit 4', T, async (t) => {
  const { home } = await withAgent(t)
  const r = await twin(['exec', 'demo', '--timeout', '300', '--json', '--', '/bin/sleep', '5'], { home })
  failsWith(r, 'timeout', 4)
  assert.ok(r.ms < 3500, `took ${r.ms} ms`)
})

test('exec: an agent that does not answer is unreachable, exit 1', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const screen = await closedPort()
  const agent = await closedPort()
  await attach(home, 'demo', `vnc://127.0.0.1:${screen}`, { agent: `tcp://127.0.0.1:${agent}` })
  failsWith(await twin(['exec', 'demo', '--json', '--', '/bin/echo', 'x'], { home }), 'unreachable', 1)
})

test('files: put copies a binary file in, bytes exact', T, async (t) => {
  const { s, home } = await withAgent(t)
  const local = join(s.tmp(), 'in.bin')
  const remote = join(s.tmp(), 'copied.bin')
  const data = bytes(300000)
  writeFileSync(local, data)
  ok(await twin(['put', 'demo', local, remote, '--json'], { home }))
  assert.ok(readFileSync(remote).equals(data))
})

test('files: get copies a binary file out, bytes exact', T, async (t) => {
  const { s, home } = await withAgent(t)
  const remote = join(s.tmp(), 'there.bin')
  const local = join(s.tmp(), 'here.bin')
  const data = bytes(123457, 5)
  writeFileSync(remote, data)
  ok(await twin(['get', 'demo', remote, local, '--json'], { home }))
  assert.ok(readFileSync(local).equals(data))
})

test('files: get of a missing remote file is guest, exit 1', T, async (t) => {
  const { s, home } = await withAgent(t)
  const dir = s.tmp()
  failsWith(await twin(['get', 'demo', join(dir, 'absent.bin'), join(dir, 'local.bin'), '--json'], { home }), 'guest', 1)
})
