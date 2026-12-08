// A fake RFB 3.8 server (a VNC screen) for the screen client's cases (T9-T16, T33, T34).
// It serves a known framebuffer, offers VNC authentication (DES with bit-reversed key bytes) or
// None, records every client message, sends incremental updates when the picture changes, can
// change the desktop size, and can close a connection whose SetEncodings lacks the cursor
// pseudo-encoding (-239), as the Virtualization framework's own server stops the VM then.
import { createCipheriv, randomBytes } from 'node:crypto'
import { createServer } from 'node:net'

export const ENC_RAW = 0
export const ENC_CURSOR = -239
export const ENC_DESKTOP_SIZE = -223
export const ENC_EXT_DESKTOP_SIZE = -308

// Patterns: (x, y) -> [r, g, b].
export function gradient(seed = 0) {
  return (x, y) => [(x * 3 + y + seed) & 255, (y * 5 + x * 2 + seed * 7) & 255, (x ^ y ^ seed) & 255]
}

export const PALETTE = [
  [230, 30, 30], [30, 200, 40], [40, 60, 230], [240, 220, 20],
  [200, 40, 200], [20, 210, 210], [250, 140, 0], [120, 120, 120],
  [255, 255, 255], [10, 10, 10], [150, 75, 20], [100, 200, 150],
  [60, 0, 120], [255, 160, 200], [0, 100, 60], [180, 180, 40],
]

// Solid blocks: an n x m grid over a w x h screen.
export function blocks(w, h, n = 4, m = n, palette = PALETTE) {
  const fn = (x, y) => palette[(Math.min(n - 1, Math.floor((x * n) / w)) + Math.min(m - 1, Math.floor((y * m) / h)) * n) % palette.length]
  // Distance from (x, y) in screen pixels to the nearest block edge.
  fn.edgeDistance = (x, y) => {
    const bw = w / n
    const bh = h / m
    const dx = Math.min(x % bw, bw - (x % bw))
    const dy = Math.min(y % bh, bh - (y % bh))
    return Math.min(dx, dy)
  }
  return fn
}

function reverseBits(b) {
  let r = 0
  for (let i = 0; i < 8; i++) if (b & (1 << i)) r |= 1 << (7 - i)
  return r
}

// The VNC authentication response: DES-ECB of the challenge, keyed by the password's first eight
// bytes, each bit-reversed. Single DES is des-ede3 with the key three times.
export function vncResponse(password, challenge) {
  const key = Buffer.alloc(8)
  Buffer.from(password, 'latin1').copy(key, 0, 0, 8)
  for (let i = 0; i < 8; i++) key[i] = reverseBits(key[i])
  const cipher = createCipheriv('des-ede3-ecb', Buffer.concat([key, key, key]), null)
  cipher.setAutoPadding(false)
  return Buffer.concat([cipher.update(challenge), cipher.final()])
}

const DEFAULT_FORMAT = {
  bpp: 32, depth: 24, bigEndian: 0, trueColour: 1,
  redMax: 255, greenMax: 255, blueMax: 255, redShift: 16, greenShift: 8, blueShift: 0,
}

function formatBytes(pf) {
  const b = Buffer.alloc(16)
  b.writeUInt8(pf.bpp, 0)
  b.writeUInt8(pf.depth, 1)
  b.writeUInt8(pf.bigEndian, 2)
  b.writeUInt8(pf.trueColour, 3)
  b.writeUInt16BE(pf.redMax, 4)
  b.writeUInt16BE(pf.greenMax, 6)
  b.writeUInt16BE(pf.blueMax, 8)
  b.writeUInt8(pf.redShift, 10)
  b.writeUInt8(pf.greenShift, 11)
  b.writeUInt8(pf.blueShift, 12)
  return b
}

function readFormat(b) {
  return {
    bpp: b[0], depth: b[1], bigEndian: b[2], trueColour: b[3],
    redMax: b.readUInt16BE(4), greenMax: b.readUInt16BE(6), blueMax: b.readUInt16BE(8),
    redShift: b[10], greenShift: b[11], blueShift: b[12],
  }
}

