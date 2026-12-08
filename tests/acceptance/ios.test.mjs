// T61: iOS twins. Without Xcode, create --os ios is not_found; with Xcode and an iOS runtime on
// this Mac, a real device is made in the twin's own device set, started headless, its screen read
// and driven, its agentless commands refused, stopped and removed. The second test skips itself
// where there is no Xcode with an iOS runtime (CI's Linux, a Mac without the runtime).
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { failsWith, json, ok, scope, twin, twinEnv } from './lib/proc.mjs'

test('ios: without Xcode, create --os ios is not_found, exit 3', { timeout: 60000 }, async (t) => {
  const s = scope(t)
  const env = twinEnv(s.tmp(), { DEVELOPER_DIR: s.tmp() })
  failsWith(await twin(['create', 'phone', '--os', 'ios', '--json'], { env }), 'not_found', 3)
  failsWith(await twin(['image', 'install', 'a', '--os', 'ios', '--json'], { env }), 'unsupported')
})

test('ios: a device is made, started headless, driven, refuses what needs an agent, removed', { timeout: 240000 }, async (t) => {
  const s = scope(t)
  const home = s.shortTmp()
  const env = twinEnv(home, {})
  const made = await twin(['create', 'phone', '--os', 'ios', '--json'], { env, timeout: 60000 })
  if (made.code !== 0) {
    failsWith(made, 'not_found', 3)
    t.skip('no Xcode with an iOS runtime on this machine')
    return
  }
  s.defer(async () => {
    await twin(['rm', 'phone', '--json'], { env })
  })
  const answer = json(made)
  assert.equal(answer.created, 'phone')
  assert.equal(answer.os, 'ios')
  assert.match(answer.from, /^iPhone/)
  const vm = join(home, 'twins', 'phone', 'vm')
  assert.ok(existsSync(join(vm, 'devices')), 'the device is in the twin\'s own set')

  const up = json(ok(await twin(['up', 'phone', '--wait', '--json'], { env, timeout: 150000 })))
  assert.equal(up.engine, 'simulator')
  assert.equal(up.state, 'running')
  assert.match(up.screen, /^vnc:\/\/:[^@]+@127\.0\.0\.1:\d+$/)
  assert.match(readFileSync(join(vm, 'run.log'), 'utf8'), /golden: (dark|skipped)/)

  const a = join(s.tmp(), 'a.png')
  const shot = json(ok(await twin(['screenshot', 'phone', '-o', a, '--json'], { env })))
  assert.ok(shot.screenWidth > 0 && shot.screenHeight > shot.screenWidth, 'a phone\'s portrait screen')

  // A pull down the middle of the home screen opens Search: the screen changes.
  const x = Math.round(shot.screenWidth / 2)
  const y = Math.round(shot.screenHeight / 3)
  ok(await twin(['drag', 'phone', String(x), String(y), String(x), String(y * 2), '--space', 'screen', '--json'], { env }))
  ok(await twin(['wait', 'phone', '--idle', '800', '--timeout', '10000', '--json'], { env }))
  const b = join(s.tmp(), 'b.png')
  ok(await twin(['screenshot', 'phone', '-o', b, '--json'], { env }))
  assert.notDeepEqual(readFileSync(a), readFileSync(b), 'the drag changed the screen')
  ok(await twin(['key', 'phone', 'gohome', '--json'], { env }))

  failsWith(await twin(['exec', 'phone', '--json', '--', 'true'], { env }), 'unsupported')
  failsWith(await twin(['down', 'phone', '--suspend', '--json'], { env }), 'unsupported')
  ok(await twin(['down', 'phone', '--json'], { env, timeout: 60000 }))
  const row = json(ok(await twin(['list', '--json'], { env }))).find((r) => r.name === 'phone')
  assert.equal(row.state, 'stopped')
})
