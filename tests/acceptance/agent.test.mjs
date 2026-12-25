// T21, T24-T26: the agent protocol of `twin guest serve`, spoken directly over TCP and unix sockets.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { scope, sleep, until } from './lib/proc.mjs'
import { connectAgent, startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }

async function agent(t) {
  const s = scope(t)
  const home = s.tmp()
  const g = await startGuest(s, home)
  const c = await connectAgent(s, g.url)
  return { s, home, g, c }
}

const bytes = (n, seed = 1) => Buffer.from(Array.from({ length: n }, (_, i) => (i * 31 + seed * 7 + (i >> 8)) & 255))

test('agent: port 0 picks a port and the first stdout line is "listening <url>"', T, async (t) => {
  const s = scope(t)
  const g = await startGuest(s, s.tmp())
  assert.match(g.firstLine, /^listening tcp:\/\/127\.0\.0\.1:\d+$/)
})

test('agent: ping answers os, arch, version and protocol under the request\'s id', T, async (t) => {
  const { c } = await agent(t)
  const r = await c.request({ id: 1, op: 'ping' })
  assert.equal(r.id, 1)
  assert.equal(r.os, process.platform === 'darwin' ? 'macos' : 'linux')
  assert.equal(typeof r.arch, 'string')
  assert.ok(r.arch.length > 0)
  assert.equal(typeof r.version, 'string')
  assert.equal(r.protocol, 3, 'T53: the agent says what it can do')
  const named = await c.request({ id: 'abc-7', op: 'ping' })
  assert.equal(named.id, 'abc-7', 'a string id is echoed')
})

test('agent: exec answers exit, stdout, stderr and ms', T, async (t) => {
  const { c } = await agent(t)
  const r = await c.request({ id: 2, op: 'exec', argv: ['/bin/sh', '-c', 'printf "out\\n"; printf "err\\n" >&2'] })
  assert.equal(r.id, 2)
  assert.equal(r.exit, 0)
  assert.equal(r.stdout, 'out\n')
  assert.equal(r.stderr, 'err\n')
  assert.equal(typeof r.ms, 'number')
})

test('agent: exec reports the program\'s exit code', T, async (t) => {
  const { c } = await agent(t)
  const r = await c.request({ id: 3, op: 'exec', argv: ['/bin/sh', '-c', 'exit 7'] })
  assert.equal(r.exit, 7)
})

test('agent: exec passes cwd, env and stdin', T, async (t) => {
  const { s, c } = await agent(t)
  const dir = s.tmp()
  const pwd = await c.request({ id: 4, op: 'exec', argv: ['/bin/pwd', '-P'], cwd: dir })
  assert.equal(pwd.stdout, `${dir}\n`)
  const env = await c.request({ id: 5, op: 'exec', argv: ['/bin/sh', '-c', 'printf %s "$TWIN_PROBE"'], env: { TWIN_PROBE: 'probe-value' } })
  assert.equal(env.stdout, 'probe-value')
  const cat = await c.request({ id: 6, op: 'exec', argv: ['/bin/cat'], stdin: 'piped text\nline two\n' })
  assert.equal(cat.stdout, 'piped text\nline two\n')
})

test('agent: put writes the bytes exactly and answers ok', T, async (t) => {
  const { s, c } = await agent(t)
  const file = join(s.tmp(), 'put.bin')
  const data = bytes(70000)
  const r = await c.request({ id: 7, op: 'put', path: file, data: data.toString('base64') })
  assert.equal(r.id, 7)
  assert.equal(r.ok, true, JSON.stringify(r))
  assert.ok(readFileSync(file).equals(data))
})

test('agent: get answers the bytes exactly', T, async (t) => {
  const { s, c } = await agent(t)
  const file = join(s.tmp(), 'get.bin')
  const data = bytes(50001, 3)
  writeFileSync(file, data)
  const r = await c.request({ id: 8, op: 'get', path: file })
  assert.equal(r.id, 8)
  assert.ok(Buffer.from(r.data, 'base64').equals(data))
})

test('agent: a failure answers {id, error:{code, message}}', T, async (t) => {
  const { s, c } = await agent(t)
  const r = await c.request({ id: 9, op: 'get', path: join(s.tmp(), 'missing.bin') })
  assert.equal(r.id, 9)
  assert.equal(typeof r.error?.code, 'string')
  assert.equal(typeof r.error?.message, 'string')
  assert.equal(r.data, undefined)
  const odd = await c.request({ id: 10, op: 'teleport' })
  assert.equal(odd.id, 10)
  assert.equal(typeof odd.error?.code, 'string', `unknown op: ${JSON.stringify(odd)}`)
})

test('agent: a timeout kills the program and answers timeout', T, async (t) => {
  const { s, c } = await agent(t)
  const marker = join(s.tmp(), 'marker')
  const started = performance.now()
  const r = await c.request({ id: 11, op: 'exec', argv: ['/bin/sh', '-c', `sleep 2; touch ${marker}`], timeoutMs: 300 })
  const took = performance.now() - started
  assert.equal(r.id, 11)
  assert.equal(r.error?.code, 'timeout', JSON.stringify(r))
  assert.ok(took < 1600, `answered after ${took} ms`)
  await sleep(2600)
  assert.ok(!existsSync(marker), 'the program was killed before it finished')
})

