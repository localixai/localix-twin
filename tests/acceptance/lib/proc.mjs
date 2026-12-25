// Running the built `twin` binary and the processes a case needs, with every one of them stopped
// when the case ends. The binary is the release build at target/release/twin (docs/CONTRACT.md).
import { spawn } from 'node:child_process'
import { mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { createServer } from 'node:net'
import { constants, tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'

const here = dirname(fileURLToPath(import.meta.url))

// The repository: the working directory the score runs in, else two levels above this folder.
export const ROOT = process.env.TWIN_REPO ? resolve(process.env.TWIN_REPO) : resolve(here, '..', '..', '..')
// TWIN_TEST_BIN is set by the score scripts only when the build failed, so no stale binary scores.
export const BIN = process.env.TWIN_TEST_BIN ?? join(ROOT, 'target', 'release', 'twin')

// What is running now: the cases' cleanups, and the processes started here.
const cleanups = new Set()
const running = new Set()

// Nothing started here outlives this process, however it ends short of SIGKILL.
process.on('exit', () => {
  for (const child of running) child.kill('SIGKILL')
})

// An interrupted run (lib/run.mjs) skips the cases' own `after` hooks, so the open cases are cleaned
// up here: they alone know of processes in other groups, such as a twin's runner.
let interrupted = false
async function interrupt(signal) {
  if (interrupted) return
  interrupted = true
  await Promise.all([...cleanups].map((clean) => clean()))
  process.exit(128 + constants.signals[signal])
}
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, interrupt)
// A file whose runner is gone learns it from a write. Unhandled, that error ends the process without
// its `exit` event, and what it started lives on.
process.stdout.on('error', () => interrupt('SIGPIPE'))

function start(command, args, options) {
  const child = spawn(command, args, { ...options, stdio: ['pipe', 'pipe', 'pipe'] })
  running.add(child)
  child.on('error', () => running.delete(child))
  child.on('exit', () => running.delete(child))
  child.stdin.on('error', () => {})
  return child
}

// Collects what a case started and stops it after the case, pass or fail.
export function scope(t) {
  if (interrupted) throw new Error('the run was interrupted')
  const undo = []
  let cleaned
  const clean = () => (cleaned ??= (async () => {
    for (const fn of undo.reverse()) {
      try {
        await fn()
      } catch {
        // cleanup is best effort
      }
    }
    cleanups.delete(clean)
  })())
  cleanups.add(clean)
  t.after(clean)
  return {
    defer(fn) {
      undo.push(fn)
    },
    tmp(prefix = 'twin-') {
      const dir = realpathSync(mkdtempSync(join(tmpdir(), prefix)))
      undo.push(() => rmSync(dir, { recursive: true, force: true }))
      return dir
    },
    // A short folder under /tmp, for unix sockets (their paths are limited to about 100 bytes).
    shortTmp() {
      const dir = realpathSync(mkdtempSync('/tmp/tw-'))
      undo.push(() => rmSync(dir, { recursive: true, force: true }))
      return dir
    },
  }
}

// The environment every twin process gets: its own home, UTC, and HOME pointed away from the user.
export function twinEnv(home, extra = {}) {
  return { ...process.env, TZ: 'UTC', TWIN_HOME: home, HOME: home, ...extra }
}

// Runs `twin <args>` to its end; never rejects. `ms` is the wall time from spawn to exit.
export function twin(args, { home, env, input, timeout = 20000, cwd } = {}) {
  return runProcess(BIN, args, { env: env ?? twinEnv(home), input, timeout, cwd })
}

export function runProcess(command, args, { env, input, timeout = 20000, cwd } = {}) {
  return new Promise((done) => {
    const started = performance.now()
    let child
    try {
      child = start(command, args, { env: env ?? process.env, cwd })
    } catch (error) {
      done({ code: null, signal: null, stdout: '', stderr: String(error), ms: 0, error, pid: undefined })
      return
    }
    const out = []
    const err = []
    let timedOut = false
    const timer = setTimeout(() => {
      timedOut = true
      child.kill('SIGKILL')
    }, timeout)
    child.stdout.on('data', (b) => out.push(b))
    child.stderr.on('data', (b) => err.push(b))
    let failed
    child.on('error', (error) => {
      failed = error
    })
    child.on('close', (code, signal) => {
      clearTimeout(timer)
      done({
        code,
        signal,
        stdout: Buffer.concat(out).toString('utf8'),
        stderr: Buffer.concat(err).toString('utf8') + (failed ? String(failed) : ''),
        ms: performance.now() - started,
        timedOut,
        error: failed,
        pid: child.pid,
      })
    })
    if (input !== undefined) child.stdin.end(input)
    else child.stdin.end()
  })
}

function describe(r) {
  return `exit ${r.code}${r.signal ? ` signal ${r.signal}` : ''}${r.timedOut ? ' (killed: took too long)' : ''}\nstdout: ${r.stdout.slice(0, 600)}\nstderr: ${r.stderr.slice(0, 600)}`
}

// The one JSON value on stdout (§3: with --json stdout holds exactly one JSON value).
export function json(r) {
  try {
    return JSON.parse(r.stdout)
  } catch {
    assert.fail(`stdout is not exactly one JSON value\n${describe(r)}`)
  }
}

export function ok(r) {
  assert.equal(r.code, 0, `expected exit 0\n${describe(r)}`)
  return r
}

// A --json failure: `{"error":{"code","message"}}` on stdout and the given exit code (§3).
export function failsWith(r, code, exit) {
  if (exit !== undefined) {
    if (Array.isArray(exit)) assert.ok(exit.includes(r.code), `expected exit in ${exit}\n${describe(r)}`)
    else assert.equal(r.code, exit, `expected exit ${exit}\n${describe(r)}`)
  } else {
    assert.ok(r.code !== 0 && r.code !== null, `expected a non-zero exit\n${describe(r)}`)
  }
  const value = json(r)
  assert.ok(value && typeof value === 'object' && !Array.isArray(value), `expected an object\n${describe(r)}`)
  assert.deepEqual(Object.keys(value), ['error'], `the failure object holds only "error"\n${describe(r)}`)
  assert.equal(typeof value.error.message, 'string', `error.message is a string\n${describe(r)}`)
  if (Array.isArray(code)) assert.ok(code.includes(value.error.code), `expected code in ${code}\n${describe(r)}`)
  else if (code !== undefined) assert.equal(value.error.code, code, `expected code ${code}\n${describe(r)}`)
  else assert.equal(typeof value.error.code, 'string')
  return value.error
}

export { describe }

// A port nothing listens on: bound once, then released.
export function closedPort() {
  return new Promise((done, fail) => {
    const s = createServer()
    s.on('error', fail)
    s.listen(0, '127.0.0.1', () => {
      const { port } = s.address()
      s.close(() => done(port))
    })
  })
}

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

// Waits until `check()` is truthy, polling the test's own state (never the system under test).
export async function until(check, timeout = 5000, what = 'condition') {
  const end = Date.now() + timeout
  for (;;) {
    const v = await check()
    if (v) return v
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`)
    await sleep(20)
  }
}

// Starts a long-running process; it is killed when the case ends.
export function startProcess(s, command, args, { env, cwd } = {}) {
  const child = start(command, args, { env: env ?? process.env, cwd })
  const stdout = []
  const stderr = []
  child.stdout.on('data', (b) => stdout.push(b))
  child.stderr.on('data', (b) => stderr.push(b))
  child.output = () => Buffer.concat(stdout).toString('utf8')
  child.errors = () => Buffer.concat(stderr).toString('utf8')
  s.defer(() => {
    if (child.exitCode === null && child.signalCode === null) child.kill('SIGKILL')
  })
  return child
}

// Attaches a twin through the command line; asserts success.
export async function attach(home, name, screen, { agent, os } = {}) {
  const args = ['attach', name, '--screen', screen, '--json']
  if (agent) args.push('--agent', agent)
  if (os) args.push('--os', os)
  const r = await twin(args, { home })
  ok(r)
  return r
}
