// A stand-in Android SDK for the exam of the `emulator` engine (T60), so it runs without an
// emulator: `emulator` serves the control service's two streams over HTTP/2 (frames of a 40x30
// screen whose colour changes with each input event; input events written to a log) behind the
// token it writes where the real one does, and says its boot is complete; `adb` starts the host's
// own `twin guest serve` where the real one would start the agent in the guest, forwards to it,
// and kills the emulator or marks its state saved. What each was asked goes to `events.jsonl`.
import { chmodSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const EMULATOR = String.raw`#!/usr/bin/env node
const http2 = require('node:http2'), fs = require('node:fs'), path = require('node:path')
const state = process.env.FAKE_ANDROID_STATE
const log = (o) => fs.appendFileSync(path.join(state, 'events.jsonl'), JSON.stringify(o) + '\n')
const arg = (k) => { const i = process.argv.indexOf(k); return i < 0 ? undefined : process.argv[i + 1] }
log({ emulator: process.argv.slice(2), avdHome: process.env.ANDROID_AVD_HOME })
fs.writeFileSync(path.join(state, 'emulator.json'), JSON.stringify({ pid: process.pid, avdHome: process.env.ANDROID_AVD_HOME }))
const token = 'tok-' + process.pid
const running = path.join(process.env.HOME, 'Library/Caches/TemporaryItems/avd/running')
fs.mkdirSync(running, { recursive: true })
const ini = path.join(running, 'pid_' + process.pid + '.ini')
fs.writeFileSync(ini, 'grpc.port=' + arg('-grpc') + '\ngrpc.token=' + token + '\n')
const W = 40, H = 30
let red = 10
const viewers = new Set()
const varint = (n) => { const o = []; let v = BigInt(n); while (v >= 128n) { o.push(Number(v & 127n) | 128); v >>= 7n } o.push(Number(v)); return Buffer.from(o) }
const uint = (f, n) => n ? Buffer.concat([varint(f << 3), varint(n)]) : Buffer.alloc(0)
const bytes = (f, b) => Buffer.concat([varint((f << 3) | 2), varint(b.length), b])
const frame = (m) => { const h = Buffer.alloc(5); h.writeUInt32BE(m.length, 1); return Buffer.concat([h, m]) }
function image() {
  const rgb = Buffer.alloc(W * H * 3)
  for (let i = 0; i < W * H; i++) rgb.set([red, 90, 120], i * 3)
  return frame(Buffer.concat([bytes(1, Buffer.concat([uint(1, 2), uint(3, W), uint(4, H)])), bytes(4, rgb)]))
}
function fields(b) {
  const out = []
  let at = 0
  const read = () => { let v = 0n, s = 0n; for (;;) { const c = b[at++]; v |= BigInt(c & 127) << s; s += 7n; if (c < 128) return v } }
  while (at < b.length) {
    const key = Number(read()), f = key >> 3, t = key & 7
    if (t === 0) out.push([f, BigInt.asIntN(64, read())])
    else if (t === 2) { const n = Number(read()); out.push([f, b.subarray(at, at + n)]); at += n }
    else throw new Error('wire type ' + t)
  }
  return out
}
const get = (fs_, f) => (fs_.find(([k]) => k === f) || [])[1]
function onEvent(m) {
  for (const [kind, body] of fields(m)) {
    const f = fields(body)
    if (kind === 1) {
      const key = get(f, 4), text = get(f, 5)
      log({ key: key && key.toString(), text: text && text.toString(), up: get(f, 2) === 1n })
    } else if (kind === 2) {
      const t = fields(get(f, 1))
      log({ touch: { x: Number(get(t, 1) || 0n), y: Number(get(t, 2) || 0n), down: (get(t, 4) || 0n) > 0n } })
    } else if (kind === 6) {
      log({ wheel: { dx: Number(get(f, 1) || 0n), dy: Number(get(f, 2) || 0n) } })
    }
  }
  red = (red + 40) % 256
  for (const v of viewers) v.write(image())
}
const server = http2.createServer()
server.on('stream', (st, headers) => {
  if (headers.authorization !== 'Bearer ' + token) {
    st.respond({ ':status': 200, 'content-type': 'application/grpc', 'grpc-status': '16' }, { endStream: true })
    log({ refused: headers[':path'] })
    return
  }
  st.respond({ ':status': 200, 'content-type': 'application/grpc' })
  if (headers[':path'].endsWith('/streamScreenshot')) {
    viewers.add(st)
    st.on('close', () => viewers.delete(st))
    st.on('error', () => {})
    st.resume()
    st.write(image())
  } else if (headers[':path'].endsWith('/streamInputEvent')) {
    let buf = Buffer.alloc(0)
    st.on('data', (d) => {
      buf = Buffer.concat([buf, d])
      while (buf.length >= 5 && buf.length >= 5 + buf.readUInt32BE(1)) {
        const n = buf.readUInt32BE(1)
        onEvent(buf.subarray(5, 5 + n))
        buf = buf.subarray(5 + n)
      }
    })
    st.on('error', () => {})
    st.on('end', () => st.end())
  }
})
// A device's programs end with it, so the agent the fake adb started does too.
const endAgent = () => { try { process.kill(JSON.parse(fs.readFileSync(path.join(state, 'agent.json'), 'utf8')).pid) } catch {} }
const stop = () => { endAgent(); try { fs.rmSync(ini) } catch {} process.exit(0) }
process.on('SIGTERM', stop)
server.listen(Number(arg('-grpc')), '127.0.0.1', () => console.log('INFO         | Boot completed in 5 ms'))
`

const ADB = String.raw`#!/usr/bin/env node
const fs = require('node:fs'), path = require('node:path'), net = require('node:net'), { spawn } = require('node:child_process')
const state = process.env.FAKE_ANDROID_STATE
const log = (o) => fs.appendFileSync(path.join(state, 'events.jsonl'), JSON.stringify(o) + '\n')
let args = process.argv.slice(2)
if (args[0] === '-s') args = args.slice(2)
log({ adb: args })
const read = (f) => JSON.parse(fs.readFileSync(path.join(state, f), 'utf8'))
async function main() {
  switch (args[0]) {
    case 'wait-for-device': case 'push': return
    case 'shell': {
      if (!args[1].includes('guest serve')) return
      const port = await new Promise((r) => { const s = net.createServer().listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)) }) })
      const child = spawn(process.env.FAKE_TWIN, ['guest', 'serve', '--listen', 'tcp://127.0.0.1:' + port], { detached: true, stdio: 'ignore' })
      child.unref()
      fs.writeFileSync(path.join(state, 'agent.json'), JSON.stringify({ port, pid: child.pid }))
      for (let i = 0; i < 200; i++) {
        const up = await new Promise((r) => { const c = net.connect(port, '127.0.0.1', () => { c.end(); r(true) }); c.on('error', () => r(false)) })
        if (up) return
        await new Promise((r) => setTimeout(r, 25))
      }
      throw new Error('the agent did not start')
    }
    case 'forward': console.log(String(read('agent.json').port)); return
    case 'emu': {
      const emu = read('emulator.json')
      if (args[1] === 'avd' && args[2] === 'snapshot') fs.mkdirSync(path.join(emu.avdHome, 'device.avd', 'snapshots', args[4]), { recursive: true })
      if (args[1] === 'kill') process.kill(emu.pid, 'SIGTERM')
      return
    }
    default: throw new Error('fake adb: ' + args.join(' '))
  }
}
main().catch((e) => { console.error(e.message); process.exit(1) })
`

// Writes the SDK, a device `phone` and a state folder under `root`; the environment that points
// twin at them (`FAKE_TWIN` is the binary the fake adb starts as the agent).
export function fakeAndroid(root, twinBin) {
  const sdk = join(root, 'sdk')
  const avd = join(root, 'avd')
  const state = join(root, 'state')
  for (const d of [join(sdk, 'emulator'), join(sdk, 'platform-tools'), join(avd, 'phone.avd'), state]) {
    mkdirSync(d, { recursive: true })
  }
  writeFileSync(join(sdk, 'emulator', 'emulator'), EMULATOR)
  writeFileSync(join(sdk, 'platform-tools', 'adb'), ADB)
  chmodSync(join(sdk, 'emulator', 'emulator'), 0o755)
  chmodSync(join(sdk, 'platform-tools', 'adb'), 0o755)
  writeFileSync(join(avd, 'phone.avd', 'config.ini'), 'hw.lcd.width=40\n')
  writeFileSync(join(avd, 'phone.avd', 'multiinstance.lock'), '')
  writeFileSync(join(avd, 'phone.ini'), `path=${join(avd, 'phone.avd')}\ntarget=android-37.0\n`)
  return {
    sdk,
    avd,
    state,
    env: {
      ANDROID_HOME: sdk,
      ANDROID_AVD_HOME: avd,
      FAKE_ANDROID_STATE: state,
      FAKE_TWIN: twinBin,
      TWIN_GUEST_LINUX: twinBin,
    },
  }
}
