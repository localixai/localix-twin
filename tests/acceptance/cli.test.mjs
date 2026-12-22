// §3 The command line: --json, exit codes and error shapes; T23 version; T12's commands exist.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { attach, closedPort, failsWith, json, ok, scope, twin } from './lib/proc.mjs'

const T = { timeout: 30000 }

test('cli: version --json is {name:"localix-twin", version} of the workspace', T, async (t) => {
  const home = scope(t).tmp()
  const v = json(ok(await twin(['version', '--json'], { home })))
  assert.equal(v.name, 'localix-twin')
  const cargo = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8')
  assert.equal(v.version, /^version = "(.+)"$/m.exec(cargo)?.[1])
})

test('cli: version without --json exits 0 and names the version', T, async (t) => {
  const home = scope(t).tmp()
  const v = json(ok(await twin(['version', '--json'], { home })))
  const r = ok(await twin(['version'], { home }))
  assert.ok(r.stdout.includes(v.version), `stdout ${JSON.stringify(r.stdout)} names ${v.version}`)
})

test('cli: an unknown command is usage, exit 2', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['frobnicate', '--json'], { home }), 'usage', 2)
})

test('cli: an unknown flag is usage, exit 2', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['list', '--no-such-flag', '--json'], { home }), 'usage', 2)
})

test('cli: a bad --os value is usage, exit 2', T, async (t) => {
  const home = scope(t).tmp()
  const port = await closedPort()
  failsWith(await twin(['attach', 'demo', '--screen', `vnc://127.0.0.1:${port}`, '--os', 'beos', '--json'], { home }), 'usage', 2)
})

test('cli: a coordinate that is not a number is usage, exit 2', T, async (t) => {
  const home = scope(t).tmp()
  const port = await closedPort()
  await attach(home, 'demo', `vnc://127.0.0.1:${port}`)
  failsWith(await twin(['click', 'demo', 'left', '10', '--space', 'screen', '--json'], { home }), 'usage', 2)
})

test('cli: a missing argument is usage, exit 2', T, async (t) => {
  const home = scope(t).tmp()
  failsWith(await twin(['attach', 'demo', '--json'], { home }), 'usage', 2)
})

test('cli: a failure with --json is exactly one error object on stdout', T, async (t) => {
  const home = scope(t).tmp()
  const r = await twin(['rm', 'ghost', '--json'], { home })
  const e = failsWith(r, 'not_found', 3)
  assert.ok(e.message.length > 0, 'the message says something')
  assert.equal(r.stdout.trim().split('\n').length, 1, 'one line of JSON, nothing else')
})

test('cli: without --json a failure prints no JSON error on stdout and exits non-zero', T, async (t) => {
  const home = scope(t).tmp()
  const r = await twin(['show', 'ghost'], { home })
  assert.equal(r.code, 3, `exit 3 for a missing twin, got ${r.code}`)
  assert.ok(!r.stdout.includes('{"error"'), 'the JSON error shape is for --json only')
  assert.ok((r.stderr + r.stdout).trim().length > 0, 'says what went wrong')
})
