// §6 MCP: T22 `twin mcp`, T29 the protocol, T30 the tools, T31 screenshots and coordinates, T32 failures.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { attach, closedPort, json, ok, scope, sleep, twin } from './lib/proc.mjs'
import { assertPixels, decodePng } from './lib/png.mjs'
import { gradient, pointerPresses, startRfb } from './lib/rfb.mjs'
import { images, startMcp, texts } from './lib/mcp.mjs'
import { assertChord, assertTyped } from './lib/keys.mjs'
import { startGuest } from './lib/guest.mjs'

const T = { timeout: 30000 }
const TOOLS = ['twin_list', 'twin_show', 'twin_attach', 'twin_create', 'twin_up', 'twin_down', 'twin_rm', 'twin_images', 'twin_screenshot', 'twin_click', 'twin_type', 'twin_key', 'twin_scroll', 'twin_drag', 'twin_wait', 'twin_exec', 'twin_put', 'twin_get', 'twin_style', 'twin_permissions']

// Starts `twin mcp` on a fresh home, after `setup(s, home)` has recorded what the case needs.
async function server(t, setup) {
  const s = scope(t)
  const home = s.tmp()
  const extra = setup ? await setup(s, home) : {}
  const mcp = startMcp(s, home)
  const init = await mcp.init()
  return { s, home, mcp, init, ...extra }
}

async function withScreen(t, options = {}) {
  return server(t, async (s, home) => {
    const rfb = await startRfb({ width: 800, height: 600, ...options })
    s.defer(() => rfb.close())
    await attach(home, 'demo', rfb.url())
    return { rfb }
  })
}

const settle = () => sleep(300)

test('mcp: initialize answers protocolVersion, serverInfo and the tools capability', T, async (t) => {
  const { init, home } = await server(t)
  assert.equal(typeof init.protocolVersion, 'string')
  assert.equal(init.serverInfo?.name, 'localix-twin')
  const v = json(ok(await twin(['version', '--json'], { home })))
  assert.equal(init.serverInfo?.version, v.version)
  assert.ok(init.capabilities?.tools && typeof init.capabilities.tools === 'object', 'capabilities.tools')
})

test('mcp: notifications get no answer', T, async (t) => {
  const { mcp } = await server(t)
  mcp.notify('notifications/initialized')
  mcp.notify('notifications/cancelled', { requestId: 999, reason: 'none' })
  const r = await mcp.request('ping', undefined, { id: 'after-notes' })
  assert.equal(r.id, 'after-notes')
  await sleep(200)
  assert.deepEqual(mcp.unsolicited, [], 'no message answered a notification')
})

test('mcp: ping answers an empty result', T, async (t) => {
  const { mcp } = await server(t)
  const r = await mcp.request('ping')
  assert.equal(r.jsonrpc, '2.0')
  assert.deepEqual(r.result, {})
})

test('mcp: an unknown method is -32601', T, async (t) => {
  const { mcp } = await server(t)
  const r = await mcp.request('twin/teleport', {})
  assert.equal(r.error?.code, -32601)
  assert.equal(r.result, undefined)
})

test('mcp: stdout carries only JSON-RPC 2.0 messages', T, async (t) => {
  const { mcp } = await server(t)
  await mcp.request('tools/list', {})
  await mcp.request('ping')
  await mcp.call('twin_list', {})
  assert.deepEqual(mcp.badLines, [], 'every stdout line is JSON')
  for (const line of mcp.lines) assert.equal(JSON.parse(line).jsonrpc, '2.0')
})

test('mcp: tools/list names every tool, each with a JSON Schema for its input', T, async (t) => {
  const { mcp } = await server(t)
  const r = await mcp.request('tools/list', {})
  const tools = r.result?.tools ?? []
  const names = tools.map((x) => x.name)
  for (const name of TOOLS) assert.ok(names.includes(name), `${name} in ${names}`)
  for (const tool of tools) {
    assert.equal(tool.inputSchema?.type, 'object', `${tool.name} has an object input schema`)
    assert.equal(typeof tool.description, 'string', `${tool.name} has a description`)
  }
})

