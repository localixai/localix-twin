// The exam's own promise: a run stopped before its end, by a signal or by its time limit, leaves no
// process behind. lib/held-case.mjs is run as scripts/score.mjs runs the cases, then interrupted.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { scope } from './lib/proc.mjs'
import { startHeldRun } from './lib/held-run.mjs'

const T = { timeout: 60000 }

const alive = (pid) => {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

async function heldRun(t, kind, timeout) {
  const s = scope(t)
  const { run, exited, ready } = startHeldRun(s, kind, timeout)
  const pids = await ready()
  s.defer(() => {
    for (const pid of Object.values(pids)) if (alive(pid)) process.kill(pid, 'SIGKILL')
  })
  return { run, exited, pids }
}

async function assertGone(pids) {
  const left = () => Object.entries(pids).filter(([, pid]) => alive(pid)).map(([name]) => name)
  const end = Date.now() + 10000
  while (left().length > 0 && Date.now() < end) await new Promise((r) => setTimeout(r, 50))
  assert.deepEqual(left(), [], 'still running after the run was stopped')
}

for (const [signal, code] of [['SIGINT', 130], ['SIGTERM', 143], ['SIGHUP', 129]]) {
  test(`interrupt: a run ended by ${signal} ends the agents its cases started`, T, async (t) => {
    const { run, exited, pids } = await heldRun(t, 'guest', 60000)
    run.kill(signal)
    const ended = await exited
    await assertGone(pids)
    assert.equal(ended, code)
  })
}

test('interrupt: a run past its time limit ends the agents its cases started', T, async (t) => {
  const { exited, pids } = await heldRun(t, 'guest', 5000)
  await exited
  await assertGone(pids)
})

test('interrupt: a twin, its emulator and its agent end with the run, though in groups of their own', T, async (t) => {
  const { run, exited, pids } = await heldRun(t, 'android', 60000)
  run.kill('SIGTERM')
  const ended = await exited
  await assertGone(pids)
  assert.equal(ended, 143)
})

// This file is a case of the exam too: interrupted, it stops the run it holds.
test('interrupt: a run held by a case ends with that case', T, async (t) => {
  const { run, exited, pids } = await heldRun(t, 'run', 60000)
  run.kill('SIGTERM')
  const ended = await exited
  await assertGone(pids)
  assert.equal(ended, 143)
})

test('interrupt: a file whose runner is gone ends the agents it started', T, async (t) => {
  const { pids } = await heldRun(t, 'guest', 60000)
  process.kill(pids.tests, 'SIGKILL')
  await assertGone(pids)
})
