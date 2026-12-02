// T12, only what needs no virtual machine: the commands exist and fail cleanly without an image.
import { test } from 'node:test'
import assert from 'node:assert/strict'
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