test('mcp: every tool says whether it only reads and whether it may destroy', T, async (t) => {
  const { mcp } = await server(t)
  const tools = (await mcp.request('tools/list', {})).result?.tools ?? []
  for (const { name, annotations: a } of tools) {
    assert.equal(typeof a?.readOnlyHint, 'boolean', `${name} says readOnlyHint`)
    assert.equal(typeof a.destructiveHint, 'boolean', `${name} says destructiveHint`)
    assert.ok(!(a.readOnlyHint && a.destructiveHint), `${name} is not both`)
  }
  const reads = tools.filter((x) => x.annotations.readOnlyHint).map((x) => x.name).sort()
  assert.deepEqual(reads, ['twin_images', 'twin_list', 'twin_permissions', 'twin_record_status', 'twin_screenshot', 'twin_show', 'twin_wait'])
  for (const name of ['twin_rm', 'twin_put', 'twin_get', 'twin_do', 'twin_style', 'twin_exec', 'twin_record_camera', 'twin_record_sheet']) {
    assert.equal(tools.find((x) => x.name === name).annotations.destructiveHint, true, name)
  }
  for (const name of ['twin_do', 'twin_style']) {
    assert.match(tools.find((x) => x.name === name).description, /this Mac/, `${name} says it uses this Mac's files`)
  }
})

test('mcp: tool arguments are the commands\' arguments in camelCase', T, async (t) => {
  const { mcp } = await server(t)
  const tools = Object.fromEntries(((await mcp.request('tools/list', {})).result?.tools ?? []).map((x) => [x.name, x]))
  const want = {
    twin_attach: ['name', 'screen', 'agent', 'os'],
    twin_screenshot: ['name', 'scale', 'max', 'region', 'space'],
    twin_create: ['name', 'from', 'cpus', 'memoryMib', 'display'],
    twin_permissions: ['name'],
    twin_click: ['name', 'x', 'y', 'button', 'double', 'space'],
    twin_type: ['name', 'text'],
    twin_key: ['name', 'combo'],
    twin_scroll: ['name', 'x', 'y', 'dy', 'dx', 'space'],
    twin_drag: ['name', 'x1', 'y1', 'x2', 'y2', 'space'],
    twin_wait: ['name', 'idle', 'timeout'],
    twin_exec: ['name', 'argv', 'timeout', 'cwd'],
    twin_put: ['name', 'local', 'remote'],
    twin_get: ['name', 'remote', 'local'],
    twin_up: ['name', 'fresh', 'wait', 'timeout'],
    twin_down: ['name'],
  }
  for (const [tool, props] of Object.entries(want)) {
    const have = Object.keys(tools[tool]?.inputSchema?.properties ?? {})
    for (const p of props) assert.ok(have.includes(p), `${tool} takes ${p}; it has ${have}`)
    assert.ok((tools[tool]?.inputSchema?.required ?? []).includes('name'), `${tool} requires name`)
  }
})

test('mcp-tools: twin_attach records a twin and twin_list lists it', T, async (t) => {
  const { mcp, home } = await server(t)
  const port = await closedPort()
  await mcp.callOk('twin_attach', { name: 'from-mcp', screen: `vnc://127.0.0.1:${port}`, os: 'linux' })
  const list = json(ok(await twin(['list', '--json'], { home })))
  assert.deepEqual(list.map((x) => [x.name, x.os]), [['from-mcp', 'linux']])
  const listed = await mcp.callOk('twin_list', {})
  assert.ok(texts(listed).includes('from-mcp'), texts(listed))
})

test('mcp-tools: twin_show describes a twin and twin_rm removes it', T, async (t) => {
  const { mcp, home } = await server(t)
  const port = await closedPort()
  await mcp.callOk('twin_attach', { name: 'kept', screen: `vnc://127.0.0.1:${port}` })
  const shown = texts(await mcp.callOk('twin_show', { name: 'kept' }))
  assert.ok(shown.includes('kept') && shown.includes('attach'), shown)
  await mcp.callOk('twin_rm', { name: 'kept' })
  assert.deepEqual(json(ok(await twin(['list', '--json'], { home }))), [])
})

