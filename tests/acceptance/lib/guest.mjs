// `twin guest serve` started on this machine, and a client of its newline-delimited JSON (T21, T24-T26).
import assert from 'node:assert/strict'
import { connect as netConnect } from 'node:net'
import { BIN, startProcess, twinEnv } from './proc.mjs'

// Starts the agent, `more` added to its arguments; with port 0 resolves the URL from its first
// stdout line.
export async function startGuest(s, home, listen = 'tcp://127.0.0.1:0', more = []) {
  const child = startProcess(s, BIN, ['guest', 'serve', '--listen', listen, ...more], { env: twinEnv(home) })
  if (!listen.startsWith('tcp://') || !listen.endsWith(':0')) return { child, url: listen }
  const firstLine = await new Promise((done, fail) => {
    let text = ''
    const timer = setTimeout(() => fail(new Error(`twin guest serve printed no line in 5 s; stdout ${JSON.stringify(text)} stderr ${child.errors().slice(0, 400)}`)), 5000)
    child.stdout.on('data', (b) => {
      text += b.toString('utf8')
      const i = text.indexOf('\n')
      if (i >= 0) {
        clearTimeout(timer)
        done(text.slice(0, i))
      }
    })
    child.on('close', (code) => {
      clearTimeout(timer)
      fail(new Error(`twin guest serve exited (${code}); stderr ${child.errors().slice(0, 400)}`))
    })
  })
  const m = /^listening (tcp:\/\/127\.0\.0\.1:(\d+))\s*$/.exec(firstLine)
  assert.ok(m, `first stdout line is "listening tcp://127.0.0.1:<port>", got ${JSON.stringify(firstLine)}`)
  assert.ok(Number(m[2]) > 0, 'a real port was picked')
  return { child, url: m[1], port: Number(m[2]), firstLine }
}

// A connection to the agent: send requests, match responses by id.
export function connectAgent(s, url) {
  return new Promise((done, fail) => {
    let target
    if (url.startsWith('tcp://')) {
      const u = new URL(url)
      target = { host: u.hostname, port: Number(u.port) }
    } else if (url.startsWith('unix:')) target = { path: url.slice(5) }
    else return fail(new Error(`cannot connect to ${url}`))
    const socket = netConnect(target)
    const waiting = new Map()
    const extra = []
    let closed = false
    let parts = []
    socket.on('data', (b) => {
      let start = 0
      let i
      while ((i = b.indexOf(10, start)) >= 0) {
        parts.push(b.subarray(start, i))
        start = i + 1
        const line = Buffer.concat(parts).toString('utf8')
        parts = []
        if (!line.trim()) continue
        let msg
        try {
          msg = JSON.parse(line)
        } catch {
          extra.push(line)
          continue
        }
        const key = JSON.stringify(msg.id)
        if (waiting.has(key)) {
          const w = waiting.get(key)
          waiting.delete(key)
          w(msg)
        } else extra.push(msg)
      }
      if (start < b.length) parts.push(Buffer.from(b.subarray(start)))
    })
    socket.on('close', () => {
      closed = true
      for (const [, w] of waiting) w({ closed: true })
      waiting.clear()
    })
    socket.on('error', (e) => {
      if (!closed) fail(e)
    })
    s.defer(() => socket.destroy())
    socket.on('connect', () =>
      done({
        socket,
        extra,
        write(text) {
          socket.write(text)
        },
        // Sends one request and resolves its response.
        request(req, timeout = 15000) {
          return new Promise((ok, no) => {
            const key = JSON.stringify(req.id)
            const timer = setTimeout(() => {
              waiting.delete(key)
              no(new Error(`no answer to ${JSON.stringify(req).slice(0, 200)} in ${timeout} ms`))
            }, timeout)
            waiting.set(key, (m) => {
              clearTimeout(timer)
              ok(m)
            })
            socket.write(`${JSON.stringify(req)}\n`)
          })
        },
        // Registers interest in an id without sending (for pipelined writes).
        expect(id, timeout = 15000) {
          return new Promise((ok, no) => {
            const key = JSON.stringify(id)
            const timer = setTimeout(() => {
              waiting.delete(key)
              no(new Error(`no answer for id ${key} in ${timeout} ms`))
            }, timeout)
            waiting.set(key, (m) => {
              clearTimeout(timer)
              ok(m)
            })
          })
        },
      }),
    )
  })
}