test('agent: a program left in the background does not hold exec, and lives on', T, async (t) => {
  const { s, c } = await agent(t)
  const marker = join(s.tmp(), 'marker')
  for (const [id, timeoutMs] of [[14, 5000], [15, undefined]]) {
    const started = performance.now()
    // It writes after the answer: a closed pipe would end it before the marker.
    const r = await c.request({ id, op: 'exec', argv: ['/bin/sh', '-c', `echo hi; (sleep 2; echo late; echo late; touch ${marker}${id}; sleep 4) & exit 3`], timeoutMs }, 10000)
    const took = performance.now() - started
    assert.equal(r.exit, 3, JSON.stringify(r))
    assert.equal(r.stdout, 'hi\n')
    assert.ok(took < 1800, `answered after ${took} ms`)
    await until(() => existsSync(`${marker}${id}`), 5000, 'the background program going on')
  }
  // One that never stops writing: up to a mebibyte of its output is read past the grace, seconds of
  // it on a busy machine, so its own end comes well after.
  const started = performance.now()
  const { stdout } = await c.request({ id: 16, op: 'exec', argv: ['/bin/sh', '-c', '(while :; do echo y; done) & sleep 0.2; pid=$!; (sleep 9; kill $pid) >/dev/null 2>&1 &'] }, 12000)
  const took = performance.now() - started
  assert.ok(stdout.startsWith('y\n'))
  assert.ok(took < 6000, `one that never stops writing holds nothing either: answered after ${took} ms`)
})

test('agent: a deadline inside the grace answers the exit, not a timeout', T, async (t) => {
  const { c } = await agent(t)
  const started = performance.now()
  const r = await c.request({ id: 17, op: 'exec', argv: ['/bin/sh', '-c', 'echo hi; sleep 5 &'], timeoutMs: 300 }, 10000)
  assert.equal(r.exit, 0, JSON.stringify(r))
  assert.ok(performance.now() - started < 1500)
})

test('agent: a web page that posts to its TCP port gets nothing run', T, async (t) => {
  const { s, g, home } = await agent(t)
  const marker = join(home, 'marker')
  const page = await connectAgent(s, g.url)
  const closed = new Promise((done) => page.socket.on('close', () => done(true)))
  const body = `${JSON.stringify({ id: 1, op: 'exec', argv: ['/usr/bin/touch', marker] })}\n`
  page.write(`POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\nContent-Length: ${body.length}\r\n\r\n${body}`)
  assert.ok(await Promise.race([closed, sleep(3000).then(() => false)]), 'the connection is closed')
  await sleep(300)
  assert.ok(!existsSync(marker), 'the body was not run')
  for (const first of ['[1]\n', '\n', '"x"\n']) {
    const odd = await connectAgent(s, g.url)
    const gone = new Promise((done) => odd.socket.on('close', () => done(true)))
    odd.write(first)
    assert.ok(await Promise.race([gone, sleep(3000).then(() => false)]), `closed after ${JSON.stringify(first)}`)
    assert.deepEqual(odd.extra, [])
  }
  const c = await connectAgent(s, g.url)
  assert.equal((await c.request({ id: 2, op: 'ping' })).id, 2, 'a client is served as before')
  c.write('not json\n')
  assert.equal((await c.request({ id: 3, op: 'ping' })).id, 3, 'a bad line later costs its answer alone')
})

test('agent: output over 16 MiB is cut and says truncated', { timeout: 60000 }, async (t) => {
  const { c } = await agent(t)
  const big = await c.request({ id: 12, op: 'exec', argv: ['/bin/sh', '-c', 'head -c 17500000 /dev/zero | tr "\\000" a'] }, 50000)
  assert.equal(big.truncated, true, 'says it was cut')
  assert.ok(big.stdout.length <= 16 * 1024 * 1024, `stdout ${big.stdout.length} bytes`)
  assert.ok(big.stdout.length >= 1024 * 1024, 'keeps what fits')
  const small = await c.request({ id: 13, op: 'exec', argv: ['/bin/sh', '-c', 'head -c 100000 /dev/zero | tr "\\000" b'] }, 20000)
  assert.equal(small.stdout.length, 100000)
  assert.notEqual(small.truncated, true)
})

test('agent: one connection carries many requests, answered by id', T, async (t) => {
  const { c } = await agent(t)
  const ids = [21, 22, 23, 24]
  const waits = ids.map((id) => c.expect(id))
  c.write(ids.map((id) => `${JSON.stringify(id % 2 ? { id, op: 'ping' } : { id, op: 'exec', argv: ['/bin/echo', `n${id}`] })}\n`).join(''))
  const answers = await Promise.all(waits)
  assert.deepEqual(answers.map((a) => a.id), ids)
  assert.equal(answers[0].stdout ?? null, null)
  assert.equal(answers[1].stdout, 'n22\n')
  assert.equal(answers[3].stdout, 'n24\n')
})

test('agent: requests on different connections run at once', T, async (t) => {
  const { s, g } = await agent(t)
  const a = await connectAgent(s, g.url)
  const b = await connectAgent(s, g.url)
  const started = performance.now()
  const [ra, rb] = await Promise.all([
    a.request({ id: 1, op: 'exec', argv: ['/bin/sleep', '1.5'] }),
    b.request({ id: 1, op: 'exec', argv: ['/bin/sleep', '1.5'] }),
  ])
  const took = performance.now() - started
  assert.equal(ra.exit, 0)
  assert.equal(rb.exit, 0)
  assert.ok(took < 2700, `two 1.5 s programs took ${Math.round(took)} ms: they ran one after the other`)
})

test('agent: listens on a unix socket', T, async (t) => {
  const s = scope(t)
  const sock = join(s.shortTmp(), 'agent.sock')
  await startGuest(s, s.tmp(), `unix:${sock}`)
  await until(() => existsSync(sock), 5000, 'the socket file')
  const c = await connectAgent(s, `unix:${sock}`)
  const r = await c.request({ id: 'u', op: 'exec', argv: ['/bin/echo', 'over unix'] })
  assert.equal(r.stdout, 'over unix\n')
})