test('mcp-tools: twin_screenshot answers a PNG image item and a text with the size and the scale', T, async (t) => {
  const pattern = gradient(4)
  const { mcp } = await withScreen(t, { pattern })
  const res = await mcp.callOk('twin_screenshot', { name: 'demo', max: 400 })
  const [image] = images(res)
  assert.ok(image, `an image item: ${JSON.stringify(res).slice(0, 300)}`)
  assert.equal(image.mimeType, 'image/png')
  const img = decodePng(Buffer.from(image.data, 'base64'))
  assert.deepEqual([img.width, img.height], [400, 300])
  const text = texts(res)
  assert.ok(text.includes('400') && text.includes('300'), `the text gives the size: ${text}`)
  assert.ok(text.includes('0.5') || text.includes('50%'), `the text gives the scale: ${text}`)
  const full = await mcp.callOk('twin_screenshot', { name: 'demo' })
  assertPixels(decodePng(Buffer.from(images(full)[0].data, 'base64')), pattern)
})

test('mcp-tools: twin_click maps the last screenshot\'s pixels to the screen', T, async (t) => {
  const { mcp, rfb } = await withScreen(t)
  await mcp.callOk('twin_screenshot', { name: 'demo', scale: 0.5 })
  await mcp.callOk('twin_click', { name: 'demo', x: 150, y: 100 })
  await settle()
  const { presses, releases } = pointerPresses(rfb.messages('pointer'), 1)
  assert.deepEqual(presses, [{ x: 300, y: 200 }])
  assert.deepEqual(releases, [{ x: 300, y: 200 }])
})

test('mcp-tools: twin_click with space "screen" takes screen pixels', T, async (t) => {
  const { mcp, rfb } = await withScreen(t)
  await mcp.callOk('twin_screenshot', { name: 'demo', scale: 0.5 })
  await mcp.callOk('twin_click', { name: 'demo', x: 150, y: 100, space: 'screen', button: 'right' })
  await settle()
  assert.deepEqual(pointerPresses(rfb.messages('pointer'), 4).presses, [{ x: 150, y: 100 }])
})

test('mcp-tools: twin_scroll and twin_drag map the last screenshot\'s pixels', T, async (t) => {
  const { mcp, rfb } = await withScreen(t)
  await mcp.callOk('twin_screenshot', { name: 'demo', scale: 0.25 })
  await mcp.callOk('twin_scroll', { name: 'demo', x: 50, y: 40, dy: 2 })
  await settle()
  const wheel = pointerPresses(rfb.messages('pointer'), 16).presses
  assert.deepEqual(wheel, [{ x: 200, y: 160 }, { x: 200, y: 160 }])
  const before = rfb.messages('pointer').length
  await mcp.callOk('twin_drag', { name: 'demo', x1: 10, y1: 20, x2: 100, y2: 120 })
  await settle()
  const drag = pointerPresses(rfb.messages('pointer').slice(before), 1)
  assert.deepEqual(drag.presses, [{ x: 40, y: 80 }])
  assert.deepEqual(drag.releases, [{ x: 400, y: 480 }])
})

test('mcp-tools: twin_type and twin_key send their keys', T, async (t) => {
  const { mcp, rfb } = await withScreen(t)
  await mcp.callOk('twin_type', { name: 'demo', text: 'Hi there!\n' })
  await settle()
  assertTyped(rfb.messages('key'), 'Hi there!\n')
  const before = rfb.messages('key').length
  await mcp.callOk('twin_key', { name: 'demo', combo: 'cmd+shift+4' })
  await settle()
  assertChord(rfb.messages('key').slice(before), [0x34, 0x24], ['cmd', 'shift'])
})

test('mcp-tools: twin_wait returns on a still screen', T, async (t) => {
  const { mcp } = await withScreen(t)
  const started = performance.now()
  await mcp.callOk('twin_wait', { name: 'demo', idle: 300 })
  assert.ok(performance.now() - started >= 290)
})

