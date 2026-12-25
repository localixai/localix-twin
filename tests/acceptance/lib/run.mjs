// One `node --test` run of exam files, as scripts/score.mjs starts it. A run stopped before its end
// is asked with SIGTERM, which node's runner passes to the files; each file then stops what its
// cases started (lib/proc.mjs). SIGKILL would leave those processes running with no parent.
import { spawn } from 'node:child_process'
import { constants } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const reporter = pathToFileURL(join(dirname(fileURLToPath(import.meta.url)), '..', 'reporter.mjs')).href
const SIGNALS = ['SIGINT', 'SIGTERM', 'SIGHUP']
// How long a runner asked to stop may take before it is killed.
const GRACE = 5000

// Runs the files to their end; `error` says why a run stopped early. A signal to this process stops
// the run, then ends this process with the signal's exit code.
export async function runFiles(files, { dest, concurrency, timeout, env, cwd }) {
  let run
  let error
  let signal
  let kill
  const stop = () => {
    run.kill('SIGTERM')
    kill ??= setTimeout(() => run.kill('SIGKILL'), GRACE)
  }
  const onSignal = (name) => {
    signal ??= name
    stop()
  }
  // Before the runner starts: a signal in between would end this process alone.
  for (const name of SIGNALS) process.on(name, onSignal)
  run = spawn(process.execPath, [
    '--test',
    `--test-reporter=${reporter}`,
    `--test-reporter-destination=${dest}`,
    `--test-concurrency=${concurrency}`,
    '--test-timeout=90000',
    '--test-force-exit',
    ...files,
  ], { cwd, env, stdio: 'ignore' })
  const limit = setTimeout(() => {
    error = `it took longer than ${timeout} ms`
    stop()
  }, timeout)
  await new Promise((done) => {
    run.on('close', done)
    run.on('error', (e) => {
      error = e.message
      done()
    })
  })
  clearTimeout(limit)
  clearTimeout(kill)
  for (const name of SIGNALS) process.off(name, onSignal)
  if (signal) process.exit(128 + constants.signals[signal])
  return { error }
}
