// §9 T37: bench/budgets.json and `twin bench`. Run alone, after the other files, so the figures are
// not measured under the load of the rest of the exam; a figure passes within twice its budget.
//
// The contract leaves the file's and the output's shape open; these cases read them so:
// - bench/budgets.json holds objects `{ "id": "<id>", "maxMs": <ms> }` (or `maxMicros`, `maxNanos`)
//   anywhere in it; the four budgets of T37 are the ones of 60, 20, 15 and 30 ms.
// - `twin bench --json` prints one JSON value: an array of `{ "id", "ms" }`, or `{ "results": [...] }`
//   of the same, or an object keyed by id whose values are `ms` numbers or `{ "ms" }`; `ms` (also
//   read as `medianMs` or `p50Ms`) is the figure compared with the budget of the same id.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ROOT, json, ok, scope, twin } from './lib/proc.mjs'

const SLACK = 2
const CONTRACT = [
  { ms: 60, what: 'a screenshot of a held 2048x1536 frame at the default --max' },
  { ms: 20, what: 'a click round trip' },
  { ms: 15, what: 'applying a full Raw frame of 2048x1536' },
  { ms: 30, what: '`twin list` with 50 twins' },
]

function budgets() {
  const found = []
  const walk = (v) => {
    if (Array.isArray(v)) v.forEach(walk)
    else if (v && typeof v === 'object') {
      if (typeof v.id === 'string') {
        const ms = typeof v.maxMs === 'number' ? v.maxMs : typeof v.maxMicros === 'number' ? v.maxMicros / 1e3 : typeof v.maxNanos === 'number' ? v.maxNanos / 1e6 : undefined
        if (ms !== undefined) found.push({ id: v.id, ms })
      }
      Object.values(v).forEach(walk)
    }
  }
  walk(JSON.parse(readFileSync(join(ROOT, 'bench', 'budgets.json'), 'utf8')))
  return found
}

function contractBudgets() {
  const all = budgets()
  return CONTRACT.map((c) => {
    const match = all.filter((b) => Math.abs(b.ms - c.ms) < 1e-9)
    assert.equal(match.length, 1, `one budget of ${c.ms} ms (${c.what}) in bench/budgets.json; found ${JSON.stringify(all)}`)
    return { ...c, id: match[0].id }
  })
}

function figures(out) {
  const items = Array.isArray(out) ? out : Array.isArray(out?.results) ? out.results : out && typeof out === 'object' ? Object.entries(out).map(([id, v]) => (typeof v === 'number' ? { id, ms: v } : { id, ...v })) : []
  const map = new Map()
  for (const it of items) {
    const ms = it?.ms ?? it?.medianMs ?? it?.p50Ms
    if (typeof it?.id === 'string' && typeof ms === 'number') map.set(it.id, ms)
  }
  return map
}

let benchRun
function runBench(t) {
  benchRun ??= (async () => {
    const home = scope(t).tmp()
    return twin(['bench', '--json'], { home, timeout: 60000 })
  })()
  return benchRun
}

test('bench: budgets.json holds the four budgets of the contract', { timeout: 10000 }, () => {
  contractBudgets()
})

test('bench: twin bench prints a JSON figure for each budget', { timeout: 70000 }, async (t) => {
  const r = ok(await runBench(t))
  const got = figures(json(r))
  for (const b of contractBudgets()) assert.ok(got.has(b.id), `a figure for ${b.id} (${b.what}); got ${[...got.keys()]}`)
})

test('bench: every figure is within twice its budget', { timeout: 70000 }, async (t) => {
  const r = ok(await runBench(t))
  const got = figures(json(r))
  for (const b of contractBudgets()) {
    const ms = got.get(b.id)
    assert.equal(typeof ms, 'number', `a figure for ${b.id}`)
    assert.ok(ms <= b.ms * SLACK, `${b.id} (${b.what}): ${ms} ms, budget ${b.ms} ms`)
  }
})

test('bench: twin list with 50 twins, measured from outside, within twice 30 ms', { timeout: 30000 }, async (t) => {
  const home = scope(t).tmp()
  for (let i = 0; i < 50; i++) {
    const name = `twin-${String(i).padStart(2, '0')}`
    mkdirSync(join(home, 'twins', name), { recursive: true })
    writeFileSync(join(home, 'twins', name, 'twin.json'), JSON.stringify({ version: 1, name, engine: 'attach', os: 'macos', screen: 'vnc://:secret@127.0.0.1:1', agent: 'tcp://127.0.0.1:1' }))
  }
  const first = json(ok(await twin(['list', '--json'], { home })))
  assert.equal(first.length, 50)
  const times = []
  for (let i = 0; i < 7; i++) times.push(ok(await twin(['list', '--json'], { home })).ms)
  times.sort((a, b) => a - b)
  const median = times[3]
  assert.ok(median <= 30 * SLACK, `median ${median.toFixed(1)} ms of ${times.map((x) => x.toFixed(1))}`)
})
