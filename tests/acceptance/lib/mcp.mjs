// An MCP stdio client: newline-delimited JSON-RPC 2.0 to `twin mcp` (T22, T29-T32).
import assert from 'node:assert/strict'
import { BIN, startProcess, twinEnv } from './proc.mjs'

export function startMcp(s, home, { command = BIN, args = ['mcp'], env, cwd } = {}) {
  const child = startProcess(s, command, args, { env: env ?? twinEnv(home), cwd })
  const lines = []
  const badLines = []
  const waiting = new Map()
  const unsolicited = []
  let rest = ''
  let nextId = 1
  child.stdout.on('data', (b) => {
    rest += b.toString('utf8')
    let i
    while ((i = rest.indexOf('\n')) >= 0) {
      const line = rest.slice(0, i).replace(/\r$/, '')
      rest = rest.slice(i + 1)
      if (line.trim() === '') continue
      lines.push(line)
      let msg
      try {
        msg = JSON.parse(line)
      } catch {
        badLines.push(line)
        continue
      }
      if (msg && msg.id !== undefined && waiting.has(msg.id)) {
        const w = waiting.get(msg.id)
        waiting.delete(msg.id)
        w(msg)
      } else unsolicited.push(msg)
    }
  })
  const exited = new Promise((done) => child.on('close', (code) => done(code)))
  const client = {
    child,
    lines,
    badLines,
    unsolicited,
    exited,
    send(obj) {
      child.stdin.write(`${JSON.stringify(obj)}\n`)
    },
    request(method, params, { timeout = 15000, id } = {}) {
      const rid = id ?? nextId++
      const msg = { jsonrpc: '2.0', id: rid, method }
      if (params !== undefined) msg.params = params
      return new Promise((done, fail) => {
        const timer = setTimeout(() => {
          waiting.delete(rid)
          fail(new Error(`no answer to ${method} within ${timeout} ms; stderr: ${child.errors().slice(0, 500)}`))
        }, timeout)
        waiting.set(rid, (m) => {
          clearTimeout(timer)
          done(m)
        })
        exited.then((code) => {
          if (waiting.has(rid)) {
            clearTimeout(timer)
            waiting.delete(rid)
            fail(new Error(`twin mcp exited (${code}) before answering ${method}; stderr: ${child.errors().slice(0, 500)}`))
          }
        })
        client.send(msg)
      })
    },
    notify(method, params) {
      const msg = { jsonrpc: '2.0', method }
      if (params !== undefined) msg.params = params
      client.send(msg)
    },
    async init() {
      const r = await client.request('initialize', {
        protocolVersion: '2025-06-18',
        capabilities: {},
        clientInfo: { name: 'twin-acceptance', version: '0.0.0' },
      })
      assert.ok(r.result, `initialize failed: ${JSON.stringify(r)}`)
      client.notify('notifications/initialized')
      return r.result
    },
    // tools/call; returns the result (asserting it is a result, not a JSON-RPC error).
    async call(name, args = {}, opts) {
      const r = await client.request('tools/call', { name, arguments: args }, opts)
      assert.ok(r.result, `tools/call ${name} answered no result: ${JSON.stringify(r).slice(0, 500)}`)
      return r.result
    },
    // A call that must succeed: no isError.
    async callOk(name, args = {}, opts) {
      const res = await client.call(name, args, opts)
      assert.notEqual(res.isError, true, `${name} failed: ${JSON.stringify(res).slice(0, 600)}`)
      return res
    },
  }
  return client
}

export function texts(result) {
  return (result.content ?? []).filter((c) => c.type === 'text').map((c) => c.text).join('\n')
}

export function images(result) {
  return (result.content ?? []).filter((c) => c.type === 'image')
}
