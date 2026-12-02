// T39: help with no command, `help`, `--help` and `-h`: the commands and the cup, exit 0.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { ok, scope, twin } from './lib/proc.mjs'

const T = { timeout: 30000 }
const CUP = 'https://buymeacoffee.com/localix'

for (const args of [[], ['help'], ['--help'], ['-h']]) {
  test(`help: twin ${args.join(' ') || '(nothing)'} prints the commands and the cup, exit 0`, T, async (t) => {
    const home = scope(t).tmp()
    const r = ok(await twin(args, { home }))
    for (const word of ['twin create', 'twin up', 'twin sh', 'twin screenshot', 'twin mcp']) {
      assert.ok(r.stdout.includes(word), `stdout names ${word}`)
    }
    assert.ok(r.stdout.includes(CUP), 'stdout carries the cup')
  })
}