class Frame {
  constructor(width, height, pattern) {
    this.width = width
    this.height = height
    this.rgb = new Uint8Array(width * height * 3)
    this.paint(0, 0, width, height, pattern)
  }
  paint(x0, y0, w, h, pattern) {
    for (let y = y0; y < y0 + h; y++) {
      for (let x = x0; x < x0 + w; x++) {
        const c = pattern(x, y)
        const o = (y * this.width + x) * 3
        this.rgb[o] = c[0]
        this.rgb[o + 1] = c[1]
        this.rgb[o + 2] = c[2]
      }
    }
  }
  pixel(x, y) {
    const o = (y * this.width + x) * 3
    return [this.rgb[o], this.rgb[o + 1], this.rgb[o + 2]]
  }
  encode(x0, y0, w, h, pf) {
    const bytes = pf.bpp / 8
    const out = Buffer.alloc(w * h * bytes)
    const fast = pf.bpp === 32 && pf.redMax === 255 && pf.greenMax === 255 && pf.blueMax === 255
    let o = 0
    for (let y = y0; y < y0 + h; y++) {
      let s = (y * this.width + x0) * 3
      for (let x = 0; x < w; x++, s += 3) {
        const r = this.rgb[s]
        const g = this.rgb[s + 1]
        const b = this.rgb[s + 2]
        let v
        if (fast) v = ((r << pf.redShift) | (g << pf.greenShift) | (b << pf.blueShift)) >>> 0
        else {
          v = ((Math.round((r * pf.redMax) / 255) << pf.redShift) |
            (Math.round((g * pf.greenMax) / 255) << pf.greenShift) |
            (Math.round((b * pf.blueMax) / 255) << pf.blueShift)) >>> 0
        }
        if (bytes === 4) pf.bigEndian ? out.writeUInt32BE(v, o) : out.writeUInt32LE(v, o)
        else if (bytes === 2) pf.bigEndian ? out.writeUInt16BE(v & 0xffff, o) : out.writeUInt16LE(v & 0xffff, o)
        else out.writeUInt8(v & 0xff, o)
        o += bytes
      }
    }
    return out
  }
}

function rectHeader(x, y, w, h, enc) {
  const b = Buffer.alloc(12)
  b.writeUInt16BE(x, 0)
  b.writeUInt16BE(y, 2)
  b.writeUInt16BE(w, 4)
  b.writeUInt16BE(h, 6)
  b.writeInt32BE(enc, 8)
  return b
}

/**
 * Starts a fake screen on 127.0.0.1.
 * options: width, height, pattern, password (null for security type None), name,
 * requireCursor (close a client whose SetEncodings lacks -239), bands (split full frames into
 * that many rectangles), cursor (send a cursor shape when announced; default true, a number is
 * its size), resizeOnFirstRequest {width, height, pattern}, changes {every, until} (ms after
 * ServerInit: change a small area every `every` ms, for `until` ms or forever), sameSizeEvery (ms:
 * say the unchanged size again, with a whole frame of the same picture, every that often, as
 * QEMU's server does for a guest whose display driver flushes the whole screen).
 */
