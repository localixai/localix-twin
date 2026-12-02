// Keysyms (X11, as RFB sends them) and a reader of recorded key events (T11, T13).
import assert from 'node:assert/strict'

export const MODIFIERS = {
  shift: [0xffe1, 0xffe2],
  ctrl: [0xffe3, 0xffe4],
  alt: [0xffe9, 0xffea, 0xff7e],
  cmd: [0xffe7, 0xffe8, 0xffeb, 0xffec],
}

const modOf = new Map(Object.entries(MODIFIERS).flatMap(([name, syms]) => syms.map((s) => [s, name])))

export const KEYSYM = {
  return: [0xff0d],
  escape: [0xff1b],
  tab: [0xff09],
  space: [0x20],
  delete: [0xff08, 0xffff],
  backspace: [0xff08],
  up: [0xff52],
  down: [0xff54],
  left: [0xff51],
  right: [0xff53],
  home: [0xff50],
  end: [0xff57],
  pageup: [0xff55],
  pagedown: [0xff56],
  f1: [0xffbe],
  f5: [0xffc2],
  f12: [0xffc9],
}

// What a US layout types with Shift, and the key under it.
const SHIFTED = '~!@#$%^&*()_+{}|:"<>?'
const UNSHIFTED = '`1234567890-=[]\\;\',./'

export function needsShift(ch) {
  return (ch >= 'A' && ch <= 'Z') || SHIFTED.includes(ch)
}

// The keysyms acceptable for one typed character, and whether Shift must be held (null: either).
export function expectChar(ch, extra = {}) {
  if (ch === '\n') return { ch, syms: [0xff0d], shift: false }
  if (ch === '\t') return { ch, syms: [0xff09], shift: false }
  const cp = ch.codePointAt(0)
  if (extra[ch]) return { ch, syms: extra[ch], shift: null }
  if (cp >= 0x20 && cp <= 0x7e) {
    if (ch >= 'A' && ch <= 'Z') return { ch, syms: [cp, cp + 32], shift: true }
    const i = SHIFTED.indexOf(ch)
    if (i >= 0) return { ch, syms: [cp, UNSHIFTED.codePointAt(i)], shift: true }
    return { ch, syms: [cp], shift: false }
  }
  const syms = [0x1000000 + cp]
  if (cp >= 0xa0 && cp <= 0xff) syms.push(cp)
  return { ch, syms, shift: null }
}

// Reads key events into presses of non-modifier keys with the modifiers held at that moment.
export function readKeys(events) {
  const down = new Map()
  const presses = []
  for (const e of events) {
    if (e.down) {
      down.set(e.sym, (down.get(e.sym) ?? 0) + 1)
      if (!modOf.has(e.sym)) {
        const mods = new Set()
        for (const [sym, n] of down) if (n > 0 && modOf.has(sym)) mods.add(modOf.get(sym))
        presses.push({ sym: e.sym, mods })
      }
    } else if (down.get(e.sym) > 0) {
      down.set(e.sym, down.get(e.sym) - 1)
    }
  }
  const stillDown = [...down].filter(([, n]) => n > 0).map(([s]) => s.toString(16))
  return { presses, stillDown }
}

const hex = (s) => `0x${s.toString(16)}`

// The recorded events type exactly `text`, Shift held exactly where a US layout needs it.
export function assertTyped(events, text, extra = {}) {
  const { presses, stillDown } = readKeys(events)
  const want = [...text].map((ch) => expectChar(ch, extra))
  const shown = presses.map((p) => `${hex(p.sym)}${p.mods.size ? `[${[...p.mods].join('+')}]` : ''}`).join(' ')
  assert.equal(presses.length, want.length, `expected ${want.length} key presses for ${JSON.stringify(text)}, got ${presses.length}: ${shown}`)
  want.forEach((w, i) => {
    const p = presses[i]
    assert.ok(w.syms.includes(p.sym), `character ${JSON.stringify(w.ch)} (#${i}): keysym ${hex(p.sym)}, expected one of ${w.syms.map(hex)}; all: ${shown}`)
    const other = [...p.mods].filter((m) => m !== 'shift')
    assert.deepEqual(other, [], `character ${JSON.stringify(w.ch)} (#${i}) sent with ${other} held`)
    if (w.shift !== null) {
      assert.equal(p.mods.has('shift'), w.shift, `character ${JSON.stringify(w.ch)} (#${i}) ${w.shift ? 'needs' : 'must not have'} Shift held; all: ${shown}`)
    }
  })
  assert.deepEqual(stillDown, [], 'every key pressed is released')
}

// One chord: exactly one non-modifier press, with exactly the given modifiers held.
export function assertChord(events, syms, mods) {
  const { presses, stillDown } = readKeys(events)
  const shown = presses.map((p) => `${hex(p.sym)}[${[...p.mods].join('+')}]`).join(' ')
  assert.equal(presses.length, 1, `expected one key press, got: ${shown || 'none'}`)
  assert.ok(syms.includes(presses[0].sym), `keysym ${hex(presses[0].sym)}, expected one of ${syms.map(hex)}`)
  assert.deepEqual([...presses[0].mods].sort(), [...mods].sort(), `modifiers held: ${[...presses[0].mods]}`)
  assert.deepEqual(stillDown, [], 'every key pressed is released')
}
