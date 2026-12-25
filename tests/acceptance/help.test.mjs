// T39: help with no command, `help`, `--help` and `-h`, and either flag after a command: the
// commands and the cup, exit 0. What follows `--` is the guest's.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { attach, closedPort, failsWith, ok, scope, twin } from './lib/proc.mjs'
import { startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }
const CUP = 'https://buymeacoffee.com/localix'

for (const args of [[], ['help'], ['--help'], ['-h'], ['up', '--help'], ['record', '--help'], ['image', '-h'], ['sh', 'box', '--help']]) {
  test(`help: twin ${args.join(' ') || '(nothing)'} prints the commands and the cup, exit 0`, T, async (t) => {
    const home = scope(t).tmp()
    const r = ok(await twin(args, { home }))
    for (const word of ['twin create', 'twin up', 'twin sh', 'twin screenshot', 'twin mcp']) {
      assert.ok(r.stdout.includes(word), `stdout names ${word}`)
    }
    assert.ok(r.stdout.includes(CUP), 'stdout carries the cup')
  })
}

test('help: --help after -- is the program\'s own', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, s.tmp())
  await attach(home, 'box', `vnc://127.0.0.1:${await closedPort()}`, { agent: g.url })
  const r = ok(await twin(['exec', 'box', '--', '/bin/echo', '--help'], { home }))
  assert.equal(r.stdout, '--help\n')
})

test('help: an unknown command or flag is usage and points at twin help', T, async (t) => {
  const home = scope(t).tmp()
  const unknown = failsWith(await twin(['image', '--json'], { home }), 'usage', 2).message
  for (const word of ['image install', 'record start', 'sh', 'move', 'do', 'up', 'see `twin help`']) {
    assert.ok(unknown.includes(word), `${word} in: ${unknown}`)
  }
  assert.match(failsWith(await twin(['up', '--nope', '--json'], { home }), 'usage', 2).message, /see `twin help`/)
  assert.match(failsWith(await twin(['sh', 'box', '--json'], { home }), 'usage', 2).message, /twin sh needs/)
})
