// A stand-in Android SDK for the exam of the `emulator` engine (T60), so it runs without an
// emulator: `emulator` serves the control service's two streams over HTTP/2 (frames of a 40x30
// screen whose colour changes with each input event; input events written to a log) behind the
// token it writes where the real one does, and says its boot is complete; `adb` starts the host's
// own `twin guest serve` where the real one would start the agent in the guest, forwards to it,
// and kills the emulator or marks its state saved. With FAKE_FRAMES_END the first frame call ends
// after one picture; with FAKE_NO_TOKEN no token is written; with FAKE_HOLD_BOOT the boot is complete
// only once the case has written `boot` into the state folder; with FAKE_SAVE_FAILS a state is saved by half
// and the console says so, as the real one does, without an exit code. What each was asked goes to
// `events.jsonl`. The screen is FAKE_SCREEN (`<w>x<h>`) when that is set. With FAKE_PUSH_FAILS the device takes no file, as a full one.
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { twin, twinEnv } from './proc.mjs'

const EMULATOR = String.raw`#!/usr/bin/env node
const http2 = require('node:http2'), fs = require('node:fs'), path = require('node:path')
const state = process.env.FAKE_ANDROID_STATE
const log = (o) => fs.appendFileSync(path.join(state, 'events.jsonl'), JSON.stringify(o) + '\n')
const arg = (k) => { const i = process.argv.indexOf(k); return i < 0 ? undefined : process.argv[i + 1] }
log({ emulator: process.argv.slice(2), avdHome: process.env.ANDROID_AVD_HOME, adbKey: fs.existsSync(path.join(state, 'adbkey')) })
fs.writeFileSync(path.join(state, 'emulator.json'), JSON.stringify({ pid: process.pid, avdHome: process.env.ANDROID_AVD_HOME }))
const token = 'tok-' + process.pid
const running = path.join(process.env.HOME, 'Library/Caches/TemporaryItems/avd/running')
fs.mkdirSync(running, { recursive: true })
const ini = path.join(running, 'pid_' + process.pid + '.ini')
if (!process.env.FAKE_NO_TOKEN) fs.writeFileSync(ini, 'grpc.port=' + arg('-grpc') + '\ngrpc.token=' + token + '\n')
const [W, H] = (process.env.FAKE_SCREEN || '40x30').split('x').map(Number)
let red = 10
const viewers = new Set()
let calls = 0
const varint = (n) => { const o = []; let v = BigInt(n); while (v >= 128n) { o.push(Number(v & 127n) | 128); v >>= 7n } o.push(Number(v)); return Buffer.from(o) }
const uint = (f, n) => n ? Buffer.concat([varint(f << 3), varint(n)]) : Buffer.alloc(0)
const bytes = (f, b) => Buffer.concat([varint((f << 3) | 2), varint(b.length), b])
const frame = (m) => { const h = Buffer.alloc(5); h.writeUInt32BE(m.length, 1); return Buffer.concat([h, m]) }
function image() {
  const rgb = Buffer.alloc(W * H * 3)
  for (let i = 0; i < W * H; i++) rgb.set([red, 90, 120], i * 3)
  return frame(Buffer.concat([bytes(1, Buffer.concat([uint(1, 2), uint(3, W), uint(4, H)])), bytes(4, rgb)]))
}
// What a call asked for as shared memory (T68): its file is written, and the message has no pixels.
function shared(file) {
  const px = Buffer.alloc(W * H * 4)
  for (let i = 0; i < W * H; i++) px.set([red, 90, 120, 255], i * 4)
  fs.writeFileSync(file, px, { flag: 'r+' })
  return frame(Buffer.concat([bytes(1, Buffer.concat([uint(1, 1), uint(3, W), uint(4, H)])), uint(6, Date.now() * 1000)]))
}
const show = (v) => v.write(v.sharedFile ? shared(v.sharedFile) : image())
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
  for (const v of viewers) show(v)
}
const server = http2.createServer()
server.on('stream', (st, headers) => {
  if (headers.authorization !== 'Bearer ' + token) {
    st.respond({ ':status': 200, 'content-type': 'application/grpc', 'grpc-status': '16' }, { endStream: true })
    log({ refused: headers[':path'] })
    return
  }
  st.respond({ ':status': 200, 'content-type': 'application/grpc' }, { waitForTrailers: !/stream/.test(headers[':path']) })
  if (headers[':path'].endsWith('/streamScreenshot')) {
    st.on('close', () => { viewers.delete(st); if (st.sharedFile) log({ shared: 'over' }) })
    st.on('error', () => {})
    let asked = Buffer.alloc(0)
    st.on('data', (d) => { asked = Buffer.concat([asked, d]) })
    st.on('end', () => {
      const transport = get(fields(asked.subarray(5)), 6)
      if (transport) {
        st.sharedFile = get(fields(transport), 2).toString().replace('file://', '')
        log({ shared: st.sharedFile, mode: fs.statSync(st.sharedFile).mode & 0o777 })
      }
      viewers.add(st)
      show(st)
      if (++calls === 1 && process.env.FAKE_FRAMES_END) st.end()
    })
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
  } else {
    let asked = Buffer.alloc(0)
    st.on('data', (d) => { asked = Buffer.concat([asked, d]) })
    st.on('error', () => {})
    st.on('end', () => {
      const m = fields(asked.subarray(5))
      log({ asked: headers[':path'].split('/').pop(), text: headers[':path'].endsWith('/setClipboard') ? get(m, 1).toString() : undefined })
      st.on('wantTrailers', () => st.sendTrailers({ 'grpc-status': '0' }))
      st.end(frame(Buffer.alloc(0)))
    })
  }
})
// A device's programs end with it, so the agent the fake adb started does too.
const endAgent = () => { try { process.kill(JSON.parse(fs.readFileSync(path.join(state, 'agent.json'), 'utf8')).pid) } catch {} }
const stop = () => { endAgent(); try { fs.rmSync(ini) } catch {} process.exit(0) }
process.on('SIGTERM', stop)
const booted = () => {
  if (process.env.FAKE_HOLD_BOOT && !fs.existsSync(path.join(state, 'boot'))) return setTimeout(booted, 20)
  console.log('INFO         | Boot completed in 5 ms')
}
server.listen(Number(arg('-grpc')), '127.0.0.1', booted)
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
    case 'start-server': fs.writeFileSync(path.join(state, 'adbkey'), ''); return
    case 'wait-for-device': return
    case 'push': if (process.env.FAKE_PUSH_FAILS) throw new Error('No space left on device'); return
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
      const saved = path.join(emu.avdHome, 'device.avd', 'snapshots', args[4] || '')
      if (args[2] === 'snapshot' && args[3] === 'save') {
        fs.mkdirSync(saved, { recursive: true })
        if (process.env.FAKE_SAVE_FAILS) console.log('KO: no space left')
      }
      if (args[2] === 'snapshot' && args[3] === 'delete') fs.rmSync(saved, { recursive: true, force: true })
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

// The SDK for one case, whose twin is named `droid`: the twin, its emulator and its agent, each in
// a process group of its own, end with the case.
export function startAndroid(s, twinBin, extra = {}) {
  const home = s.shortTmp()
  const fake = fakeAndroid(s.tmp('android-'), twinBin)
  const env = twinEnv(home, { ...fake.env, ...extra })
  s.defer(async () => {
    await twin(['rm', 'droid', '--json'], { env })
    for (const left of ['emulator.json', 'agent.json']) {
      try {
        process.kill(JSON.parse(readFileSync(join(fake.state, left), 'utf8')).pid, 'SIGKILL')
      } catch {
        // it was not started, or has ended
      }
    }
  })
  return { home, fake, env }
}
