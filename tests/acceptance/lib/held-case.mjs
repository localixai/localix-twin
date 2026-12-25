// Not a case of the exam: what interrupt.test.mjs runs and interrupts. It starts the processes
// HELD_KIND names, writes their ids to HELD_PIDS and never ends by itself.
import { test } from 'node:test'
import { readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BIN, ok, scope, twin, twinEnv } from './proc.mjs'
import { startGuest } from './guest.mjs'
import { startAndroid } from './fake-android.mjs'
import { startHeldRun } from './held-run.mjs'

const { HELD_KIND, HELD_PIDS } = process.env

const start = {
  // The agent, a child of this process.
  async guest(s) {
    return { guest: (await startGuest(s, s.tmp())).child.pid }
  },
  // A stand-in Android twin: its runner, emulator and agent are in process groups of their own.
  async android(s) {
    const { home, fake, env } = startAndroid(s, BIN)
    ok(await twin(['create', 'droid', '--os', 'android', '--json'], { env }))
    ok(await twin(['up', 'droid', '--wait', '--json'], { env, timeout: 30000 }))
    const pid = (file) => JSON.parse(readFileSync(file, 'utf8')).pid
    return {
      runner: pid(join(home, 'twins', 'droid', 'vm', 'run.json')),
      emulator: pid(join(fake.state, 'emulator.json')),
      agent: pid(join(fake.state, 'agent.json')),
    }
  },
  // Another such run, with the ids of its processes.
  async run(s) {
    const pids = await startHeldRun(s, 'guest', 60000).ready()
    return Object.fromEntries(Object.entries(pids).map(([name, pid]) => [`held ${name}`, pid]))
  },
}

// A file writes to its runner between its cases too, and so learns that the runner is gone.
setInterval(() => process.stdout.write('held\n'), 100).unref()

test('held until interrupted', async (t) => {
  const pids = { tests: process.ppid, file: process.pid, ...(await start[HELD_KIND](scope(t))) }
  writeFileSync(`${HELD_PIDS}.new`, JSON.stringify(pids))
  renameSync(`${HELD_PIDS}.new`, HELD_PIDS)
  await new Promise((done) => setTimeout(done, 80000))
})
