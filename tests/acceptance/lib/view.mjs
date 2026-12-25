// A viewer of `twin view` (T68) for a case: the process, the messages it said so far, and a way to
// say something to it.
import { BIN, startProcess, until } from './proc.mjs'

export function startView(s, name, env) {
  const child = startProcess(s, BIN, ['view', name], { env })
  const heard = []
  let buf = Buffer.alloc(0)
  child.stdout.on('data', (d) => {
    buf = Buffer.concat([buf, d])
    while (buf.length >= 4 && buf.length >= 4 + buf.readUInt32BE(0)) {
      const m = buf.subarray(4, 4 + buf.readUInt32BE(0))
      buf = buf.subarray(4 + m.length)
      const body = m.subarray(1)
      if (m[0] === 1 || m[0] === 4) heard.push({ type: m[0], ...JSON.parse(body.toString()) })
      else heard.push({ type: m[0], number: body.readUInt32BE(0), made: body.readDoubleBE(4), picture: Buffer.from(body.subarray(12)) })
    }
  })
  let at = 0
  return {
    child,
    say(type, body) {
      const b = body === undefined ? Buffer.alloc(0) : Buffer.from(JSON.stringify(body))
      const head = Buffer.alloc(5)
      head.writeUInt32BE(b.length + 1)
      head[4] = type
      child.stdin.write(Buffer.concat([head, b]))
    },
    // The next message, in order.
    async next() {
      await until(() => heard.length > at, 15000, `message ${at + 1} of the view (${child.errors()})`)
      return heard[at++]
    },
    // How many messages wait to be read.
    waiting: () => heard.length - at,
    ended: () => until(() => child.exitCode !== null, 10000, 'the view to end').then(() => child.exitCode),
  }
}
