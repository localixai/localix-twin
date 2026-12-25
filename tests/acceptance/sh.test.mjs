// T38 sh: a command line in the twin's shell, streamed, through its agent (`twin guest serve` here).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, json, scope, sleep, startProcess, twin, twinEnv, until, BIN } from './lib/proc.mjs'
import { startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }

async function withAgent(t) {
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, s.tmp())
  const port = await closedPort()
  await attach(home, 'demo', `vnc://127.0.0.1:${port}`, { agent: g.url })
  return { s, home }
}

test('sh: the output passes through and the exit code is the command\'s', T, async (t) => {
  const { home } = await withAgent(t)
  const r = await twin(['sh', 'demo', '--', 'echo out-line; echo err-line >&2; exit 3'], { home })
  assert.equal(r.code, 3)
  assert.equal(r.stdout, 'out-line\n')
  assert.ok(r.stderr.includes('err-line\n'), r.stderr)
})

test('sh: the words after -- are one command line, shell syntax included', T, async (t) => {
  const { home } = await withAgent(t)
  const r = await twin(['sh', 'demo', '--', 'for i in 1 2; do echo n$i;', 'done | tr n m'], { home })
  assert.equal(r.code, 0)
  assert.equal(r.stdout, 'm1\nm2\n')
})

test('sh: --json gives exit, stdout, stderr and ms', T, async (t) => {
  const { home } = await withAgent(t)
  const out = json(await twin(['sh', 'demo', '--json', '--', 'printf a; printf b >&2; exit 2'], { home }))
  assert.equal(out.exit, 2)
  assert.equal(out.stdout, 'a')
  assert.equal(out.stderr, 'b')
  assert.equal(typeof out.ms, 'number')
})

test('sh: --cwd and --env reach the command', T, async (t) => {
  const { s, home } = await withAgent(t)
  const dir = s.tmp()
  const r = await twin(['sh', 'demo', '--cwd', dir, '--env', 'A=1,B=two words', '--', 'pwd -P; echo "$A|$B"'], { home })
  assert.equal(r.code, 0)
  const real = execFileSync('/bin/pwd', ['-P'], { cwd: dir }).toString().trim()
  assert.equal(r.stdout, `${real}\n1|two words\n`)
})

test('sh: standard input reaches the command byte for byte', T, async (t) => {
  const { home } = await withAgent(t)
  const input = Buffer.from(Array.from({ length: 300000 }, (_, i) => (i * 97 + 13) & 255))
  const r = await twin(['sh', 'demo', '--', 'wc -c | tr -d " "'], { home, input })
  assert.equal(r.code, 0)
  assert.equal(r.stdout, `${input.length}\n`)
})

test('sh: a command past --timeout is killed and twin exits 4 with timeout', T, async (t) => {
  const { home } = await withAgent(t)
  const r = await twin(['sh', 'demo', '--timeout', '300', '--json', '--', 'sleep 10'], { home })
  assert.equal(r.code, 4)
  assert.equal(json(r).error.code, 'timeout')
})

test('sh: a program left in the background does not hold it, and lives on', T, async (t) => {
  const { s, home } = await withAgent(t)
  const marker = join(s.tmp(), 'marker')
  for (const limit of [[], ['--timeout', '8000']]) {
    const started = performance.now()
    const r = await twin(['sh', 'demo', ...limit, '--', `echo hi; (sleep 2; echo late; echo late; touch ${marker}; sleep 5) & exit 3`], { home })
    const took = performance.now() - started
    assert.equal(r.code, 3, r.stderr)
    assert.equal(r.stdout, 'hi\n')
    assert.ok(took < 1900, `answered after ${took} ms`)
    await until(() => existsSync(marker), 5000, 'the background program going on')
    rmSync(marker)
  }
})

test('sh: all a command wrote arrives when its reader is slow', T, async (t) => {
  const { s, home } = await withAgent(t)
  const child = startProcess(s, BIN, ['sh', 'demo', '--', 'head -c 3000000 /dev/zero'], { env: twinEnv(home) })
  child.stdout.pause()
  await sleep(1500)
  let got = 0
  child.stdout.on('data', (b) => { got += b.length })
  child.stdout.resume()
  const code = await new Promise((done) => child.on('close', done))
  assert.equal(code, 0)
  assert.equal(got, 3000000)
})

test('sh: output arrives while the command still runs', T, async (t) => {
  const { s, home } = await withAgent(t)
  const child = startProcess(s, BIN, ['sh', 'demo', '--', 'echo first; sleep 2; echo second'], { env: twinEnv(home) })
  const started = performance.now()
  const firstAt = await new Promise((done, fail) => {
    const timer = setTimeout(() => fail(new Error('no output within 1.5 s')), 1500)
    child.stdout.once('data', () => { clearTimeout(timer); done(performance.now() - started) })
  })
  assert.ok(firstAt < 1500, `first line after ${firstAt} ms`)
  const code = await new Promise((done) => child.on('close', done))
  assert.equal(code, 0)
})

test('sh: a host that hangs up kills the command and what it started', T, async (t) => {
  const { s, home } = await withAgent(t)
  const marker = `twin-sh-${process.pid}-${Date.now()}`
  const child = startProcess(s, BIN, ['sh', 'demo', '--', `sleep 30 & exec -a ${marker} sleep 31`], { env: twinEnv(home) })
  const alive = () => { try { return execFileSync('/usr/bin/pgrep', ['-f', marker]).toString().trim() !== '' } catch { return false } }
  for (let i = 0; i < 50 && !alive(); i++) await new Promise((r) => setTimeout(r, 100))
  assert.ok(alive(), 'the command runs')
  child.kill('SIGTERM')
  for (let i = 0; i < 50 && alive(); i++) await new Promise((r) => setTimeout(r, 100))
  assert.ok(!alive(), 'the command is gone after the host hung up')
})
