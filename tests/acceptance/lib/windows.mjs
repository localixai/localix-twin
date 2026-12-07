// Fakes for Windows on the `qemu` engine (docs/CONTRACT.md T58-T64): the programs `twin` finds on
// PATH (a fake `qemu-system-aarch64` that serves QMP on the socket it is given and logs every
// argument and command, stub `qemu-img` and `wimlib-imagex`, the firmware beside them), a
// Microsoft-style media catalog served from this Mac's loopback, and a Windows image on disk.
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { createServer } from 'node:http'
import { join } from 'node:path'

// The fake QEMU: logs {argv}, then {qmp} per command, as JSON lines into $FAKE_QEMU_LOG. With
// $FAKE_GUEST_AGENT it also runs a guest: that \`twin\` serves the agent on the port QEMU would
// forward to the guest's 7000, keeps its token in $FAKE_GUEST_TOKEN (the guest's disk), and
// announces itself to a bridge that hands the connection to the \`ready\` chardev, as guestfwd does.
const FAKE_QEMU = `
const net = require('node:net'), fs = require('node:fs')
const log = (v) => fs.appendFileSync(process.env.FAKE_QEMU_LOG, JSON.stringify(v) + '\\n')
const argv = process.argv.slice(2)
log({ argv })
const qmp = argv[argv.indexOf('-qmp') + 1] || ''
const path = qmp.replace(/^unix:/, '').split(',')[0]
let guest = null
const end = () => { log({ exit: true }); if (guest) guest.kill('SIGKILL'); process.exit(0) }
if (process.env.FAKE_GUEST_AGENT) {
  const port = /hostfwd=tcp:127\\.0\\.0\\.1:(\\d+)-/.exec(argv[argv.indexOf('-netdev') + 1])[1]
  const ready = /path=(.*)$/.exec(argv[argv.indexOf('-chardev') + 1])[1].replace(/,,/g, ',')
  const bridge = net.createServer((g) => {
    const h = net.connect(ready)
    g.pipe(h); h.pipe(g)
    h.on('error', () => g.destroy()); g.on('error', () => h.destroy())
  })
  bridge.listen(0, '127.0.0.1', () => {
    const to = 'tcp://127.0.0.1:' + bridge.address().port
    guest = require('node:child_process').spawn(process.env.FAKE_GUEST_AGENT,
      ['guest', 'serve', '--listen', 'tcp://127.0.0.1:' + port, '--token-file', process.env.FAKE_GUEST_TOKEN, '--announce', to],
      { stdio: 'ignore' })
  })
}
try { fs.unlinkSync(path) } catch {}
const server = net.createServer((c) => {
  const send = (v) => c.write(JSON.stringify(v) + '\\r\\n')
  const event = (name) => send({ event: name, data: {}, timestamp: { seconds: 0, microseconds: 0 } })
  send({ QMP: { version: { qemu: { major: 11, minor: 1, micro: 4 }, package: '' }, capabilities: [] } })
  let held = ''
  c.on('data', (b) => {
    held += b
    for (let i = held.indexOf('\\n'); i >= 0; i = held.indexOf('\\n')) {
      const line = held.slice(0, i); held = held.slice(i + 1)
      if (!line.trim()) continue
      const m = JSON.parse(line)
      log({ qmp: { execute: m.execute, arguments: m.arguments } })
      const ok = (value = {}) => send({ return: value, id: m.id })
      switch (m.execute) {
        case 'qmp_capabilities': case 'change-vnc-password': case 'cont': ok(); break
        case 'human-monitor-command': ok(''); break
        case 'query-status': ok({ status: 'running', running: true }); break
        case 'stop': ok(); event('STOP'); break
        case 'system_powerdown': ok(); event('POWERDOWN'); setTimeout(() => { event('SHUTDOWN'); setTimeout(end, 50) }, 100); break
        case 'quit': ok(); event('SHUTDOWN'); setTimeout(end, 50); break
        default: send({ error: { class: 'CommandNotFound', desc: 'no ' + m.execute }, id: m.id })
      }
    }
  })
  c.on('error', () => {})
})
server.listen(path)
process.on('SIGTERM', end)
setInterval(() => { if (process.ppid === 1) end() }, 200)
`

