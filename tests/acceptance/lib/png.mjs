// A PNG decoder on node:zlib, enough to check a screenshot's pixels: colour types 0, 2, 3, 4 and 6,
// bit depth 8 (and 16 for RGB and RGBA), no interlace. Returns RGBA bytes.
import { inflateSync } from 'node:zlib'
import assert from 'node:assert/strict'

const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])

export function decodePng(input) {
  const buf = Buffer.from(input)
  assert.ok(buf.length > 8 && buf.subarray(0, 8).equals(SIGNATURE), 'not a PNG (bad signature)')
  let pos = 8
  let ihdr
  let palette
  let trns
  const idat = []
  while (pos + 8 <= buf.length) {
    const len = buf.readUInt32BE(pos)
    const type = buf.toString('latin1', pos + 4, pos + 8)
    const data = buf.subarray(pos + 8, pos + 8 + len)
    pos += 12 + len
    if (type === 'IHDR') {
      ihdr = {
        width: data.readUInt32BE(0),
        height: data.readUInt32BE(4),
        depth: data[8],
        colour: data[9],
        interlace: data[12],
      }
    } else if (type === 'PLTE') palette = data
    else if (type === 'tRNS') trns = data
    else if (type === 'IDAT') idat.push(data)
    else if (type === 'IEND') break
  }
  assert.ok(ihdr, 'PNG without IHDR')
  const { width, height, depth, colour, interlace } = ihdr
  assert.equal(interlace, 0, 'interlaced PNG is not supported by the checker')
  const channels = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[colour]
  assert.ok(channels, `unsupported PNG colour type ${colour}`)
  assert.ok(depth === 8 || (depth === 16 && (colour === 2 || colour === 6)), `unsupported bit depth ${depth}`)
  const bpp = (channels * depth) / 8
  const stride = width * bpp
  const raw = inflateSync(Buffer.concat(idat))
  assert.ok(raw.length >= (stride + 1) * height, 'PNG data too short')
  const lines = Buffer.alloc(stride * height)
  let prev = Buffer.alloc(stride)
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)]
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1))
    const outLine = lines.subarray(y * stride, (y + 1) * stride)
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? outLine[i - bpp] : 0
      const b = prev[i]
      const c = i >= bpp ? prev[i - bpp] : 0
      let v = line[i]
      if (filter === 1) v += a
      else if (filter === 2) v += b
      else if (filter === 3) v += (a + b) >> 1
      else if (filter === 4) {
        const p = a + b - c
        const pa = Math.abs(p - a)
        const pb = Math.abs(p - b)
        const pc = Math.abs(p - c)
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c
      } else assert.ok(filter === 0, `bad PNG filter ${filter}`)
      outLine[i] = v & 255
    }
    prev = outLine
  }
  const rgba = new Uint8Array(width * height * 4)
  const step = depth / 8
  for (let p = 0; p < width * height; p++) {
    const o = p * bpp
    const sample = (k) => lines[o + k * step]
    let r, g, b, a = 255
    if (colour === 0) r = g = b = sample(0)
    else if (colour === 2) [r, g, b] = [sample(0), sample(1), sample(2)]
    else if (colour === 3) {
      const i = lines[o]
      ;[r, g, b] = [palette[i * 3], palette[i * 3 + 1], palette[i * 3 + 2]]
      if (trns && i < trns.length) a = trns[i]
    } else if (colour === 4) {
      r = g = b = sample(0)
      a = sample(1)
    } else [r, g, b, a] = [sample(0), sample(1), sample(2), sample(3)]
    rgba.set([r, g, b, a], p * 4)
  }
  return { width, height, rgba, pixel: (x, y) => Array.from(rgba.subarray((y * width + x) * 4, (y * width + x) * 4 + 3)) }
}

// Every pixel of `img` against `expect(x, y) -> [r, g, b]`; reports the first few mismatches.
export function assertPixels(img, expect, { tolerance = 0, label = 'pixels' } = {}) {
  const bad = []
  let count = 0
  for (let y = 0; y < img.height; y++) {
    for (let x = 0; x < img.width; x++) {
      const got = img.pixel(x, y)
      const want = expect(x, y)
      if (want === null) continue
      if (Math.abs(got[0] - want[0]) > tolerance || Math.abs(got[1] - want[1]) > tolerance || Math.abs(got[2] - want[2]) > tolerance) {
        count++
        if (bad.length < 5) bad.push(`(${x},${y}) got ${got} want ${want}`)
      }
    }
  }
  assert.equal(count, 0, `${label}: ${count} pixels differ, e.g. ${bad.join('; ')}`)
}
