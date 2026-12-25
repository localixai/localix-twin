// A run of held-case.mjs as scripts/score.mjs runs the cases, for interrupt.test.mjs to interrupt.
import { existsSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { ROOT, startProcess, until } from './proc.mjs'

const lib = dirname(fileURLToPath(import.meta.url))

// Starts a run that holds `kind`'s processes. `ready()` resolves once they are up, with their ids
// by name; `exited` resolves with the run's exit code.
export function startHeldRun(s, kind, timeout) {
  const dir = s.tmp()
  const options = {
    dest: join(dir, 'results.jsonl'),
    concurrency: 1,
    timeout,
    cwd: ROOT,
    env: { ...process.env, HELD_KIND: kind, HELD_PIDS: join(dir, 'pids.json') },
  }
  // node:test refuses to run inside itself unless this is gone.
  delete options.env.NODE_TEST_CONTEXT
  const script = `const { runFiles } = await import(${JSON.stringify(pathToFileURL(join(lib, 'run.mjs')).href)})
    console.log(JSON.stringify(await runFiles([${JSON.stringify(join(lib, 'held-case.mjs'))}], ${JSON.stringify(options)})))`
  const run = startProcess(s, process.execPath, ['--input-type=module', '--eval', script])
  const exited = new Promise((done) => run.on('close', (code) => done(code)))
  // The run stops its own files only when it is asked to, so this comes before anything is awaited:
  // the case may be interrupted, or the wait for the ids fail, at any moment.
  s.defer(async () => {
    run.kill('SIGTERM')
    await exited
  })
  const ready = async () => {
    await until(() => existsSync(options.env.HELD_PIDS), 40000, `the held run to start; stderr ${run.errors()}`)
    return JSON.parse(readFileSync(options.env.HELD_PIDS, 'utf8'))
  }
  return { run, exited, ready }
}
