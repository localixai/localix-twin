#!/usr/bin/env node
// The scorekeeper of localix-twin 0.1 (docs/CONTRACT.md): builds the release binary once, runs every
// acceptance case in tests/acceptance (node:test, one JSON line per case from reporter.mjs), prints
// the failing cases grouped by feature and `score: <passed> / <total>` as its last line. Exit 0 only
// when every case passes. Everything runs with TZ=UTC; bench.test.mjs runs alone, after the rest.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const dir = join(root, 'tests', 'acceptance')
const env = { ...process.env, TZ: 'UTC', TWIN_REPO: root }
delete env.TWIN_TEST_BIN

const build = spawnSync('cargo', ['build', '--release'], { cwd: root, env, encoding: 'utf8', timeout: 20 * 60 * 1000, maxBuffer: 64 * 1024 * 1024 })
if (build.status !== 0) {
  console.log('build failed (cargo build --release):')
  console.log(`${build.stdout ?? ''}${build.stderr ?? ''}`.split('\n').slice(-40).join('\n'))
  // A binary left from an earlier build must not score: the cases run a binary that does not exist.
  env.TWIN_TEST_BIN = join(root, 'target', 'release', 'twin-build-failed')
}
if (!existsSync(join(root, 'target', 'release', 'twin'))) console.log('note: target/release/twin does not exist; every case that runs it fails')

const files = readdirSync(dir).filter((f) => f.endsWith('.test.mjs')).sort()
const phases = [
  { files: files.filter((f) => f !== 'bench.test.mjs'), concurrency: 4, timeout: 150000 },
  { files: files.filter((f) => f === 'bench.test.mjs'), concurrency: 1, timeout: 120000 },
]

const out = mkdtempSync(join(tmpdir(), 'twin-score-'))
const results = []
for (const [i, phase] of phases.entries()) {
  if (phase.files.length === 0) continue
  const dest = join(out, `phase-${i}.jsonl`)
  const run = spawnSync(process.execPath, [
    '--test',
    `--test-reporter=${pathToFileURL(join(dir, 'reporter.mjs')).href}`,
    `--test-reporter-destination=${dest}`,
    `--test-concurrency=${phase.concurrency}`,
    '--test-timeout=90000',
    '--test-force-exit',
    ...phase.files.map((f) => join(dir, f)),
  ], { cwd: root, env, encoding: 'utf8', timeout: phase.timeout, killSignal: 'SIGKILL', maxBuffer: 64 * 1024 * 1024 })
  if (run.error) console.log(`the test run stopped: ${run.error.message}`)
  if (existsSync(dest)) {
    for (const line of readFileSync(dest, 'utf8').split('\n')) {
      if (line.trim()) results.push(JSON.parse(line))
    }
  }
}
rmSync(out, { recursive: true, force: true })

const failed = results.filter((r) => !r.ok)
const byFeature = new Map()
for (const r of failed) {
  const feature = r.name.includes(':') ? r.name.slice(0, r.name.indexOf(':')) : r.name
  if (!byFeature.has(feature)) byFeature.set(feature, [])
  byFeature.get(feature).push(r)
}
for (const [feature, list] of byFeature) {
  console.log(`\n${feature}: ${list.length} failing`)
  for (const r of list) {
    console.log(`  - ${r.name}`)
    if (r.error) console.log(`      ${r.error.split('\n').join('\n      ')}`)
  }
}
const passed = results.length - failed.length
console.log(`\nscore: ${passed} / ${results.length}`)
process.exit(results.length > 0 && passed === results.length ? 0 : 1)
