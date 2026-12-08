// T49 record start, stop, status into a folder on this Mac; T50 the agent's record stream;
// T51 the acts kept while recording and the live camera's film.
// A fake agent streams a macOS twin's video; a twin with no macOS agent is recorded from a fake
// screen by this Mac's own encoder.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'node:net'
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { attach, failsWith, json, ok, scope, twin } from './lib/proc.mjs'
import { connectAgent, startGuest } from './lib/guest.mjs'
import { startRfb } from './lib/rfb.mjs'
import { startMcp, texts } from './lib/mcp.mjs'

const T = { timeout: 30000 }

// An agent that answers `record` with chunks every 30 ms until `record.stop` or the connection
// closing, and `record.stop` once the last message went out. `fail` makes `record` fail at once.
async function fakeAgent(s, { fail } = {}) {
  const state = { sent: [], requests: [], hungUp: 0, running: null }
  const server = createServer((sock) => {
    let rest = ''
    sock.on('data', (b) => {
      rest += b.toString('utf8')
      let i
      while ((i = rest.indexOf('\n')) >= 0) {
        const req = JSON.parse(rest.slice(0, i))
        rest = rest.slice(i + 1)
        state.requests.push(req)
        const write = (v) => sock.write(JSON.stringify(v) + '\n')
        if (req.op === 'record') {
          if (fail) return write({ id: req.id, error: { code: 'guest', message: 'no screen here' } })
          if (state.running) return write({ id: req.id, error: { code: 'exists', message: 'one runs' } })
          let n = 0
          const finish = () => {
            clearInterval(timer)
            const bytes = state.sent.reduce((a, c) => a + c.length, 0)
            write({ id: req.id, done: true, frames: n, ms: n * 30, bytes })
            state.running = null
          }
          const send = () => {
            const chunk = Buffer.from(n === 0 ? 'ftyp-header' : `moof-${n}`)
            state.sent.push(chunk)
            n += 1
            write({ id: req.id, chunk: chunk.toString('base64') })
          }
          send()
          const timer = setInterval(send, 30)
          state.running = { finish }
          sock.on('close', () => {
            if (state.running) {
              state.hungUp += 1
              clearInterval(timer)
              state.running = null
            }
          })
        } else if (req.op === 'record.stop') {
          if (!state.running) return write({ id: req.id, error: { code: 'not_found', message: 'none' } })
          state.running.finish()
          write({ id: req.id, ok: true })
        } else write({ id: req.id, error: { code: 'usage', message: `fake: ${req.op}` } })
      }
    })
    sock.on('error', () => {})
  })
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  s.defer(() => server.close())
  return { url: `tcp://127.0.0.1:${server.address().port}`, state }
}

async function recordingTwin(t, opts) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 400, height: 300 })
  s.defer(() => rfb.close())
  const agent = await fakeAgent(s, opts)
  await attach(home, 'demo', rfb.url(), { agent: agent.url })
  const run = (args) => twin([...args, '--json'], { home })
  return { s, home, agent, run, out: join(s.tmp(), 'videos', 'new') }
}

test('record: start writes into a new folder, status follows, stop leaves the whole file', T, async (t) => {
  const { agent, run, out } = await recordingTwin(t)
  const start = await run(['record', 'start', 'demo', '--to', out, '--fps', '30'])
  ok(start)
  const { path, pid } = json(start)
  assert.ok(path.startsWith(out), `inside --to: ${path}`)
  assert.match(path.slice(out.length + 1), /^demo-\d{8}T\d{6}Z\.mp4$/)
  assert.ok(Number.isInteger(pid) && pid > 0)
  assert.ok(statSync(path).size > 0, 'the first bytes are there when start returns')
  assert.deepEqual(agent.state.requests[0], { id: 1, op: 'record', fps: 30, cursor: true, codec: 'h264' })
  const st = json(await run(['record', 'status', 'demo']))
  assert.equal(st.recording, true)
  assert.equal(st.path, path)
  failsWith(await run(['record', 'start', 'demo', '--to', out]), 'exists', 1)
  const stop = await run(['record', 'stop', 'demo'])
  ok(stop)
  const done = json(stop)
  const sent = Buffer.concat(agent.state.sent)
  assert.equal(done.path, path)
  assert.equal(done.bytes, sent.length)
  assert.ok(done.frames >= 1)
  assert.deepEqual(readFileSync(path), sent, 'the file holds every chunk, in order')
  assert.deepEqual(json(await run(['record', 'status', 'demo'])), { recording: false })
  failsWith(await run(['record', 'stop', 'demo']), 'not_found', 3)
})

test('record: options pass to the agent; out-of-range ones are usage', T, async (t) => {
  const { agent, run, out } = await recordingTwin(t)
  ok(await run(['record', 'start', 'demo', '--to', out, '--fps', '120', '--no-cursor', '--codec', 'hevc']))
  assert.deepEqual(agent.state.requests[0], { id: 1, op: 'record', fps: 120, cursor: false, codec: 'hevc' })
  ok(await run(['record', 'stop', 'demo']))
  for (const bad of [['--fps', '0'], ['--fps', '121'], ['--codec', 'vp9']]) {
    failsWith(await run(['record', 'start', 'demo', '--to', out, ...bad]), 'usage', 2)
  }
  failsWith(await run(['record', 'start', 'demo']), 'usage', 2)
})