export async function startRfb(options = {}) {
  const opts = { width: 800, height: 600, password: 'secret', bands: 1, cursor: true, name: 'fake twin', ...options }
  let frame = new Frame(opts.width, opts.height, opts.pattern ?? gradient())
  const conns = []
  const sockets = new Set()
  let changeTimer
  let sameSizeTimer
  let changeCount = 0
  const server = createServer((socket) => {
    sockets.add(socket)
    socket.setNoDelay(true)
    const conn = {
      id: conns.length,
      messages: [],
      pixelFormat: { ...DEFAULT_FORMAT },
      encodings: [],
      closed: false,
      closedByServer: null,
      authOk: null,
      version: null,
      pending: null,
      full: false,
      dirty: [],
      resized: false,
      cursorSent: false,
      resizedOnce: false,
    }
    conns.push(conn)
    let buf = Buffer.alloc(0)
    let stage = 'version'
    let challenge
    const want = (n) => buf.length >= n
    const take = (n) => {
      const b = buf.subarray(0, n)
      buf = buf.subarray(n)
      return b
    }
    const reject = (reason) => {
      conn.closedByServer = reason
      socket.destroy()
    }
    socket.on('error', () => {})
    socket.on('close', () => {
      conn.closed = true
      sockets.delete(socket)
    })
    conn.flush = () => flush(conn, socket)
    socket.write('RFB 003.008\n')
    socket.on('data', (chunk) => {
      buf = Buffer.concat([buf, chunk])
      for (;;) {
        if (stage === 'version') {
          if (!want(12)) return
          conn.version = take(12).toString('latin1')
          if (conn.version !== 'RFB 003.008\n') return reject(`version ${JSON.stringify(conn.version)}`)
          const types = opts.password == null ? [1] : [2]
          socket.write(Buffer.from([types.length, ...types]))
          stage = 'security'
        } else if (stage === 'security') {
          if (!want(1)) return
          const type = take(1)[0]
          conn.securityType = type
          if (type === 2 && opts.password != null) {
            challenge = randomBytes(16)
            socket.write(challenge)
            stage = 'auth'
          } else if (type === 1 && opts.password == null) {
            conn.authOk = true
            socket.write(Buffer.from([0, 0, 0, 0]))
            stage = 'clientinit'
          } else {
            const reason = Buffer.from('security type not offered')
            const b = Buffer.alloc(8)
            b.writeUInt32BE(1, 0)
            b.writeUInt32BE(reason.length, 4)
            socket.write(Buffer.concat([b, reason]))
            return reject('bad security type')
          }
        } else if (stage === 'auth') {
          if (!want(16)) return
          const got = take(16)
          if (got.equals(vncResponse(opts.password, challenge))) {
            conn.authOk = true
            socket.write(Buffer.from([0, 0, 0, 0]))
            stage = 'clientinit'
          } else {
            conn.authOk = false
            const reason = Buffer.from('Authentication failed')
            const b = Buffer.alloc(8)
            b.writeUInt32BE(1, 0)
            b.writeUInt32BE(reason.length, 4)
            socket.end(Buffer.concat([b, reason]))
            conn.closedByServer = 'auth'
            return
          }
        } else if (stage === 'clientinit') {
          if (!want(1)) return
          conn.shared = take(1)[0]
          const name = Buffer.from(opts.name)
          const head = Buffer.alloc(4)
          head.writeUInt16BE(frame.width, 0)
          head.writeUInt16BE(frame.height, 2)
          const len = Buffer.alloc(4)
          len.writeUInt32BE(name.length, 0)
          socket.write(Buffer.concat([head, formatBytes(DEFAULT_FORMAT), len, name]))
          stage = 'messages'
          conn.initAt = performance.now()
          startChanges()
        } else {
          if (!want(1)) return
          const type = buf[0]
          if (type === 0) {
            if (!want(20)) return
            const b = take(20)
            conn.pixelFormat = readFormat(b.subarray(4, 20))
            conn.messages.push({ type: 'setPixelFormat', format: conn.pixelFormat, at: performance.now() })
          } else if (type === 2) {
            if (!want(4)) return
            const n = buf.readUInt16BE(2)
            if (!want(4 + 4 * n)) return
            const b = take(4 + 4 * n)
            const list = []
            for (let i = 0; i < n; i++) list.push(b.readInt32BE(4 + 4 * i))
            conn.encodings = list
            conn.messages.push({ type: 'setEncodings', encodings: list, at: performance.now() })
            if (opts.requireCursor && !list.includes(ENC_CURSOR)) return reject('no cursor pseudo-encoding')
          } else if (type === 3) {
            if (!want(10)) return
            const b = take(10)
            const req = { type: 'request', incremental: b[1] === 1, x: b.readUInt16BE(2), y: b.readUInt16BE(4), w: b.readUInt16BE(6), h: b.readUInt16BE(8), at: performance.now() }
            conn.messages.push(req)
            onRequest(conn, socket, req)
          } else if (type === 4) {
            if (!want(8)) return
            const b = take(8)
            conn.messages.push({ type: 'key', down: b[1] === 1, sym: b.readUInt32BE(4), at: performance.now() })
          } else if (type === 5) {
            if (!want(6)) return
            const b = take(6)
            conn.messages.push({ type: 'pointer', mask: b[1], x: b.readUInt16BE(2), y: b.readUInt16BE(4), at: performance.now() })
          } else if (type === 6) {
            if (!want(8)) return
            const n = buf.readUInt32BE(4)
            if (!want(8 + n)) return
            const b = take(8 + n)
            conn.messages.push({ type: 'cut', text: b.subarray(8).toString('latin1'), at: performance.now() })
          } else if (type === 150) {
            if (!want(10)) return
            take(10)
            conn.messages.push({ type: 'continuousUpdates', at: performance.now() })
          } else {
            conn.messages.push({ type: 'unknown', code: type, at: performance.now() })
            return reject(`unknown client message ${type}`)
          }
        }
      }
    })
  })

  function announcesResize(conn) {
    return conn.encodings.includes(ENC_DESKTOP_SIZE) || conn.encodings.includes(ENC_EXT_DESKTOP_SIZE)
  }

  function onRequest(conn, socket, req) {
    if (!req.incremental) conn.full = true
    conn.pending = req
    if (!req.incremental && opts.resizeOnFirstRequest && !conn.resizedOnce && announcesResize(conn)) {
      conn.resizedOnce = true
      const r = opts.resizeOnFirstRequest
      frame = new Frame(r.width, r.height, r.pattern ?? gradient(1))
      for (const c of conns) if (!c.closed) c.resized = true
    }
    flush(conn, socket)
  }

  function flush(conn, socket) {
    if (!conn.pending || conn.closed) return
    const parts = []
    let count = 0
    const pf = conn.pixelFormat
    if (conn.resized) {
      if (conn.encodings.includes(ENC_DESKTOP_SIZE)) {
        parts.push(rectHeader(0, 0, frame.width, frame.height, ENC_DESKTOP_SIZE))
      } else {
        const data = Buffer.alloc(20)
        data.writeUInt8(1, 0)
        data.writeUInt16BE(frame.width, 4 + 8)
        data.writeUInt16BE(frame.height, 4 + 10)
        parts.push(rectHeader(0, 0, frame.width, frame.height, ENC_EXT_DESKTOP_SIZE), data)
      }
      count++
      conn.full = true
    }
    if (conn.full) {
      const bands = Math.max(1, Math.min(opts.bands, frame.height))
      let y = 0
      for (let i = 0; i < bands; i++) {
        const h = i === bands - 1 ? frame.height - y : Math.floor(frame.height / bands)
        parts.push(rectHeader(0, y, frame.width, h, ENC_RAW), frame.encode(0, y, frame.width, h, pf))
        count++
        y += h
      }
    } else {
      for (const d of conn.dirty) {
        parts.push(rectHeader(d.x, d.y, d.w, d.h, ENC_RAW), frame.encode(d.x, d.y, d.w, d.h, pf))
        count++
      }
    }
    if (opts.cursor && !conn.cursorSent && conn.encodings.includes(ENC_CURSOR)) {
      const size = typeof opts.cursor === 'number' ? opts.cursor : 8
      const pixels = Buffer.alloc(size * size * (pf.bpp / 8), 0x7f)
      const mask = Buffer.alloc(Math.ceil(size / 8) * size, 0xff)
      parts.push(rectHeader(1, 1, size, size, ENC_CURSOR), pixels, mask)
      count++
      conn.cursorSent = true
    }
    if (count === 0) return
    const head = Buffer.alloc(4)
    head.writeUInt8(0, 0)
    head.writeUInt16BE(count, 2)
    socket.write(Buffer.concat([head, ...parts]))
    conn.updatesSent = (conn.updatesSent ?? 0) + 1
    conn.pending = null
    conn.full = false
    conn.resized = false
    conn.dirty = []
  }

  function markDirty(rect) {
    for (const c of conns) {
      if (c.closed) continue
      c.dirty.push(rect)
      c.flush?.()
    }
  }

  function startChanges() {
    if (opts.sameSizeEvery && !sameSizeTimer) {
      sameSizeTimer = setInterval(() => {
        for (const c of conns) {
          if (c.closed || !announcesResize(c)) continue
          c.resized = true
          c.flush?.()
        }
      }, opts.sameSizeEvery)
    }
    if (!opts.changes || changeTimer) return
    const began = performance.now()
    changeTimer = setInterval(() => {
      if (opts.changes.until !== undefined && performance.now() - began > opts.changes.until) {
        clearInterval(changeTimer)
        return
      }
      changeCount++
      const size = 16
      const x = (changeCount * 37) % Math.max(1, frame.width - size)
      const y = (changeCount * 23) % Math.max(1, frame.height - size)
      const colour = [(changeCount * 50) & 255, (changeCount * 90) & 255, (changeCount * 130) & 255]
      frame.paint(x, y, size, size, () => colour)
      api.lastChangeAt = performance.now()
      markDirty({ x, y, w: size, h: size })
    }, opts.changes.every)
  }

  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const { port } = server.address()

  const api = {
    port,
    conns,
    lastChangeAt: undefined,
    get frame() {
      return frame
    },
    // The screen URL with the server's password, or with another.
    url(password = opts.password) {
      return password == null ? `vnc://127.0.0.1:${port}` : `vnc://:${password}@127.0.0.1:${port}`
    },
    messages(type) {
      return conns.flatMap((c) => c.messages.filter((m) => !type || m.type === type))
    },
    // Changes an area to a pattern and sends it as an incremental update.
    change(x, y, w, h, pattern) {
      frame.paint(x, y, w, h, pattern)
      markDirty({ x, y, w, h })
    },
    // A desktop-size change, then the whole new frame.
    resize(width, height, pattern) {
      frame = new Frame(width, height, pattern)
      for (const c of conns) {
        if (c.closed) continue
        if (announcesResize(c)) {
          c.resized = true
          c.flush?.()
        }
      }
    },
    // Resolves once every connection so far has closed (the client finished and hung up).
    async allClosed(timeout = 5000) {
      const end = Date.now() + timeout
      while (conns.some((c) => !c.closed)) {
        if (Date.now() > end) throw new Error('a screen connection stayed open')
        await new Promise((r) => setTimeout(r, 10))
      }
    },
    async close() {
      clearInterval(changeTimer)
      clearInterval(sameSizeTimer)
      for (const s of sockets) s.destroy()
      await new Promise((done) => server.close(() => done()))
    },
  }
  return api
}

// Pointer events across all connections: presses of a button bit, with where they happened.
export function pointerPresses(events, bit) {
  let mask = 0
  const presses = []
  const releases = []
  for (const e of events) {
    if (!(mask & bit) && e.mask & bit) presses.push({ x: e.x, y: e.y })
    if (mask & bit && !(e.mask & bit)) releases.push({ x: e.x, y: e.y })
    mask = e.mask
  }
  return { presses, releases, lastMask: mask }
}