test('mcp-tools: twin_exec, twin_put and twin_get go through the agent', T, async (t) => {
  const { s, mcp } = await server(t, async (s, home) => {
    const g = await startGuest(s, s.tmp())
    const port = await closedPort()
    await attach(home, 'box', `vnc://127.0.0.1:${port}`, { agent: g.url })
  })
  const res = await mcp.callOk('twin_exec', { name: 'box', argv: ['/bin/echo', 'from-the-agent'] })
  assert.ok(texts(res).includes('from-the-agent'), texts(res))
  const dir = s.tmp()
  const data = Buffer.from(Array.from({ length: 4096 }, (_, i) => (i * 7) & 255))
  writeFileSync(join(dir, 'a.bin'), data)
  await mcp.callOk('twin_put', { name: 'box', local: join(dir, 'a.bin'), remote: join(dir, 'b.bin') })
  assert.ok(readFileSync(join(dir, 'b.bin')).equals(data))
  await mcp.callOk('twin_get', { name: 'box', remote: join(dir, 'b.bin'), local: join(dir, 'c.bin') })
  assert.ok(readFileSync(join(dir, 'c.bin')).equals(data))
})

test('mcp-tools: twin_style with apply false plans for the twin\'s own OS, unless os names another', T, async (t) => {
  const { mcp } = await server(t, async (s, home) => {
    await attach(home, 'box', `vnc://127.0.0.1:${await closedPort()}`, { os: 'linux' })
  })
  const plan = async (args) => JSON.parse(texts(await mcp.callOk('twin_style', { name: 'box', apply: false, profile: { appearance: 'dark' }, ...args })))
  assert.equal((await plan({})).os, 'linux')
  assert.equal((await plan({ os: 'macos' })).os, 'macos')
  const accent = await mcp.call('twin_style', { name: 'box', apply: false, profile: { accent: 'blue' } })
  assert.equal(accent.isError, true)
  assert.match(texts(accent), /unsupported/)
  const ghost = await mcp.call('twin_style', { name: 'ghost', apply: false, profile: {} })
  assert.match(texts(ghost), /not_found/)
})

test('mcp-tools: a failing tool answers isError with its code, and the connection lives on', T, async (t) => {
  const { mcp } = await server(t)
  const res = await mcp.call('twin_screenshot', { name: 'ghost' })
  assert.equal(res.isError, true)
  assert.ok(texts(res).includes('not_found'), `the text names the code: ${texts(res)}`)
  const again = await mcp.call('twin_exec', { name: 'ghost', argv: ['/bin/echo'] })
  assert.equal(again.isError, true)
  const r = await mcp.request('ping')
  assert.deepEqual(r.result, {})
  assert.equal(mcp.child.exitCode, null, 'still running')
})

test('mcp-tools: twin_exec gives the output once, and the middle of a long one is left out', T, async (t) => {
  const { mcp } = await server(t, async (s, home) => {
    const g = await startGuest(s, s.tmp())
    await attach(home, 'box', `vnc://127.0.0.1:${await closedPort()}`, { agent: g.url })
  })
  const res = await mcp.callOk('twin_exec', { name: 'box', argv: ['/bin/sh', '-c', 'echo start-of-it; head -c 200000 /dev/zero | tr "\\0" x; echo; echo end-of-it'] })
  const out = texts(res)
  assert.equal(out.match(/start-of-it/g).length, 1, 'the output once')
  assert.match(out, /end-of-it/)
  assert.ok(out.length < 40000, `${out.length} characters`)
  assert.match(out, /\[\.\.\. \d+ bytes left out \.\.\.\]/)
  assert.match(out, /into a file/, 'how to get the rest')
  const short = texts(await mcp.callOk('twin_exec', { name: 'box', argv: ['/bin/sh', '-c', 'printf done; printf oops >&2'] }))
  assert.match(short, /--- stdout\ndone\n--- stderr\noops$/, 'whole, each stream under its own heading')
})