test('record: the agent failing before any byte fails start and leaves no file', T, async (t) => {
  const { run, out } = await recordingTwin(t, { fail: true })
  failsWith(await run(['record', 'start', 'demo', '--to', out]), 'guest')
  assert.deepEqual(readdirSync(out), [])
  assert.deepEqual(json(await run(['record', 'status', 'demo'])), { recording: false })
})

// A twin with no macOS agent is recorded on this Mac from its screen's frames (T49).
async function screenTwin(t, { changes, os, agent } = {}) {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 400, height: 300, changes })
  s.defer(() => rfb.close())
  await attach(home, 'demo', rfb.url(), { agent, os })
  const run = (args) => twin([...args, '--json'], { home })
  return { s, rfb, run, out: join(s.tmp(), 'videos') }
}

const isMp4 = (path) => readFileSync(path).subarray(4, 8).toString('latin1') === 'ftyp'

test('T49: a twin with no agent is recorded from its screen, each change at most --fps a second', T, async (t) => {
  const { run, out } = await screenTwin(t, { changes: { every: 20 } })
  const start = await run(['record', 'start', 'demo', '--to', out, '--fps', '10'])
  ok(start)
  const { path } = json(start)
  assert.match(path.slice(out.length + 1), /^demo-\d{8}T\d{6}Z\.mp4$/)
  assert.ok(statSync(path).size > 0, 'the first bytes are there when start returns')
  assert.equal(json(await run(['record', 'status', 'demo'])).recording, true)
  failsWith(await run(['record', 'start', 'demo', '--to', out]), 'exists', 1)
  await new Promise((r) => setTimeout(r, 2000))
  const done = json(await run(['record', 'stop', 'demo']))
  assert.equal(done.path, path)
  assert.equal(done.bytes, statSync(path).size, 'the file is whole when stop answers')
  assert.ok(isMp4(path), 'an MP4 file')
  const seconds = done.ms / 1000
  assert.ok(seconds >= 1.5, `it lasts until the stop: ${done.ms} ms`)
  assert.ok(done.frames >= 10, `the screen changed 50 times a second: ${done.frames} frames`)
  assert.ok(done.frames <= 10 * seconds + 3, `at most --fps 10: ${done.frames} in ${done.ms} ms`)
  assert.deepEqual(json(await run(['record', 'status', 'demo'])), { recording: false })
  failsWith(await run(['record', 'stop', 'demo']), 'not_found', 3)
})

test('T49: a still screen is written again, so start answers and the file grows', T, async (t) => {
  const { run, out } = await screenTwin(t)
  const began = Date.now()
  const { path } = json(await run(['record', 'start', 'demo', '--to', out, '--codec', 'hevc']))
  assert.ok(Date.now() - began < 6000, 'start answers within seconds on a still screen')
  const first = statSync(path).size
  await new Promise((r) => setTimeout(r, 2500))
  assert.ok(statSync(path).size > first, 'the file grows while the screen is still')
  const done = json(await run(['record', 'stop', 'demo']))
  assert.ok(isMp4(path))
  assert.ok(done.frames >= 2, `the still picture repeats: ${done.frames} frames`)
})

test('T49: a Linux twin is recorded on this Mac even with an agent, which is never asked', T, async (t) => {
  const s = scope(t)
  const agent = await fakeAgent(s)
  const { run, out } = await screenTwin(t, { os: 'linux', agent: agent.url, changes: { every: 50 } })
  const { path } = json(await run(['record', 'start', 'demo', '--to', out]))
  const done = json(await run(['record', 'stop', 'demo']))
  assert.ok(isMp4(path) && done.frames >= 1)
  assert.deepEqual(agent.state.requests, [], 'the agent records only on macOS')
})

test('record: the pump ending closes the stream, and the agent stops', T, async (t) => {
  const { agent, run, out } = await recordingTwin(t)
  const { pid } = json(await run(['record', 'start', 'demo', '--to', out]))
  process.kill(pid, 'SIGKILL')
  const deadline = Date.now() + 5000
  while (agent.state.hungUp === 0 && Date.now() < deadline) await new Promise((r) => setTimeout(r, 20))
  assert.equal(agent.state.hungUp, 1)
  assert.deepEqual(json(await run(['record', 'status', 'demo'])), { recording: false })
  assert.ok(existsSync(out))
})

test('T50: the real agent checks record options and answers record.stop with none running', T, async (t) => {
  const s = scope(t)
  const g = await startGuest(s, s.tmp())
  const c = await connectAgent(s, g.url)
  const bad = await c.request({ id: 1, op: 'record', fps: 0 })
  assert.equal(bad.error.code, 'usage')
  const codec = await c.request({ id: 2, op: 'record', codec: 'vp9' })
  assert.equal(codec.error.code, 'usage')
  const stop = await c.request({ id: 3, op: 'record.stop' })
  assert.equal(stop.error.code, 'not_found')
})