// A folder of programs for PATH: the fakes, or none of them with `missing`.
export function fakeTools(s, { missing = false } = {}) {
  const root = s.tmp('qemu-')
  const bin = join(root, 'bin')
  mkdirSync(bin)
  const log = join(root, 'qemu.log')
  if (!missing) {
    const put = (name, text) => {
      writeFileSync(join(bin, name), text)
      chmodSync(join(bin, name), 0o755)
    }
    put('qemu-system-aarch64', `#!${process.execPath}\n${FAKE_QEMU}`)
    put('qemu-img', '#!/bin/sh\nexit 0\n')
    put('wimlib-imagex', '#!/bin/sh\nexit 0\n')
    mkdirSync(join(root, 'share', 'qemu'), { recursive: true })
    writeFileSync(join(root, 'share', 'qemu', 'edk2-aarch64-code.fd'), Buffer.alloc(4096))
    writeFileSync(join(root, 'share', 'qemu', 'edk2-arm-vars.fd'), Buffer.alloc(4096))
  }
  return { path: `${bin}:/usr/bin:/bin`, log }
}

// What the fake QEMU logged, one value a line, oldest first.
export function qemuLog(file) {
  if (!existsSync(file)) return []
  return readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l))
}

// The arguments of each start of the fake QEMU.
export const starts = (file) => qemuLog(file).filter((v) => v.argv).map((v) => v.argv)
// The QMP commands it was sent, by name.
export const commands = (file) => qemuLog(file).filter((v) => v.qmp).map((v) => v.qmp)

// products.xml as Microsoft's catalog lays it out, of `files` {arch, edition, lang, sha1, url, size}.
export function catalogXml(files) {
  const file = (f) => `<File id="x"><FileName>x.esd</FileName><LanguageCode>${f.lang}</LanguageCode><Edition>${f.edition ?? 'Professional'}</Edition><Architecture>${f.arch ?? 'ARM64'}</Architecture><Size>${f.size ?? 4538168553}</Size><Sha1>${f.sha1 ?? '0'.repeat(40)}</Sha1><FilePath>${f.url ?? 'http://127.0.0.1:9/x.esd'}</FilePath></File>`
  return `<?xml version="1.0" encoding="UTF-8"?><MCT><Catalogs><Catalog version="1.7"><PublishedMedia><Files>${files.map(file).join('')}</Files></PublishedMedia></Catalog></Catalogs></MCT>`
}

// Serves `/products.xml` and `/w.esd` (with ranges) on 127.0.0.1; `requests` lists every path asked.
export function serveCatalog(s, { files = () => [], esd = Buffer.alloc(0) } = {}) {
  const requests = []
  const server = createServer((req, res) => {
    requests.push(req.url)
    if (req.url === '/products.xml') {
      res.end(catalogXml(files(base())))
      return
    }
    if (req.url === '/w.esd') {
      const m = /bytes=(\d+)-(\d*)/.exec(req.headers.range ?? '')
      const from = m ? Number(m[1]) : 0
      const to = m && m[2] ? Number(m[2]) : esd.length - 1
      res.writeHead(m ? 206 : 200, { 'accept-ranges': 'bytes', 'content-length': to - from + 1, ...(m ? { 'content-range': `bytes ${from}-${to}/${esd.length}` } : {}) })
      res.end(esd.subarray(from, to + 1))
      return
    }
    res.writeHead(404).end()
  })
  let port = 0
  const base = () => `http://127.0.0.1:${port}`
  return new Promise((done) => {
    server.listen(0, '127.0.0.1', () => {
      port = server.address().port
      s.defer(() => new Promise((r) => server.close(r)))
      done({ url: `${base()}/products.xml`, esdUrl: `${base()}/w.esd`, requests })
    })
  })
}

export const sha1 = (b) => createHash('sha1').update(b).digest('hex')

// A Windows image as `image install --os windows` leaves one, with empty disks: enough to clone
// and start a fake QEMU on, never a real one.
export function fakeWindowsImage(home, name) {
  const dir = join(home, 'images', name)
  mkdirSync(dir, { recursive: true })
  writeFileSync(join(dir, 'vm.json'), JSON.stringify({ version: 1, os: 'windows', cpus: 4, memoryMib: 6144, display: { width: 2560, height: 1600, ppi: 192 }, mac: '02:00:00:00:00:01' }))
  for (const f of ['disk.qcow2', 'vars.fd']) writeFileSync(join(dir, f), '')
  writeFileSync(join(dir, 'agent.token'), 'ab'.repeat(32), { mode: 0o600 })
  return dir
}