test('MCP: the record tools are listed and answer like the commands', T, async (t) => {
  const s = scope(t)
  const home = s.tmp()
  const rfb = await startRfb({ width: 400, height: 300 })
  s.defer(() => rfb.close())
  const agent = await fakeAgent(s)
  await attach(home, 'demo', rfb.url(), { agent: agent.url })
  const mcp = startMcp(s, home)
  await mcp.init()
  const names = (await mcp.request('tools/list', {})).result.tools.map((x) => x.name)
  for (const n of ['twin_record_start', 'twin_record_stop', 'twin_record_status', 'twin_record_camera', 'twin_record_sheet']) assert.ok(names.includes(n), n)
  const out = join(s.tmp(), 'v')
  const started = JSON.parse(texts(await mcp.callOk('twin_record_start', { name: 'demo', to: out })))
  assert.ok(statSync(started.path).size > 0)
  assert.equal(JSON.parse(texts(await mcp.callOk('twin_record_status', { name: 'demo' }))).recording, true)
  const stopped = JSON.parse(texts(await mcp.callOk('twin_record_stop', { name: 'demo' })))
  assert.equal(stopped.bytes, Buffer.concat(agent.state.sent).length)
})

// T49, T51: what twin does on the screen while it records is kept beside the video.
test('record: --clicks passes to the agent; input while recording becomes the acts file', T, async (t) => {
  const { agent, run, out } = await recordingTwin(t)
  ok(await run(['record', 'start', 'demo', '--to', out, '--clicks']))
  assert.equal(agent.state.requests[0].clicks, true)
  ok(await run(['click', 'demo', '100', '120', '--space', 'screen']))
  ok(await run(['type', 'demo', 'hi']))
  const done = json(await run(['record', 'stop', 'demo']))
  assert.ok(done.acts && done.acts.endsWith('.acts.json'), `acts beside the video: ${done.acts}`)
  assert.equal(done.acts, done.path.replace(/\.mp4$/, '.acts.json'))
  const a = JSON.parse(readFileSync(done.acts, 'utf8'))
  assert.deepEqual(a.screen, [400, 300])
  const press = a.acts.find((x) => x.k === 'press')
  assert.ok(press, 'the click is a press')
  assert.deepEqual([press.x, press.y], [100, 120])
  assert.ok(a.acts.some((x) => x.k === 'type'), 'the typing is kept')
  assert.ok(a.acts.every((x) => x.t >= 0), 'acts are timed from the video start')
  assert.equal(done.film, undefined, 'no film unless asked')
})

test('record: input with no recording running leaves no tape', T, async (t) => {
  const { home, run } = await recordingTwin(t)
  ok(await run(['click', 'demo', '10', '10', '--space', 'screen']))
  assert.ok(!existsSync(join(home, 'twins', 'demo', 'record.tape.jsonl')))
})

test('T51: a camera asked for and impossible leaves the video and says why', T, async (t) => {
  const { run, out } = await recordingTwin(t)
  ok(await run(['record', 'start', 'demo', '--to', out, '--camera']))
  ok(await run(['click', 'demo', '50', '50', '--space', 'screen']))
  const stop = await run(['record', 'stop', 'demo'])
  ok(stop)
  const done = json(stop)
  assert.ok(statSync(done.path).size > 0, 'the video stays')
  assert.equal(typeof done.filmError, 'string', 'the fake video cannot be filmed, and stop says so')
})

test('T51: record camera checks its options and needs the acts file', T, async (t) => {
  const { run, out } = await recordingTwin(t)
  const { path } = json(await run(['record', 'start', 'demo', '--to', out]))
  ok(await run(['record', 'stop', 'demo']))
  for (const bad of [['--zoom', '0.5'], ['--zoom', '5'], ['--aspect', '4:3'], ['--codec', 'vp9'], ['--preset', 'cinema'], ['--preset', 'short', '--zoom', '9'], ['--from', '5000', '--to', '1000']]) {
    failsWith(await run(['record', 'camera', path, ...bad]), 'usage', 2)
  }
  failsWith(await run(['record', 'start', 'demo', '--to', out, '--zoom', '9']), 'usage', 2)
  const lone = join(out, 'lone.mp4')
  writeFileSync(lone, 'x')
  failsWith(await run(['record', 'camera', lone]), 'not_found', 3)
  failsWith(await run(['record', 'camera', lone, '--keep-pauses']), 'not_found', 3)
})

test('T52: record sheet checks its options and needs the video', T, async (t) => {
  const { run, out } = await recordingTwin(t)
  failsWith(await run(['record', 'sheet', join(out, 'none.mp4')]), 'not_found', 3)
  mkdirSync(out, { recursive: true })
  const lone = join(out, 'lone.mp4')
  writeFileSync(lone, 'x')
  for (const bad of [['--count', '0'], ['--count', '49'], ['--width', '100'], ['--width', '2000']]) {
    failsWith(await run(['record', 'sheet', lone, ...bad]), 'usage', 2)
  }
})
